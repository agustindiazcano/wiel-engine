struct SceneUniform {
    view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,   // xyz = camera world pos, w = elapsed time
    sun_dir: vec4<f32>,      // xyz = normalized direction TO sun/moon, w = ambient strength
    sun_color: vec4<f32>,    // rgb = sun/moon color, w = fog start
    fog_color: vec4<f32>,    // rgb = fog color, w = fog end
    sky_color: vec4<f32>,    // rgb = sky hemisphere ambient, w = graphics_mode
    ground_color: vec4<f32>, // rgb = ground bounce ambient, w = time_of_day
    flash_pos: vec4<f32>,    // xyz = player flashlight / muzzle world pos, w = muzzle flash intensity
    flash_dir: vec4<f32>,    // xyz = player aim dir normalized, w = flashlight strength
};

@group(0) @binding(0)
var<uniform> scene: SceneUniform;
@group(0) @binding(1)
var shadow_map: texture_depth_2d;
@group(0) @binding(2)
var shadow_sampler: sampler_comparison;
@group(0) @binding(3)
var mat_albedo_rough: texture_2d_array<f32>;
@group(0) @binding(4)
var mat_normal_height: texture_2d_array<f32>;
@group(0) @binding(5)
var mat_sampler: sampler;

const PI: f32 = 3.14159265359;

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

struct VertexInput {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) color: vec4<f32>,
};

struct InstanceInput {
    @location(3) model_0: vec4<f32>,
    @location(4) model_1: vec4<f32>,
    @location(5) model_2: vec4<f32>,
    @location(6) model_3: vec4<f32>,
    @location(7) inst_color: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) vert_color: vec3<f32>,
    @location(3) inst_color: vec4<f32>,
    @location(4) light_pos: vec4<f32>,
    @location(5) @interpolate(flat) mat_id: u32,
    // Object-space (scale-aware) position + normal for texture mapping: textures stick to
    // moving props/soldiers instead of swimming through world space.
    @location(6) uv_pos: vec3<f32>,
    @location(7) uv_n: vec3<f32>,
};

const MAT_PLAIN: u32 = 4u; // untextured painted metal / plastic

fn normal_matrix_3x3(m: mat4x4<f32>) -> mat3x3<f32> {
    let c0 = m[0].xyz;
    let c1 = m[1].xyz;
    let c2 = m[2].xyz;
    let r0 = cross(c1, c2);
    let r1 = cross(c2, c0);
    let r2 = cross(c0, c1);
    let det = dot(c0, r0);
    if (abs(det) < 1e-6) {
        return mat3x3<f32>(c0, c1, c2);
    }
    let inv_det = 1.0 / det;
    return mat3x3<f32>(r0 * inv_det, r1 * inv_det, r2 * inv_det);
}

@vertex
fn vs_main(vert: VertexInput, inst: InstanceInput) -> VertexOutput {
    let model = mat4x4<f32>(
        inst.model_0,
        inst.model_1,
        inst.model_2,
        inst.model_3,
    );
    let world_pos4 = model * vec4<f32>(vert.pos, 1.0);
    let nmat = normal_matrix_3x3(model);

    var out: VertexOutput;
    out.clip_pos = scene.view_proj * world_pos4;
    out.world_pos = world_pos4.xyz;
    out.world_normal = normalize(nmat * vert.normal.xyz);
    out.vert_color = vert.color.rgb;
    out.inst_color = inst.inst_color;
    out.light_pos = scene.light_view_proj * world_pos4;
    out.mat_id = u32(clamp(round(vert.color.a * 255.0), 0.0, 4.0));
    let obj_scale = vec3<f32>(length(inst.model_0.xyz), length(inst.model_1.xyz), length(inst.model_2.xyz));
    out.uv_pos = vert.pos * obj_scale;
    out.uv_n = vert.normal.xyz;
    return out;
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

    let bias = max(0.0026 * (1.0 - max(n_dot_l, 0.0)), 0.0007);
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

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let geo_n = normalize(in.world_normal);

    // Object-space box-projected UVs & screen-space derivatives in UNIFORM control flow.
    // Per-material texel density: terrain 2.6 m/tile, stone 1.5 m, wood 1.2 m, cloth 0.55 m.
    let abs_n = abs(in.uv_n);
    var uv_scale = 0.65;
    if (in.mat_id == 0u) {
        uv_scale = 0.38;
    } else if (in.mat_id == 2u) {
        uv_scale = 0.85;
    } else if (in.mat_id == 3u) {
        uv_scale = 1.8;
    }
    var base_uv: vec2<f32>;
    if (abs_n.y >= abs_n.x && abs_n.y >= abs_n.z) {
        base_uv = in.uv_pos.xz * uv_scale;
    } else if (abs_n.x >= abs_n.z) {
        base_uv = in.uv_pos.zy * uv_scale;
    } else {
        base_uv = in.uv_pos.xy * uv_scale;
    }

    let dp1 = dpdx(in.world_pos);
    let dp2 = dpdy(in.world_pos);
    let duv1 = dpdx(base_uv);
    let duv2 = dpdy(base_uv);
    // Manual LOD from UV footprint (256 texel tiles, 9 mips) - sampled with textureSampleLevel so
    // it stays valid inside the non-uniform POM loop.
    let footprint = max(length(duv1), length(duv2)) * 256.0;
    let lod = clamp(log2(max(footprint, 1e-4)), 0.0, 8.0);

    let to_cam = scene.camera_pos.xyz - in.world_pos;
    let dist = length(to_cam);
    let v = to_cam / max(dist, 1e-4);

    let fog_start = scene.sun_color.w;
    let fog_end = max(scene.fog_color.w, fog_start + 0.001);
    let fog_linear = clamp((dist - fog_start) / (fog_end - fog_start), 0.0, 1.0);
    let fog_t = fog_linear * fog_linear * (3.0 - 2.0 * fog_linear);

    let l = normalize(scene.sun_dir.xyz);
    let sun_dot = max(dot(-v, l), 0.0);
    let sun_glare = pow(sun_dot, 8.0) * 0.32 * scene.sun_color.rgb;
    let fog_col = scene.fog_color.rgb + sun_glare;

    // Emissive HDR fast-path (tracers, muzzle flashes, sparks trigger bloom!)
    if (in.inst_color.a > 1.0) {
        let emissive = in.vert_color * in.inst_color.rgb * (in.inst_color.a * 2.2);
        return vec4<f32>(mix(emissive, fog_col, fog_t * 0.25), 1.0);
    }

    // Christian Schuler cotangent frame from screen-space derivatives.
    let dp2perp = cross(dp2, geo_n);
    let dp1perp = cross(geo_n, dp1);
    let t_raw = dp2perp * duv1.x + dp1perp * duv2.x;
    let b_raw = dp2perp * duv1.y + dp1perp * duv2.y;
    let invmax_sq = max(dot(t_raw, t_raw), dot(b_raw, b_raw));
    let has_tbn = invmax_sq > 1e-10;
    let invmax = select(0.0, inverseSqrt(max(invmax_sq, 1e-10)), has_tbn);
    let t_vec = t_raw * invmax;
    let b_vec = b_raw * invmax;

    let layer = i32(min(in.mat_id, 3u));
    var mat_depth = 0.045;
    if (in.mat_id == 1u) {
        mat_depth = 0.065;
    } else if (in.mat_id == 2u) {
        mat_depth = 0.055;
    } else if (in.mat_id == 3u) {
        mat_depth = 0.018;
    }

    // Attenuate POM smoothly with distance / minification so far surfaces never shimmer.
    let pom_fade = (1.0 - smoothstep(14.0, 42.0, dist)) * (1.0 - smoothstep(1.0, 2.5, lod));
    let is_plain = in.mat_id == MAT_PLAIN;
    var uv = base_uv;
    if (has_tbn && pom_fade > 0.01 && !is_plain) {
        let view_ts = vec3<f32>(dot(v, t_vec), dot(v, b_vec), max(dot(v, geo_n), 0.15));
        uv = parallax_occlusion_uv(base_uv, view_ts, layer, mat_depth * pom_fade, lod);
    }

    var ar = vec4<f32>(0.5, 0.5, 0.5, 0.5);
    var nh = vec4<f32>(0.5, 0.5, 1.0, 0.5);
    if (!is_plain) {
        ar = textureSampleLevel(mat_albedo_rough, mat_sampler, uv, layer, lod);
        nh = textureSampleLevel(mat_normal_height, mat_sampler, uv, layer, lod);
    }

    let normal_strength = mix(0.45, 1.0, 1.0 - smoothstep(22.0, 62.0, dist));
    let nx = (nh.r * 2.0 - 1.0) * normal_strength;
    let ny = (nh.g * 2.0 - 1.0) * normal_strength;
    let nz = sqrt(max(1.0 - nx * nx - ny * ny, 0.01));
    let n = select(geo_n, normalize(t_vec * nx + b_vec * ny + geo_n * nz), has_tbn && !is_plain);

    let ao = nh.b;
    let roughness = clamp(ar.a, 0.08, 0.98);
    let albedo_mod = ar.rgb * 2.0;
    let albedo = clamp(in.vert_color * in.inst_color.rgb * albedo_mod, vec3<f32>(0.0), vec3<f32>(1.25));
    let f0 = vec3<f32>(0.04);

    let n_dot_v = max(dot(n, v), 0.001);
    let n_dot_l = max(dot(n, l), 0.0);

    var shadow = 0.0;
    if (n_dot_l > 0.001) {
        shadow = sample_shadow_poisson_pcf(in.light_pos, n_dot_l, in.clip_pos.xy);
    }

    // Scale sun radiance slightly for physically rich HDR contrast before ACES.
    var color = eval_ggx_light(
        n,
        v,
        l,
        scene.sun_color.rgb * (2.6 * shadow),
        albedo,
        roughness,
        f0,
        n_dot_v,
    );

    // Rich hemisphere IBL ambient + subtle Fresnel sky sheen (pops on damp mud puddles!).
    let hemi_t = clamp(n.y * 0.5 + 0.5, 0.0, 1.0);
    let ambient_strength = max(scene.sun_dir.w, 0.04);
    let irrad = mix(scene.ground_color.rgb, scene.sky_color.rgb, hemi_t) * ambient_strength;
    let f_env = fresnel_schlick(n_dot_v, f0) * (1.0 - roughness) * 0.85;
    let r_dir = reflect(-v, n);
    let env_spec_col = mix(scene.ground_color.rgb, scene.sky_color.rgb, clamp(r_dir.y * 0.5 + 0.5, 0.0, 1.0));
    color = color + (albedo * irrad + env_spec_col * f_env * ambient_strength * 1.6) * ao;

    // Tactical flashlight spotlight (smooth cone + distance attenuation + GGX wet glint)
    if (scene.flash_dir.w > 0.01) {
        let to_frag = in.world_pos - scene.flash_pos.xyz;
        let d = length(to_frag);
        let dir = to_frag / max(d, 1e-4);
        let cos_theta = dot(dir, normalize(scene.flash_dir.xyz));
        let cone = smoothstep(0.75, 0.94, cos_theta);
        let range_fade = clamp(1.0 - d / 30.0, 0.0, 1.0);
        let atten = (range_fade * range_fade) / (1.0 + 0.040 * d + 0.009 * d * d);
        let spot_rad = vec3<f32>(3.8, 3.5, 2.95) * (scene.flash_dir.w * cone * atten);
        color = color + eval_ggx_light(n, v, -dir, spot_rad, albedo, roughness, f0, n_dot_v);
        // Subtle soft ground bounce inside the cone so low-angle mud reads clearly at night.
        color = color + albedo * vec3<f32>(0.36, 0.34, 0.28) * (scene.flash_dir.w * cone * atten * ao);
    }

    // Warm orange muzzle flash point light
    if (scene.flash_pos.w > 0.01) {
        let to_frag = in.world_pos - scene.flash_pos.xyz;
        let d = length(to_frag);
        let dir = to_frag / max(d, 1e-4);
        let range_fade = clamp(1.0 - d / 16.0, 0.0, 1.0);
        let atten = (range_fade * range_fade) / (1.0 + 0.14 * d + 0.07 * d * d);
        let muz_rad = vec3<f32>(6.5, 3.6, 1.25) * (scene.flash_pos.w * atten);
        color = color + eval_ggx_light(n, v, -dir, muz_rad, albedo, roughness, f0, n_dot_v);
    }

    // Subtle rim silhouette separation
    let rim = pow(1.0 - n_dot_v, 3.2) * (0.28 + 0.72 * n_dot_l);
    color = color + mix(scene.sky_color.rgb, scene.sun_color.rgb, 0.45) * (rim * 0.18 * ao);

    // Atmospheric fog with forward sun-glare scattering (linear HDR — bloom.wgsl tonemaps!)
    let alpha_out = clamp(in.inst_color.a, 0.0, 1.0);
    return vec4<f32>(mix(color, fog_col, fog_t), alpha_out);
}
