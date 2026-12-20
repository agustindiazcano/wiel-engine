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
    @location(3) pos_scale: vec4<f32>,   // xyz = world base pos (y = terrain height), w = uniform scale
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
    let yaw = inst.anim_params.x;
    let walk_phase = inst.anim_params.y;
    let death_t = inst.anim_params.z;

    let is_dying = death_t > 0.001;
    let alive_mult = select(1.0, 0.0, is_dying);
    let swing = sin(walk_phase) * alive_mult;
    let bob = abs(sin(walk_phase)) * 0.06 * alive_mult;
    let lean = 0.18;
    let hip_pivot = vec3<f32>(0.0, 0.68, 0.0);

    var p = vert.pos;
    var n = vert.normal.xyz;

    if (part == 4) {
        // Left leg: hip pivot (-0.15, 0.68, 0.0)
        let pivot = vec3<f32>(-0.15, 0.68, 0.0);
        let angle = swing * 0.58;
        p = pivot + rot_x(p - pivot, angle);
        n = rot_x(n, angle);
    } else if (part == 5) {
        // Right leg: hip pivot (0.15, 0.68, 0.0)
        let pivot = vec3<f32>(0.15, 0.68, 0.0);
        let angle = -swing * 0.58;
        p = pivot + rot_x(p - pivot, angle);
        n = rot_x(n, angle);
    } else if (part == 2) {
        // Left arm: shoulder pivot (-0.34, 1.28, 0.0)
        let pivot = vec3<f32>(-0.34, 1.28, 0.0);
        let angle = -1.18 + swing * 0.25;
        p = pivot + rot_x(p - pivot, angle);
        n = rot_x(n, angle);
        // Follow torso forward lean & bob so shoulder remains attached
        p = hip_pivot + rot_x(p - hip_pivot, lean);
        n = rot_x(n, lean);
        p.y = p.y + bob;
    } else if (part == 3) {
        // Right arm: shoulder pivot (0.34, 1.28, 0.0)
        let pivot = vec3<f32>(0.34, 1.28, 0.0);
        let angle = -1.18 - swing * 0.25;
        p = pivot + rot_x(p - pivot, angle);
        n = rot_x(n, angle);
        // Follow torso forward lean & bob so shoulder remains attached
        p = hip_pivot + rot_x(p - hip_pivot, lean);
        n = rot_x(n, lean);
        p.y = p.y + bob;
    } else {
        // Torso (0) & Head (1): subtle shambling bob & forward lean around hip y=0.68
        p = hip_pivot + rot_x(p - hip_pivot, lean);
        n = rot_x(n, lean);
        p.y = p.y + bob;
    }

    if (is_dying) {
        let fall_pivot = vec3<f32>(0.0, 0.12, 0.0);
        let fall_angle = death_t * 1.48;
        p = fall_pivot + rot_x(p - fall_pivot, fall_angle);
        n = rot_x(n, fall_angle);
        p.y = p.y - death_t * 0.05;
    }

    let scale = inst.pos_scale.w;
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

fn eval_tactical_lights(world_pos: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    var extra = vec3<f32>(0.0);

    // Lightweight tactical flashlight cone
    if (scene.flash_dir.w > 0.01) {
        let to_frag = world_pos - scene.flash_pos.xyz;
        let d = length(to_frag);
        let dir = to_frag / max(d, 1e-4);
        let cos_theta = dot(dir, normalize(scene.flash_dir.xyz));
        let cone = smoothstep(0.75, 0.94, cos_theta);
        let range_fade = clamp(1.0 - d / 28.0, 0.0, 1.0);
        let atten = (range_fade * range_fade) / (1.0 + 0.045 * d + 0.010 * d * d);
        let ndotl = clamp((dot(n, -dir) + 0.22) / 1.22, 0.0, 1.0);
        extra = extra + vec3<f32>(1.45, 1.36, 1.15) * (scene.flash_dir.w * cone * atten * ndotl);
    }

    // Warm muzzle flash point light
    if (scene.flash_pos.w > 0.01) {
        let to_frag = world_pos - scene.flash_pos.xyz;
        let d = length(to_frag);
        let dir = to_frag / max(d, 1e-4);
        let range_fade = clamp(1.0 - d / 14.0, 0.0, 1.0);
        let atten = (range_fade * range_fade) / (1.0 + 0.16 * d + 0.08 * d * d);
        let ndotl = clamp((dot(n, -dir) + 0.15) / 1.15, 0.0, 1.0);
        extra = extra + vec3<f32>(2.35, 1.42, 0.55) * (scene.flash_pos.w * atten * ndotl);
    }

    return extra;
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
    let flash_color = vec3<f32>(1.75, 1.05, 0.78);
    let base_color = mix(in.vert_color * in.inst_color.rgb, flash_color, hit_flash);

    // Directional sun / moon
    let direct = scene.sun_color.rgb * n_dot_l * shadow;

    // Subtle crisp specular glint on edges/metal/helmets
    let h = normalize(l + v);
    let spec = pow(max(dot(n, h), 0.0), 24.0) * 0.10 * n_dot_l * shadow;

    // Time-of-day sky / ground hemisphere ambient
    let hemi_t = clamp(n.y * 0.5 + 0.5, 0.0, 1.0);
    let ambient_strength = max(scene.sun_dir.w, 0.04);
    let ambient = mix(scene.ground_color.rgb, scene.sky_color.rgb, hemi_t) * ambient_strength;

    // Dynamic tactical flashlight & muzzle flash
    let dyn_light = eval_tactical_lights(in.world_pos, n);

    // Subtle rim light for strong tactical figure-ground separation
    let n_dot_v = max(dot(n, v), 0.0);
    let rim = pow(1.0 - n_dot_v, 3.0) * (0.35 + 0.65 * n_dot_l);
    let rim_color = mix(scene.sky_color.rgb, scene.sun_color.rgb, 0.45);
    let rim_light = rim_color * rim * 0.22;

    var lit = base_color * (ambient + direct + dyn_light)
        + rim_light * (0.35 + base_color)
        + scene.sun_color.rgb * spec
        + flash_color * (hit_flash * 0.45);

    // Atmospheric distance fog
    // Saturated vertex accents mark bioluminescent tissue.
    lit = lit + vec3<f32>(1.4, 0.21, 0.018) * max(in.vert_color.r - in.vert_color.b - 0.73, 0.0);
    lit = mix(lit, scene.fog_color.rgb, fog_t);

    // Subtle filmic tone mapping
    return vec4<f32>(tonemap_aces(lit), 1.0);
}
