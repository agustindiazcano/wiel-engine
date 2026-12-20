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
const MAT_ORGANIC_LAYER: i32 = 4;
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
const MAT_CLOTH_LAYER: i32 = 3;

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
    @location(1) normal: vec4<f32>, // xyz = normal, w = part_id / 127.0
    @location(2) color: vec4<f32>,
};

struct ZombieInstanceInput {
    @location(3) pos_scale: vec4<f32>,   // xyz = world base pos, w = signed scale (< 0.0 => quadruped Runner)
    @location(4) anim_params: vec3<f32>, // x = yaw (rad), y = walk_phase (rad), z = death_t (0..1)
    @location(5) inst_color: vec4<f32>,  // rgb = linear tint, a = hit_flash (0..1)
};

struct VertexOutput {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) vert_color: vec3<f32>,
    @location(3) inst_color: vec4<f32>,
    @location(4) light_pos: vec4<f32>,
    @location(5) local_pos: vec3<f32>,
    @location(6) local_normal: vec3<f32>,
};

fn rot_x(v: vec3<f32>, angle: f32) -> vec3<f32> {
    let c = cos(angle);
    let s = sin(angle);
    return vec3<f32>(v.x, v.y * c - v.z * s, v.y * s + v.z * c);
}

fn rot_y(v: vec3<f32>, angle: f32) -> vec3<f32> {
    let c = cos(angle);
    let s = sin(angle);
    return vec3<f32>(v.x * c + v.z * s, v.y, -v.x * s + v.z * c);
}

@vertex
fn vs_main(vert: VertexInput, inst: ZombieInstanceInput) -> VertexOutput {
    let part = i32(round(vert.normal.w * 127.0));
    let is_quad = inst.pos_scale.w < 0.0;
    let scale = abs(inst.pos_scale.w);
    let yaw = inst.anim_params.x;
    let walk_phase = inst.anim_params.y;
    let death_t = inst.anim_params.z;

    let is_dying = death_t > 0.001;
    let alive_mult = select(1.0, 0.0, is_dying);
    let swing = sin(walk_phase) * alive_mult;
    let bob = abs(sin(walk_phase)) * select(0.055, 0.075, is_quad) * alive_mult;

    let hip_pivot = vec3<f32>(0.0, 0.76, 0.0);
    let neck_pivot = vec3<f32>(0.0, 1.44, 0.02);
    let tail_root = vec3<f32>(0.0, 0.78, -0.18);
    let tail_mid = vec3<f32>(0.0, 0.86, -1.15);

    let lean = select(0.24, 1.18, is_quad);
    let body_drop = select(0.0, 0.28, is_quad);

    var p = vert.pos;
    var n = vert.normal.xyz;

    if (part == 4 || part == 5) {
        let side = select(-0.16, 0.16, part == 5);
        let sign_s = select(1.0, -1.0, part == 5);
        let pivot = vec3<f32>(side, 0.76, -0.02);
        if (is_quad) {
            let gallop_leg = -sin(walk_phase + select(0.0, 0.16, part == 5)) * 0.85 * alive_mult;
            let rel = p - pivot;
            let crouched = vec3<f32>(rel.x, rel.y * 0.72, rel.z);
            let angle = 0.42 + gallop_leg;
            p = pivot + rot_x(crouched, angle);
            n = rot_x(n, angle);
            p.y = p.y - body_drop + bob * 0.5;
        } else {
            let angle = sign_s * swing * 0.62;
            p = pivot + rot_x(p - pivot, angle);
            n = rot_x(n, angle);
        }
    } else if (part == 2 || part == 3) {
        let side = select(-0.30, 0.30, part == 3);
        let sign_s = select(1.0, -1.0, part == 3);
        let pivot = vec3<f32>(side, 1.32, 0.04);
        if (is_quad) {
            let gallop_arm = sin(walk_phase + 0.6 + select(0.0, 0.15, part == 3)) * 0.75 * alive_mult;
            let angle = -lean + gallop_arm;
            p = pivot + rot_x(p - pivot, angle);
            n = rot_x(n, angle);
        } else {
            let angle = -0.85 + sign_s * swing * 0.35;
            p = pivot + rot_x(p - pivot, angle);
            n = rot_x(n, angle);
        }
        p = hip_pivot + rot_x(p - hip_pivot, lean);
        n = rot_x(n, lean);
        p.y = p.y - body_drop + bob;
    } else if (part == 6 || part == 7) {
        let yaw1 = sin(walk_phase * 1.65) * 0.48 * alive_mult;
        let pitch1 = cos(walk_phase * 1.3) * 0.22 * alive_mult;

        if (part == 7) {
            let yaw2 = sin(walk_phase * 1.65 - 1.1) * 0.72 * alive_mult;
            let pitch2 = cos(walk_phase * 1.3 - 0.8) * 0.35 * alive_mult;
            let d2 = p - tail_mid;
            p = tail_mid + rot_y(rot_x(d2, pitch2), yaw2);
            n = rot_y(rot_x(n, pitch2), yaw2);
        }

        let d1 = p - tail_root;
        p = tail_root + rot_y(rot_x(d1, pitch1), yaw1);
        n = rot_y(rot_x(n, pitch1), yaw1);

        let attached_root = hip_pivot + rot_x(tail_root - hip_pivot, lean);
        p = p + (attached_root - tail_root);
        p.y = p.y - body_drop + bob * 0.8;
    } else {
        if (part == 1) {
            let head_counter = select(-0.14, -0.82, is_quad);
            p = neck_pivot + rot_x(p - neck_pivot, head_counter);
            n = rot_x(n, head_counter);
        }
        p = hip_pivot + rot_x(p - hip_pivot, lean);
        n = rot_x(n, lean);
        p.y = p.y - body_drop + bob;
    }

    if (is_dying) {
        let fall_pivot = vec3<f32>(0.0, 0.14, 0.0);
        let fall_angle = death_t * 1.48;
        p = fall_pivot + rot_x(p - fall_pivot, fall_angle);
        n = rot_x(n, fall_angle);
        p.y = p.y - death_t * 0.05;
    }

    let world_pos = inst.pos_scale.xyz + rot_y(p, yaw) * scale;
    let world_pos4 = vec4<f32>(world_pos, 1.0);

    var out: VertexOutput;
    out.clip_pos = scene.view_proj * world_pos4;
    out.world_pos = world_pos;
    out.world_normal = normalize(rot_y(n, yaw));
    out.vert_color = vert.color.rgb;
    out.inst_color = inst.inst_color;
    out.light_pos = scene.light_view_proj * world_pos4;
    out.local_pos = vert.pos;
    out.local_normal = normalize(vert.normal.xyz);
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

    // Local-space planar UVs avoid chitin micro-detail swimming while moving
    let abs_ln = abs(in.local_normal);
    var chitin_uv: vec2<f32>;
    if (abs_ln.y >= abs_ln.x && abs_ln.y >= abs_ln.z) {
        chitin_uv = in.local_pos.xz * 1.65;
    } else if (abs_ln.x >= abs_ln.z) {
        chitin_uv = in.local_pos.zy * 1.65;
    } else {
        chitin_uv = in.local_pos.xy * 1.65;
    }

    let dp1 = dpdx(in.world_pos);
    let dp2 = dpdy(in.world_pos);
    let duv1 = dpdx(chitin_uv);
    let duv2 = dpdy(chitin_uv);
    let tex_lod = clamp(log2(max(max(length(duv1), length(duv2)) * 256.0, 1e-4)), 0.0, 8.0);

    let dp2perp = cross(dp2, geo_n);
    let dp1perp = cross(geo_n, dp1);
    let t_raw = dp2perp * duv1.x + dp1perp * duv2.x;
    let b_raw = dp2perp * duv1.y + dp1perp * duv2.y;
    let invmax_sq = max(dot(t_raw, t_raw), dot(b_raw, b_raw));
    let has_tbn = invmax_sq > 1e-10;
    let invmax = select(0.0, inverseSqrt(max(invmax_sq, 1e-10)), has_tbn);
    let t_vec = t_raw * invmax;
    let b_vec = b_raw * invmax;

    let ar = textureSampleLevel(mat_albedo_rough, mat_sampler, chitin_uv, MAT_ORGANIC_LAYER, tex_lod);
    let nh = textureSampleLevel(mat_normal_height, mat_sampler, chitin_uv, MAT_ORGANIC_LAYER, tex_lod);

    // Subtle organic chitin micro-relief (smoother than fabric for wet dome reflections)
    let nx = (nh.r * 2.0 - 1.0) * 0.42;
    let ny = (nh.g * 2.0 - 1.0) * 0.42;
    let nz = sqrt(max(1.0 - nx * nx - ny * ny, 0.01));
    let n = select(geo_n, normalize(t_vec * nx + b_vec * ny + geo_n * nz), has_tbn);

    let to_cam = scene.camera_pos.xyz - in.world_pos;
    let dist = length(to_cam);
    let v = to_cam / max(dist, 1e-4);

    let fog_start = scene.sun_color.w;
    let fog_end = max(scene.fog_color.w, fog_start + 0.001);
    let fog_linear = clamp((dist - fog_start) / (fog_end - fog_start), 0.0, 1.0);
    let fog_t = fog_linear * fog_linear * (3.0 - 2.0 * fog_linear);

    let l = normalize(scene.sun_dir.xyz);
    let n_dot_v = max(dot(n, v), 0.001);
    let n_dot_l = max(dot(n, l), 0.0);

    var shadow = 0.0;
    if (n_dot_l > 0.001) {
        shadow = sample_shadow_poisson_pcf(in.light_pos, n_dot_l, in.clip_pos.xy);
    }

    let hit_flash = clamp(in.inst_color.a, 0.0, 1.0);
    let albedo_mod = mix(vec3<f32>(0.90), ar.rgb * 1.9, 0.45);
    let raw_albedo = clamp(in.vert_color * in.inst_color.rgb * albedo_mod, vec3<f32>(0.0), vec3<f32>(1.2));
    let flash_color = vec3<f32>(0.35, 2.2, 0.25);
    let albedo = mix(raw_albedo, vec3<f32>(0.25, 0.95, 0.20), hit_flash * 0.30);

    // Glossy wet-chitin PBR response: low roughness ~0.22 & elevated dielectric F0
    let roughness = clamp(0.16 + ar.a * 0.14, 0.14, 0.34);
    let ao = mix(0.65, nh.b, 0.55);
    let f0 = vec3<f32>(0.085, 0.095, 0.105);

    var color = eval_ggx_light(
        n,
        v,
        l,
        scene.sun_color.rgb * (2.8 * shadow),
        albedo,
        roughness,
        f0,
        n_dot_v,
    );

    let hemi_t = clamp(n.y * 0.5 + 0.5, 0.0, 1.0);
    let ambient_strength = max(scene.sun_dir.w, 0.04);
    let irrad = mix(scene.ground_color.rgb, scene.sky_color.rgb, hemi_t) * ambient_strength;
    color = color + albedo * irrad * ao;

    // Wet clearcoat sky/environment reflection lobe so black chitin gleams eerily even in Night mode
    let r_vec = reflect(-v, n);
    let env_t = clamp(r_vec.y * 0.5 + 0.5, 0.0, 1.0);
    let env_col = mix(scene.ground_color.rgb * 0.5, scene.sky_color.rgb * 1.45, env_t);
    let fres_env = fresnel_schlick(n_dot_v, f0);
    color = color + env_col * fres_env * (0.48 + ambient_strength * 0.45);

    // Tactical flashlight spotlight
    if (scene.flash_dir.w > 0.01) {
        let to_frag = in.world_pos - scene.flash_pos.xyz;
        let d = length(to_frag);
        let dir = to_frag / max(d, 1e-4);
        let cos_theta = dot(dir, normalize(scene.flash_dir.xyz));
        let cone = smoothstep(0.75, 0.94, cos_theta);
        let range_fade = clamp(1.0 - d / 30.0, 0.0, 1.0);
        let atten = (range_fade * range_fade) / (1.0 + 0.040 * d + 0.009 * d * d);
        let spot_rad = vec3<f32>(4.2, 3.85, 3.25) * (scene.flash_dir.w * cone * atten);
        color = color + eval_ggx_light(n, v, -dir, spot_rad, albedo, roughness, f0, n_dot_v);
    }

    // Warm muzzle flash point light
    if (scene.flash_pos.w > 0.01) {
        let to_frag = in.world_pos - scene.flash_pos.xyz;
        let d = length(to_frag);
        let dir = to_frag / max(d, 1e-4);
        let range_fade = clamp(1.0 - d / 16.0, 0.0, 1.0);
        let atten = (range_fade * range_fade) / (1.0 + 0.14 * d + 0.07 * d * d);
        let muz_rad = vec3<f32>(6.8, 3.8, 1.35) * (scene.flash_pos.w * atten);
        color = color + eval_ggx_light(n, v, -dir, muz_rad, albedo, roughness, f0, n_dot_v);
    }

    // Cool wet rim sheen + HDR glowing acid-green hit flash (triggers bloom!)
    let rim = pow(1.0 - n_dot_v, 2.6) * (0.45 + 0.55 * clamp(n.y * 0.5 + 0.5, 0.0, 1.0));
    let rim_tint = mix(scene.sky_color.rgb, vec3<f32>(0.42, 0.62, 0.72), 0.58);
    color = color + rim_tint * (rim * 0.16)
        + flash_color * (hit_flash * 0.35);

    let sun_dot = max(dot(-v, l), 0.0);
    let sun_glare = pow(sun_dot, 8.0) * 0.32 * scene.sun_color.rgb;
    let fog_col = scene.fog_color.rgb + sun_glare;

    // Linear HDR output (bloom.wgsl performs bloom + ACES tonemapping)
    // Saturated vertex accents mark bioluminescent tissue.
    color = color + vec3<f32>(0.035, 0.78, 0.54) * max(in.vert_color.g - in.vert_color.r - 0.45, 0.0);
    return vec4<f32>(mix(color, fog_col, fog_t), 1.0);
}
