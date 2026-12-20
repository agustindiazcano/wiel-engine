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
            // Counter-pitch from torso lean so clawed arms reach down to the ground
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

        // Keep tail root welded seamlessly to the pitched pelvis/spine without pointing straight up
        let attached_root = hip_pivot + rot_x(tail_root - hip_pivot, lean);
        p = p + (attached_root - tail_root);
        p.y = p.y - body_drop + bob * 0.8;
    } else {
        // Torso (0) & Head (1)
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
    return out;
}

fn sample_shadow_pcf(light_pos: vec4<f32>, n_dot_l: f32) -> f32 {
    let inv_w = 1.0 / max(light_pos.w, 1e-6);
    let proj = light_pos.xyz * inv_w;
    let uv = vec2<f32>(proj.x * 0.5 + 0.5, proj.y * -0.5 + 0.5);

    let in_bounds = uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0 && proj.z >= 0.0 && proj.z <= 1.0;
    if (!in_bounds) {
        return 1.0;
    }

    let bias = max(0.0028 * (1.0 - max(n_dot_l, 0.0)), 0.0008);
    let texel = 1.0 / vec2<f32>(textureDimensions(shadow_map));

    let depth_ref = proj.z - bias;
    // Early-out: the 4 corner taps first. If they agree (fully lit / fully shadowed, i.e. most
    // pixels) the 3x3 average equals them; only penumbra pixels pay for the remaining 5 taps.
    var corners = 0.0;
    for (var i = 0; i < 4; i = i + 1) {
        let o = vec2<f32>(f32((i & 1) * 2 - 1), f32((i >> 1u) * 2 - 1)) * texel;
        corners = corners + textureSampleCompareLevel(shadow_map, shadow_sampler, clamp(uv + o, vec2<f32>(0.0), vec2<f32>(1.0)), depth_ref);
    }
    if (corners <= 0.0 || corners >= 4.0) {
        return corners * 0.25;
    }
    var sum = corners;
    for (var y = -1; y <= 1; y = y + 1) {
        for (var x = -1; x <= 1; x = x + 1) {
            if (x != 0 && y != 0) {
                continue; // corners already sampled
            }
            let offset = vec2<f32>(f32(x), f32(y)) * texel;
            sum = sum + textureSampleCompareLevel(
                shadow_map,
                shadow_sampler,
                clamp(uv + offset, vec2<f32>(0.0), vec2<f32>(1.0)),
                depth_ref,
            );
        }
    }
    return sum / 9.0;
}

fn eval_tactical_lights(world_pos: vec3<f32>, n: vec3<f32>, v: vec3<f32>) -> vec4<f32> {
    var diff = vec3<f32>(0.0);
    var spec_accum = 0.0;

    // Tactical flashlight cone with crisp wet-chitin glint
    if (scene.flash_dir.w > 0.01) {
        let to_frag = world_pos - scene.flash_pos.xyz;
        let d = length(to_frag);
        let dir = to_frag / max(d, 1e-4);
        let cos_theta = dot(dir, normalize(scene.flash_dir.xyz));
        let cone = smoothstep(0.75, 0.94, cos_theta);
        let range_fade = clamp(1.0 - d / 28.0, 0.0, 1.0);
        let atten = (range_fade * range_fade) / (1.0 + 0.045 * d + 0.010 * d * d);
        let ndotl = max(dot(n, -dir), 0.0);
        let power = scene.flash_dir.w * cone * atten;
        diff = diff + vec3<f32>(1.45, 1.36, 1.15) * (power * clamp((ndotl + 0.22) / 1.22, 0.0, 1.0));
        let h_fl = normalize(-dir + v);
        spec_accum = spec_accum + pow(max(dot(n, h_fl), 0.0), 64.0) * 0.95 * power * ndotl;
    }

    // Warm muzzle flash point light
    if (scene.flash_pos.w > 0.01) {
        let to_frag = world_pos - scene.flash_pos.xyz;
        let d = length(to_frag);
        let dir = to_frag / max(d, 1e-4);
        let range_fade = clamp(1.0 - d / 14.0, 0.0, 1.0);
        let atten = (range_fade * range_fade) / (1.0 + 0.16 * d + 0.08 * d * d);
        let ndotl = max(dot(n, -dir), 0.0);
        let power = scene.flash_pos.w * atten;
        diff = diff + vec3<f32>(2.35, 1.42, 0.55) * (power * clamp((ndotl + 0.15) / 1.15, 0.0, 1.0));
        let h_mz = normalize(-dir + v);
        spec_accum = spec_accum + pow(max(dot(n, h_mz), 0.0), 48.0) * 0.85 * power * ndotl;
    }

    return vec4<f32>(diff, spec_accum);
}

fn tonemap_aces(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let dist = distance(in.world_pos, scene.camera_pos.xyz);
    let fog_start = scene.sun_color.w;
    let fog_end = max(scene.fog_color.w, fog_start + 0.001);
    let fog_linear = clamp((dist - fog_start) / (fog_end - fog_start), 0.0, 1.0);
    let fog_t = fog_linear * fog_linear * (3.0 - 2.0 * fog_linear);

    let n = normalize(in.world_normal);
    let l = normalize(scene.sun_dir.xyz);
    let v = normalize(scene.camera_pos.xyz - in.world_pos);
    let n_dot_l = max(dot(n, l), 0.0);

    var shadow = 0.0;
    if (n_dot_l > 0.001) {
        shadow = sample_shadow_pcf(in.light_pos, n_dot_l);
    }

    let hit_flash = clamp(in.inst_color.a, 0.0, 1.0);
    let flash_color = vec3<f32>(0.35, 2.2, 0.25);
    let base_color = mix(in.vert_color * in.inst_color.rgb, flash_color, hit_flash);

    // Directional sun / moon
    let direct = scene.sun_color.rgb * n_dot_l * shadow;

    // Glossy wet-chitin crisp specular highlight (Aliens obsidian gleam)
    let h = normalize(l + v);
    let spec = pow(max(dot(n, h), 0.0), 64.0) * 0.55 * n_dot_l * shadow;

    // Cool overhead wet sheen even in shadow/night so black chitin curves read clearly
    let up_h = normalize(vec3<f32>(0.12, 0.96, -0.24) + v);
    let sky_sheen = pow(max(dot(n, up_h), 0.0), 48.0) * 0.10;

    // Time-of-day sky / ground hemisphere ambient
    let hemi_t = clamp(n.y * 0.5 + 0.5, 0.0, 1.0);
    let ambient_strength = max(scene.sun_dir.w, 0.04);
    let ambient = mix(scene.ground_color.rgb, scene.sky_color.rgb, hemi_t) * ambient_strength;

    // Dynamic tactical flashlight & muzzle flash (+ wet specular glint)
    let dyn = eval_tactical_lights(in.world_pos, n, v);

    // Strong cool wet rim sheen so obsidian Xenomorph silhouettes pop cleanly in Night mode
    let n_dot_v = max(dot(n, v), 0.0);
    let rim = pow(1.0 - n_dot_v, 2.6) * (0.45 + 0.55 * clamp(n.y * 0.5 + 0.5, 0.0, 1.0));
    let rim_tint = mix(scene.sky_color.rgb, vec3<f32>(0.42, 0.62, 0.72), 0.58);
    let rim_light = rim_tint * rim * 0.30;

    var lit = base_color * (ambient + direct + dyn.xyz)
        + rim_light * (0.16 + base_color * 0.8)
        + (scene.sun_color.rgb * spec + vec3<f32>(0.45, 0.62, 0.75) * sky_sheen * (ambient_strength + 0.35))
        + vec3<f32>(0.90, 0.95, 1.0) * dyn.w
        + flash_color * (hit_flash * 0.65);

    // Atmospheric distance fog
    // Saturated vertex accents mark bioluminescent tissue.
    lit = lit + vec3<f32>(0.035, 0.78, 0.54) * max(in.vert_color.g - in.vert_color.r - 0.45, 0.0);
    lit = mix(lit, scene.fog_color.rgb, fog_t);

    // Subtle filmic tone mapping
    return vec4<f32>(tonemap_aces(lit), 1.0);
}
