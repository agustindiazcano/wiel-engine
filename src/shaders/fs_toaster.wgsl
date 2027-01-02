// TOASTER fragment stage: one albedo/roughness fetch, Lambert + Blinn-Phong, 4-fetch PCF,
// hemisphere ambient, fog and ACES. Shared by static meshes, creatures and characters.

// Tent-filtered 3x3 PCF in 4 bilinear comparison fetches (Castano, "Shadow Mapping Summary").
// Each fetch is a hardware 2x2 PCF whose position and weight cover two texels per axis; the
// per-axis weights add to 4. `coord` is shadow map uv + depth.
fn sample_shadow_pcf(coord: vec3<f32>, n_dot_l: f32) -> f32 {
    let uv = coord.xy;
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 || coord.z < 0.0 || coord.z > 1.0) {
        return 1.0;
    }

    let depth_ref = coord.z - max(0.0014 * (1.0 - n_dot_l), 0.0003);
    let texels = uv * SHADOW_SIZE;
    let nearest = floor(texels + 0.5);
    let f = texels + 0.5 - nearest;
    let base = (nearest - 0.5) / SHADOW_SIZE;

    let w0 = 3.0 - 2.0 * f;
    let w1 = 1.0 + 2.0 * f;
    // One reciprocal per axis: 1 / w0 = w1 * r and 1 / w1 = w0 * r.
    let r = 1.0 / (w0 * w1);
    let p0 = base + ((2.0 - f) * w1 * r - 1.0) / SHADOW_SIZE;
    let p1 = base + (f * w0 * r + 1.0) / SHADOW_SIZE;

    var sum = w0.x * w0.y * textureSampleCompareLevel(shadow_map, shadow_sampler, p0, depth_ref);
    sum += w1.x * w0.y * textureSampleCompareLevel(shadow_map, shadow_sampler, vec2<f32>(p1.x, p0.y), depth_ref);
    sum += w0.x * w1.y * textureSampleCompareLevel(shadow_map, shadow_sampler, vec2<f32>(p0.x, p1.y), depth_ref);
    sum += w1.x * w1.y * textureSampleCompareLevel(shadow_map, shadow_sampler, p1, depth_ref);
    return sum * (1.0 / 16.0);
}

const SPOT_RANGE: f32 = 28.0;
const MUZZLE_RANGE: f32 = 14.0;

fn eval_tactical_lights(world_pos: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let to_frag = world_pos - scene.flash_pos.xyz;
    let d2 = dot(to_frag, to_frag);
    // cos(angle) > 0.75 without the square root: most pixels are outside the cone and stop here.
    let along = dot(to_frag, scene.flash_dir.xyz);
    let in_cone = scene.flash_dir.w > 0.01 && d2 < SPOT_RANGE * SPOT_RANGE && along > 0.0 && along * along > 0.5625 * d2;
    let in_muzzle = scene.flash_pos.w > 0.01 && d2 < MUZZLE_RANGE * MUZZLE_RANGE;
    var extra = vec3<f32>(0.0);
    if (!in_cone && !in_muzzle) {
        return extra;
    }
    let inv_d = inverseSqrt(max(d2, 1e-8));
    let d = d2 * inv_d;
    let facing = -dot(n, to_frag) * inv_d;

    // Tactical flashlight cone
    if (in_cone) {
        let cone = smoothstep(0.75, 0.94, along * inv_d);
        let range_fade = 1.0 - d / SPOT_RANGE;
        let atten = (range_fade * range_fade) / (1.0 + 0.045 * d + 0.010 * d2);
        let ndotl = clamp((facing + 0.22) / 1.22, 0.0, 1.0);
        extra = vec3<f32>(1.45, 1.36, 1.15) * (scene.flash_dir.w * cone * atten * ndotl);
    }
    // Warm muzzle flash point light
    if (in_muzzle) {
        let range_fade = 1.0 - d / MUZZLE_RANGE;
        let atten = (range_fade * range_fade) / (1.0 + 0.16 * d + 0.08 * d2);
        let ndotl = clamp((facing + 0.15) / 1.15, 0.0, 1.0);
        extra = extra + vec3<f32>(2.35, 1.42, 0.55) * (scene.flash_pos.w * atten * ndotl);
    }
    return extra;
}

// Lighting shared with characters. `ar` = albedo (0.5 neutral) and roughness, `mp` = material_params.
fn shade(in: VertexOutput, ar: vec4<f32>, mp: vec4<f32>) -> vec4<f32> {
    let world_pos = in.world_pos.xyz;
    let flash = max(-in.world_pos.w, 0.0);
    let wet = shore_wetness(in.world_pos.xyz, in.mat_id);
    let base_color = in.tint.rgb * ar.rgb * mix(2.0, 1.08, wet);

    let n = normalize(in.world_normal.xyz);
    let l = scene.sun_dir.xyz;
    let v = normalize(scene.camera_pos.xyz - world_pos);
    let n_dot_l = max(dot(n, l), 0.0);

    var shadow = 0.0;
    if (n_dot_l > 0.001) {
        shadow = sample_shadow_pcf(vec3<f32>(in.tint.w, in.obj_pos.w, in.obj_n.w), n_dot_l);
    }
    let direct = scene.sun_color.rgb * (n_dot_l * shadow);

    // Gloss from the texture roughness: matte cloth/soil stay flat, metal and wet chitin glint.
    let gloss = mix((1.0 - ar.a) * (1.0 - ar.a), 0.45, wet);
    let spec_col = mix(vec3<f32>(mp.w * 6.0), base_color * 3.0 + vec3<f32>(0.10), mp.z);

    let ambient_strength = scene.sun_dir.w;
    let ambient = mix(scene.ground_color.rgb, scene.sky_color.rgb, n.y * 0.5 + 0.5) * ambient_strength;
    let dyn_light = eval_tactical_lights(world_pos, n) + eval_point_lights(world_pos, n);

    let n_dot_v = max(dot(n, v), 0.0);
    let f2 = (1.0 - n_dot_v) * (1.0 - n_dot_v);
    let fres = f2 * f2;
    // Matte surfaces (most of the screen: soil, cloth, bark) skip highlights and reflections.
    var spec = 0.0;
    var sheen = vec3<f32>(0.0);
    if (gloss > 0.05) {
        let h = normalize(l + v);
        spec = pow(max(dot(n, h), 0.0), 8.0 + gloss * 110.0) * (0.15 + gloss * 2.2);
        sheen = sky_env(reflect(-v, n)) * (gloss * (0.25 + fres) * ambient_strength);
        let k = smoothstep(0.05, 0.16, gloss);
        spec = spec * k;
        sheen = sheen * k;
    }
    let rim = mix(scene.sky_color.rgb, scene.sun_color.rgb, 0.45) * (fres * (0.35 + 0.65 * n_dot_l) * 0.14);

    var lit = base_color * (ambient + direct + dyn_light)
        + spec_col * (direct + dyn_light * 0.5) * spec
        + sheen
        + rim * (0.25 + base_color);

    // Hit flash: warm on flesh, acid green on chitin.
    let flash_col = select(vec3<f32>(1.0, 0.42, 0.28), vec3<f32>(0.22, 0.95, 0.18), in.mat_id == MAT_CHITIN);
    lit = lit + flash_col * (flash * (0.12 + 0.40 * fres));

    lit = mix(submerge(lit, world_pos, max(shadow, step(n_dot_l, 0.001))), scene.fog_color.rgb, in.world_normal.w);
    return vec4<f32>(view_filter(tonemap_aces(lit)), 1.0);
}

// From far away the tiles of a texture show more than its detail: it fades, and the colors of the vertices stay.
// The polished patches of the soil go first: under the sun they draw the tile better than its color.
fn calm(ar: vec4<f32>, lod: f32, id: u32) -> vec4<f32> {
    let matte = select(ar.a, mix(ar.a, max(ar.a, 0.92), smoothstep(-0.5, 1.0, lod)), id == MAT_TERRAIN);
    return vec4<f32>(mix(ar.rgb, vec3<f32>(0.5), smoothstep(1.5, 4.5, lod) * 0.75), matte);
}

fn ground_texel(in: VertexOutput, dpx: vec3<f32>, dpy: vec3<f32>, id: u32, scale: f32) -> vec4<f32> {
    let suv = surface_uv(in.obj_pos.xyz, dpx, dpy, in.obj_n.xyz, scale);
    let ar = textureSampleLevel(mat_albedo_rough, mat_sampler, suv.uv + refraction(in.world_pos.xyz) * scale, i32(id), round(suv.lod));
    return calm(ar, suv.lod, id);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Derivatives need uniform control flow: take them before the emissive return.
    let dpx = dpdx(in.obj_pos.xyz);
    let dpy = dpdy(in.obj_pos.xyz);
    let fx = in.world_pos.w;
    let fog_t = in.world_normal.w;

    if (in.mat_id == MAT_ROOM) {
        let to_cam = scene.camera_pos.xyz - in.world_pos.xyz;
        let dist = length(to_cam);
        let v = to_cam / max(dist, 1e-4);
        let n = normalize(in.world_normal.xyz);
        let room = room_light(in, n, v, dist);
        let on = in.mat_params.y;
        let pane = in.tint.rgb * mix(scene.sky_color.rgb * scene.sun_dir.w, vec3<f32>(GLOW_STRENGTH), on);
        let sky = sky_env(reflect(-v, n)) * (room.mirror * min(scene.sun_dir.w * 1.4, 1.0));
        let col = mix(room.color, pane, room.flat_pane) + sky + in.tint.rgb * eval_tactical_lights(in.world_pos.xyz, n);
        return vec4<f32>(view_filter(tonemap_aces(mix(col, scene.fog_color.rgb, fog_t))), 1.0);
    }

    // Emissive fast-path (tracers, muzzle flashes, sparks)
    if (fx > 0.5) {
        let emissive = in.tint.rgb * fx;
        return vec4<f32>(view_filter(tonemap_aces(mix(emissive, scene.fog_color.rgb, fog_t * 0.35))), 1.0);
    }

    if (in.mat_id == MAT_SEABED) {
        let shadow = water_shadow(sample_shadow_pcf(vec3<f32>(in.tint.w, in.obj_pos.w, in.obj_n.w), 1.0), vec2<f32>(in.tint.w, in.obj_pos.w));
        return vec4<f32>(view_filter(tonemap_aces(seabed_color(in.world_pos.xyz, shadow))), 1.0);
    }

    var mp = in.mat_params;
    if (in.mat_id == MAT_GLAZED_CERAMIC) {
        return shade(in, vec4<f32>(0.5, 0.5, 0.5, 0.20), mp);
    }
    if (in.mat_id == MAT_GROUND) {
        let g = ground_mix(in.ground, in.world_pos.xz);
        mp = material_params(g.main);
        var ar = ground_texel(in, dpx, dpy, g.main, mp.x);
        // A second texture only along the borders.
        if (g.share > 0.03) {
            ar = mix(ar, ground_texel(in, dpx, dpy, g.other, material_params(g.other).x), g.share);
        }
        return shade(in, ar, mp);
    }
    let suv = surface_uv(in.obj_pos.xyz, dpx, dpy, in.obj_n.xyz, mp.x);
    var ar = textureSampleLevel(mat_albedo_rough, mat_sampler, suv.uv + refraction(in.world_pos.xyz) * mp.x, i32(plain_layer(in.mat_id)), round(suv.lod));
    if (in.mat_id == MAT_TERRAIN || in.mat_id == MAT_ROCK) {
        ar = calm(ar, suv.lod, in.mat_id);
    }
    return shade(in, ar, mp);
}

// Water and glass, blended over the finished opaque scene.
@fragment
fn fs_water(in: VertexOutput) -> @location(0) vec4<f32> {
    let shadow = water_shadow(sample_shadow_pcf(vec3<f32>(in.tint.w, in.obj_pos.w, in.obj_n.w), 1.0), vec2<f32>(in.tint.w, in.obj_pos.w));
    // Outside the condition: its texture reads need derivatives.
    var w = water_surface(in.world_pos.xyz, in.tint.rgb, shadow, in.clip_pos.xy, u32(in.mat_params.w));
    if (in.mat_id == MAT_GLASS) {
        w = glass_surface(in.world_pos.xyz, normalize(in.world_normal.xyz), in.tint.rgb, shadow, in.clip_pos.xy);
    }
    return vec4<f32>(view_filter(tonemap_aces(w.rgb / max(w.a, 1e-3))) * w.a, w.a);
}
