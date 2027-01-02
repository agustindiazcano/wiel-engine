@group(2) @binding(0) var opaque_water_color: texture_2d<f32>;
@group(2) @binding(1) var opaque_water_depth: texture_depth_2d;

fn water_clip_depth(p: vec3<f32>) -> f32 {
    return (scene.view_proj * vec4<f32>(p, 1.0)).w;
}

fn guarded_water_hit(pixel: vec2<i32>, surface: vec3<f32>, plane: vec3<f32>, local_id: u32) -> f32 {
    let depth = textureLoad(opaque_water_depth, pixel, 0);
    if (depth >= 1.0) {
        return -1.0;
    }
    let ndc = (vec2<f32>(pixel) + 0.5) / scene.fx[3].xy * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0);
    let h = scene.inv_view_proj * vec4<f32>(ndc, depth, 1.0);
    let z = 1.0 / h.w;
    let hit = h.xyz * z;
    let eye = scene.camera_pos.xyz;
    let ray = (hit - eye) / z;
    let cosine = dot(ray, plane);
    if (cosine >= -1e-5) {
        return -1.0;
    }
    let entry_z = dot(surface - eye, plane) / cosine;
    // Compare both surfaces in clip W (meters along the view axis).
    if (entry_z <= 0.0 || z < entry_z + 0.012) {
        return -1.0;
    }
    if (local_id > 0u) {
        let bounds = water_interaction.bodies[local_id - 1u].bounds;
        if (!body_contains(bounds, (eye + entry_z * ray).xz) || local_water_at(hit) != local_id) {
            return -1.0;
        }
    } else if (local_water_at(hit) != 0u || hit.y >= waves(hit.xz).x) {
        return -1.0;
    }
    return (z - entry_z) * length(ray);
}

fn resolve_water(in: VertexOutput, w: WaterSurface, shadow: f32, geometry_normal: vec3<f32>) -> vec4<f32> {
    let local_id = u32(in.mat_params.w);
    let p = in.world_pos.xyz;
    var optics = ocean_optics();
    var level = 0.0;
    if (local_id > 0u) {
        let body = water_interaction.bodies[local_id - 1u];
        optics = body.optics;
        level = body.bounds.y;
    }
    if (!defers_water_view(optics, level)) {
        return w.layer;
    }

    let pixel = in.clip_pos.xy;
    let base_pixel = vec2<i32>(pixel);
    let base = guarded_water_hit(base_pixel, p, geometry_normal, local_id);
    var path = base;
    if (path < 0.0) {
        // Right at the ground-water intersection (within 1.2 cm), fade cleanly into the wet bank
        // instead of drawing an unfeathered bright sky reflection rim.
        let raw_depth = textureLoad(opaque_water_depth, base_pixel, 0);
        if (raw_depth < 1.0) {
            return vec4<f32>(0.0);
        }
        return w.layer;
    }

    let surface_z = water_clip_depth(p);
    let bend = w.normal.xz - geometry_normal.xz;
    let offset_m = optics.scatter.w * min(path, 8.0) * 3.0 * smoothstep(0.0, 0.22, scene.camera_pos.y - level);
    let displaced = scene.view_proj * vec4<f32>(p + vec3<f32>(bend.x, 0.0, bend.y) * offset_m, 1.0);
    let sample_px = (displaced.xy / max(displaced.w, 0.01) * vec2<f32>(0.5, -0.5) + 0.5) * scene.fx[3].xy;
    let texel = sample_px - 0.5;
    let q = vec2<i32>(floor(texel));
    let max_px = min(vec2<i32>(textureDimensions(opaque_water_color)), vec2<i32>(scene.fx[3].xy)) - 1;
    var source = textureLoad(opaque_water_color, base_pixel, 0).rgb;
    if (all(q >= vec2<i32>(0)) && all(q + 1 <= max_px) && surface_z > 0.01 && distance(sample_px, pixel) > 0.12) {
        let q10 = q + vec2<i32>(1, 0);
        let q01 = q + vec2<i32>(0, 1);
        let q11 = q + vec2<i32>(1, 1);
        let a = guarded_water_hit(q, p, geometry_normal, local_id);
        let b = guarded_water_hit(q10, p, geometry_normal, local_id);
        let c = guarded_water_hit(q01, p, geometry_normal, local_id);
        let d = guarded_water_hit(q11, p, geometry_normal, local_id);
        // All texels in the bilinear footprint must be behind the tangent plane.
        if (min(min(a, b), min(c, d)) >= 0.0) {
            let f = fract(texel);
            let ca = textureLoad(opaque_water_color, q, 0).rgb;
            let cb = textureLoad(opaque_water_color, q10, 0).rgb;
            let cc = textureLoad(opaque_water_color, q01, 0).rgb;
            let cd = textureLoad(opaque_water_color, q11, 0).rgb;
            let ta = water_transmittance(optics, a);
            let tb = water_transmittance(optics, b);
            let tc = water_transmittance(optics, c);
            let td = water_transmittance(optics, d);
            // Integrate each texel before filtering so a close hull does not inherit the bed's depth.
            let light = water_light(0.35 + 0.65 * shadow);
            let la = ca * ta + water_scatter_lit(optics, light, a) * (1.0 - ta);
            let lb = cb * tb + water_scatter_lit(optics, light, b) * (1.0 - tb);
            let lc = cc * tc + water_scatter_lit(optics, light, c) * (1.0 - tc);
            let ld = cd * td + water_scatter_lit(optics, light, d) * (1.0 - td);
            source = mix(mix(la, lb, f.x), mix(lc, ld, f.x), f.y);
            path = 0.0;
        }
    }
    let trans = water_transmittance(optics, path);
    let through = source * trans + water_scatter_lit(optics, water_light(0.35 + 0.65 * shadow), path) * (1.0 - trans);
    let ray = normalize(p - scene.camera_pos.xyz);
    let depth = base * abs(dot(ray, geometry_normal));
    // Softly feather the water surface layer right at the ground contact line so there is no hard rim.
    let edge_fade = smoothstep(0.0, 0.11, depth);
    // Break up shoreline foam into sparse, organic pockets so the bank is never ringed by a uniform line.
    let t = scene.camera_pos.w;
    let patch_a = sin(p.x * 0.43 + p.z * 0.31 + w.foam_noise * 2.4);
    let patch_b = cos(p.x * 0.21 - p.z * 0.57 + t * 0.32);
    let patch_mask = smoothstep(0.50, 0.86, 0.5 + 0.5 * patch_a * patch_b);
    let reach = 0.16 + 0.12 * patch_mask;
    let shore = smoothstep(0.025, 0.085, depth) * (1.0 - smoothstep(0.085, reach, depth));
    let wash = 0.5 + 0.5 * sin(depth * 22.0 + w.foam_noise * 6.5 - t * 2.2);
    let lace = smoothstep(0.52, 0.86, w.foam_noise + wash * 0.20);
    let foam = shore * lace * patch_mask * 0.32;
    let color = w.layer.rgb * edge_fade + through * (1.0 - w.layer.a * edge_fade);
    // The rasterized mesh covers this sample. Its resolved background is already in the color.
    return vec4<f32>(mix(color, water_light(shadow) * optics.foam.rgb * 0.84, foam), 1.0);
}

fn refraction_shadow(in: VertexOutput) -> f32 {
    let coord = vec3<f32>(in.tint.w, in.obj_pos.w, in.obj_n.w);
    return water_shadow(sample_shadow_pcf(coord, 1.0), coord.xy);
}

@fragment
fn fs_refract_analytic(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_pos.xyz;
    let shadow = refraction_shadow(in);
    let local_id = u32(in.mat_params.w);
    if (in.mat_id == MAT_GLASS) {
        return glass_surface(p, normalize(in.world_normal.xyz), in.tint.rgb, shadow, in.clip_pos.xy);
    }
    if (local_id == 0u && golden_optics()) {
        return golden_surface(p, shadow, in.clip_pos.xy);
    }
    let w = analytic_water(p, in.tint.rgb, shadow, in.clip_pos.xy, local_id);
    let plane = normalize(cross(dpdy(p), dpdx(p)));
    return resolve_water(in, w, shadow, plane * select(1.0, -1.0, plane.y < 0.0));
}
