// PHOTOREAL fragment stage: GGX metal/rough PBR, parallax occlusion mapping, 25-tap Poisson PCF,
// analytic sky reflections. Linear HDR output (bloom.wgsl tonemaps).
// Shared by static meshes, zombies and xenomorphs.

// 25-tap Poisson-like disk for smooth rotated 5x5 PCF soft shadows.
var<private> POISSON_25: array<vec2<f32>, 25> = array<vec2<f32>, 25>(
    vec2<f32>(-0.9787, -0.0884),
    vec2<f32>(-0.8411,  0.5212),
    vec2<f32>(-0.7177, -0.5032),
    vec2<f32>(-0.7005,  0.1966),
    vec2<f32>(-0.5937, -0.7794),
    vec2<f32>(-0.4659,  0.8439),
    vec2<f32>(-0.3826, -0.2442),
    vec2<f32>(-0.3518,  0.4910),
    vec2<f32>(-0.2421, -0.6085),
    vec2<f32>(-0.1510,  0.1325),
    vec2<f32>(-0.0837, -0.9461),
    vec2<f32>(-0.0521,  0.7128),
    vec2<f32>( 0.0000,  0.0000),
    vec2<f32>( 0.0825, -0.3512),
    vec2<f32>( 0.1489,  0.3918),
    vec2<f32>( 0.2156,  0.9163),
    vec2<f32>( 0.2894, -0.7521),
    vec2<f32>( 0.3412, -0.0865),
    vec2<f32>( 0.4368,  0.6251),
    vec2<f32>( 0.5112, -0.4227),
    vec2<f32>( 0.6245,  0.1819),
    vec2<f32>( 0.6921, -0.6654),
    vec2<f32>( 0.7740,  0.4902),
    vec2<f32>( 0.8712, -0.1843),
    vec2<f32>( 0.9483,  0.1726),
);

// 8 outer taps of POISSON_25 (r ~0.94..0.99, spread over all directions), sampled first for early-out.
var<private> POISSON_OUTER: array<i32, 8> = array<i32, 8>(0, 1, 4, 5, 10, 15, 21, 24);

fn is_outer_tap(i: i32) -> bool {
    return i == 0 || i == 1 || i == 4 || i == 5 || i == 10 || i == 15 || i == 21 || i == 24;
}

fn interleaved_gradient_noise(p: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(p, vec2<f32>(0.06711056, 0.00583715))));
}

fn sample_shadow_poisson_pcf(light_pos: vec4<f32>, n_dot_l: f32, frag_xy: vec2<f32>) -> f32 {
    let inv_w = 1.0 / max(light_pos.w, 1e-6);
    let proj = light_pos.xyz * inv_w;
    let uv = vec2<f32>(proj.x * 0.5 + 0.5, proj.y * -0.5 + 0.5);

    let in_bounds = uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0 && proj.z >= 0.0 && proj.z <= 1.0;
    if (!in_bounds) {
        return 1.0;
    }

    let bias = max(0.0016 * (1.0 - max(n_dot_l, 0.0)), 0.0003);
    let texel = 1.0 / vec2<f32>(textureDimensions(shadow_map));
    let spread = texel * 2.4;

    let angle = interleaved_gradient_noise(frag_xy) * (2.0 * PI);
    let cs = cos(angle);
    let sn = sin(angle);
    let rot = mat2x2<f32>(cs, sn, -sn, cs);

    // Early-out: 8 outermost Poisson taps first (POISSON_OUTER). If all agree the pixel is
    // fully lit / fully shadowed and the 25-tap mean equals them; penumbra pixels take all 25.
    var outer = 0.0;
    for (var k = 0; k < 8; k = k + 1) {
        let off = (rot * POISSON_25[POISSON_OUTER[k]]) * spread;
        outer = outer + textureSampleCompareLevel(shadow_map, shadow_sampler, clamp(uv + off, vec2<f32>(0.0), vec2<f32>(1.0)), proj.z - bias);
    }
    if (outer <= 0.0 || outer >= 8.0) {
        return outer * 0.125;
    }
    var sum = outer;
    for (var i = 0; i < 25; i = i + 1) {
        if (is_outer_tap(i)) {
            continue;
        }
        let off = (rot * POISSON_25[i]) * spread;
        sum = sum + textureSampleCompareLevel(
            shadow_map,
            shadow_sampler,
            clamp(uv + off, vec2<f32>(0.0), vec2<f32>(1.0)),
            proj.z - bias,
        );
    }
    return sum * (1.0 / 25.0);
}

fn parallax_occlusion_uv(
    base_uv: vec2<f32>,
    view_ts: vec3<f32>,
    layer: i32,
    height_scale: f32,
    lod: f32,
) -> vec2<f32> {
    let num_layers = 8.0;
    let layer_depth = 1.0 / num_layers;
    let p_uv = (view_ts.xy / max(view_ts.z, 0.28)) * height_scale;
    let delta_uv = p_uv / num_layers;

    var cur_uv = base_uv;
    var cur_depth = 0.0;
    var cur_height_depth = 1.0 - textureSampleLevel(mat_normal_height, mat_sampler, cur_uv, layer, lod).a;

    for (var i = 0; i < 8; i = i + 1) {
        if (cur_depth >= cur_height_depth) {
            break;
        }
        cur_uv = cur_uv - delta_uv;
        cur_height_depth = 1.0 - textureSampleLevel(mat_normal_height, mat_sampler, cur_uv, layer, lod).a;
        cur_depth = cur_depth + layer_depth;
    }

    // Linear refinement between last two depth layers.
    let prev_uv = cur_uv + delta_uv;
    let after_depth = cur_height_depth - cur_depth;
    let before_height_depth = 1.0 - textureSampleLevel(mat_normal_height, mat_sampler, prev_uv, layer, lod).a;
    let before_depth = before_height_depth - (cur_depth - layer_depth);
    let denom = after_depth - before_depth;
    let weight = select(0.0, clamp(after_depth / denom, 0.0, 1.0), abs(denom) > 1e-5);
    return mix(cur_uv, prev_uv, weight);
}

fn distribution_ggx(n_dot_h: f32, roughness: f32) -> f32 {
    let a = roughness * roughness;
    let a2 = a * a;
    let denom = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
    return a2 / max(PI * denom * denom, 1e-5);
}

fn geometry_schlick_ggx(n_dot_v: f32, roughness: f32) -> f32 {
    let r = roughness + 1.0;
    let k = (r * r) * 0.125;
    return n_dot_v / max(n_dot_v * (1.0 - k) + k, 1e-5);
}

fn geometry_smith(n_dot_v: f32, n_dot_l: f32, roughness: f32) -> f32 {
    return geometry_schlick_ggx(n_dot_v, roughness) * geometry_schlick_ggx(n_dot_l, roughness);
}

fn fresnel_schlick(cos_theta: f32, f0: vec3<f32>) -> vec3<f32> {
    let m = clamp(1.0 - cos_theta, 0.0, 1.0);
    let m2 = m * m;
    return f0 + (vec3<f32>(1.0) - f0) * (m2 * m2 * m);
}

fn eval_ggx_light(
    n: vec3<f32>,
    v: vec3<f32>,
    l: vec3<f32>,
    radiance: vec3<f32>,
    albedo: vec3<f32>,
    roughness: f32,
    f0: vec3<f32>,
    n_dot_v: f32,
) -> vec3<f32> {
    let n_dot_l = max(dot(n, l), 0.0);
    if (n_dot_l <= 0.0001) {
        return vec3<f32>(0.0);
    }
    let h = normalize(v + l);
    let n_dot_h = max(dot(n, h), 0.0);
    let h_dot_v = max(dot(h, v), 0.0);

    let ndf = distribution_ggx(n_dot_h, roughness);
    let geom = geometry_smith(n_dot_v, n_dot_l, roughness);
    let fres = fresnel_schlick(h_dot_v, f0);

    let spec = (ndf * geom * fres) / max(4.0 * n_dot_v * n_dot_l, 0.001);
    let kd = vec3<f32>(1.0) - fres;
    let diffuse = kd * albedo * (1.0 / PI);

    return (diffuse + spec) * radiance * n_dot_l;
}

// Lighting shared with characters. `ar` = albedo (0.5 neutral) and roughness, `mp` = material_params.
fn shade(in: VertexOutput, ar: vec4<f32>, ao: f32, geo_n: vec3<f32>, n: vec3<f32>, mp: vec4<f32>) -> vec4<f32> {
    let to_cam = scene.camera_pos.xyz - in.world_pos;
    let dist = length(to_cam);
    let v = to_cam / max(dist, 1e-4);
    let l = scene.sun_dir.xyz;
    let fog_t = fog_factor(dist);
    let sun_glare = pow(max(dot(-v, l), 0.0), 8.0) * 0.32 * scene.sun_color.rgb;
    let fog_col = scene.fog_color.rgb + sun_glare;
    let roughness = clamp(ar.a, 0.10, 0.98);
    let base = clamp(in.vert_color * in.inst_color.rgb * ar.rgb * 2.0, vec3<f32>(0.0), vec3<f32>(1.25));
    let metallic = mp.z;
    let albedo = base * (1.0 - metallic);
    let f0 = mix(vec3<f32>(mp.w), base * 2.2 + vec3<f32>(0.06), metallic);

    let n_dot_v = max(dot(n, v), 0.001);
    let n_dot_l = max(dot(n, l), 0.0);

    var shadow = 0.0;
    if (n_dot_l > 0.001 && dot(geo_n, l) > 0.0) {
        shadow = sample_shadow_poisson_pcf(in.light_pos, n_dot_l, in.clip_pos.xy);
    }

    var color = eval_ggx_light(n, v, l, scene.sun_color.rgb * (3.0 * shadow), albedo, roughness, f0, n_dot_v);

    // Thin-surface transmission: leaves and skin glow softly when lit from behind.
    if (in.mat_id == MAT_FOLIAGE || in.mat_id == MAT_SKIN) {
        let wrap = clamp((dot(-geo_n, l) + 0.45) / 1.45, 0.0, 1.0);
        let tint = select(vec3<f32>(1.0, 0.36, 0.22), vec3<f32>(0.85, 1.0, 0.35), in.mat_id == MAT_FOLIAGE);
        color = color + albedo * tint * scene.sun_color.rgb * (wrap * 0.22);
    }

    // Hemisphere irradiance + split-sum approximated sky reflection (Karis analytic BRDF).
    let ambient_strength = max(scene.sun_dir.w, 0.04);
    let irrad = mix(scene.ground_color.rgb, scene.sky_color.rgb, clamp(n.y * 0.5 + 0.5, 0.0, 1.0)) * ambient_strength;
    let r_dir = reflect(-v, n);
    let env = mix(sky_env(r_dir), irrad / ambient_strength, roughness * roughness);
    let c0 = vec4<f32>(-1.0, -0.0275, -0.572, 0.022);
    let c1 = vec4<f32>(1.0, 0.0425, 1.04, -0.04);
    let r4 = roughness * c0 + c1;
    let a004 = min(r4.x * r4.x, exp2(-9.28 * n_dot_v)) * r4.x + r4.y;
    let ab = vec2<f32>(-1.04, 1.04) * a004 + r4.zw;
    color = color + (albedo * irrad + env * (f0 * ab.x + ab.y) * min(ambient_strength * 1.8, 1.0)) * ao;

    // Tactical flashlight + warm muzzle flash share the same origin.
    if (scene.flash_dir.w > 0.01 || scene.flash_pos.w > 0.01) {
        let to_frag = in.world_pos - scene.flash_pos.xyz;
        let d = length(to_frag);
        let dir = to_frag / max(d, 1e-4);
        if (scene.flash_dir.w > 0.01) {
            let cone = smoothstep(0.75, 0.94, dot(dir, scene.flash_dir.xyz));
            let range_fade = clamp(1.0 - d / 30.0, 0.0, 1.0);
            let atten = scene.flash_dir.w * cone * (range_fade * range_fade) / (1.0 + 0.040 * d + 0.009 * d * d);
            color = color + eval_ggx_light(n, v, -dir, vec3<f32>(3.8, 3.5, 2.95) * atten, albedo, roughness, f0, n_dot_v);
            // Soft ground bounce inside the cone so low-angle mud reads clearly at night.
            color = color + albedo * vec3<f32>(0.36, 0.34, 0.28) * (atten * ao);
        }
        if (scene.flash_pos.w > 0.01) {
            let range_fade = clamp(1.0 - d / 16.0, 0.0, 1.0);
            let atten = scene.flash_pos.w * (range_fade * range_fade) / (1.0 + 0.14 * d + 0.07 * d * d);
            color = color + eval_ggx_light(n, v, -dir, vec3<f32>(6.5, 3.6, 1.25) * atten, albedo, roughness, f0, n_dot_v);
        }
    }

    // Subtle rim silhouette separation + hit flash (acid green on LV-426 creatures).
    let rim = pow(max(1.0 - n_dot_v, 0.0), 3.2) * (0.28 + 0.72 * n_dot_l);
    color = color + mix(scene.sky_color.rgb, scene.sun_color.rgb, 0.45) * (rim * 0.12 * ao);
    let flash_col = select(vec3<f32>(2.0, 0.85, 0.55), vec3<f32>(0.35, 2.0, 0.25), in.mat_id == MAT_CHITIN);
    color = color + flash_col * (in.uv_pos.w * (0.08 + 0.30 * rim));

    return vec4<f32>(mix(color, fog_col, fog_t), 1.0);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let geo_n = normalize(in.world_normal);
    let mp = material_params(in.mat_id);
    let suv = surface_uv(in.uv_pos.xyz, in.uv_n, mp.x);
    let dp1 = dpdx(in.world_pos);
    let dp2 = dpdy(in.world_pos);
    let layer = i32(in.mat_id);

    let to_cam = scene.camera_pos.xyz - in.world_pos;
    let dist = length(to_cam);
    let v = to_cam / max(dist, 1e-4);
    let l = scene.sun_dir.xyz;
    let fog_t = fog_factor(dist);
    let sun_glare = pow(max(dot(-v, l), 0.0), 8.0) * 0.32 * scene.sun_color.rgb;
    let fog_col = scene.fog_color.rgb + sun_glare;

    // Emissive HDR fast-path (tracers, muzzle flashes, sparks trigger bloom)
    if (in.inst_color.a > 1.0) {
        let emissive = in.vert_color * in.inst_color.rgb * (in.inst_color.a * 2.2);
        return vec4<f32>(mix(emissive, fog_col, fog_t * 0.25), 1.0);
    }

    // Christian Schuler cotangent frame from screen-space derivatives.
    let dp2perp = cross(dp2, geo_n);
    let dp1perp = cross(geo_n, dp1);
    let t_raw = dp2perp * suv.ddx_uv.x + dp1perp * suv.ddy_uv.x;
    let b_raw = dp2perp * suv.ddx_uv.y + dp1perp * suv.ddy_uv.y;
    let invmax_sq = max(dot(t_raw, t_raw), dot(b_raw, b_raw));
    let has_tbn = invmax_sq > 1e-20;
    let invmax = select(0.0, inverseSqrt(max(invmax_sq, 1e-20)), has_tbn);
    let t_vec = t_raw * invmax;
    let b_vec = b_raw * invmax;

    // POM only on materials with depth, faded with distance / minification (no shimmer).
    var uv = suv.uv;
    let pom_fade = (1.0 - smoothstep(12.0, 34.0, dist)) * (1.0 - smoothstep(1.0, 3.0, suv.lod));
    if (has_tbn && mp.y > 0.0 && pom_fade > 0.01) {
        let view_ts = vec3<f32>(dot(v, t_vec), dot(v, b_vec), max(dot(v, geo_n), 0.15));
        uv = parallax_occlusion_uv(suv.uv, view_ts, layer, mp.y * pom_fade, suv.lod);
    }

    let ar = textureSampleLevel(mat_albedo_rough, mat_sampler, uv, layer, suv.lod);
    let nh = textureSampleLevel(mat_normal_height, mat_sampler, uv, layer, suv.lod);

    let normal_strength = mix(0.45, 1.0, 1.0 - smoothstep(22.0, 62.0, dist));
    let nx = (nh.r * 2.0 - 1.0) * normal_strength;
    let ny = (nh.g * 2.0 - 1.0) * normal_strength;
    let nz = sqrt(max(1.0 - nx * nx - ny * ny, 0.01));
    let n = select(geo_n, normalize(t_vec * nx + b_vec * ny + geo_n * nz), has_tbn);

    return shade(in, ar, nh.b, geo_n, n, mp);
}
