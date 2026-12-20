struct SceneUniform {
    view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    sun_dir: vec4<f32>,
    sun_color: vec4<f32>,
    fog_color: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> scene: SceneUniform;

struct VertexInput {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec4<f32>, // xyz = normal, w = part_id / 127.0
};

struct ZombieInstanceInput {
    @location(3) pos_scale: vec4<f32>,   // xyz = world base pos, w = signed scale (< 0.0 => quadruped Runner)
    @location(4) anim_params: vec3<f32>, // x = yaw (rad), y = walk_phase (rad), z = death_t (0..1)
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
fn vs_main(vert: VertexInput, inst: ZombieInstanceInput) -> @builtin(position) vec4<f32> {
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

    if (part == 4 || part == 5) {
        let side = select(-0.16, 0.16, part == 5);
        let sign_s = select(1.0, -1.0, part == 5);
        let pivot = vec3<f32>(side, 0.76, -0.02);
        if (is_quad) {
            let gallop_leg = -sin(walk_phase + select(0.0, 0.16, part == 5)) * 0.85 * alive_mult;
            let rel = p - pivot;
            let crouched = vec3<f32>(rel.x, rel.y * 0.72, rel.z);
            p = pivot + rot_x(crouched, 0.42 + gallop_leg);
            p.y = p.y - body_drop + bob * 0.5;
        } else {
            p = pivot + rot_x(p - pivot, sign_s * swing * 0.62);
        }
    } else if (part == 2 || part == 3) {
        let side = select(-0.30, 0.30, part == 3);
        let sign_s = select(1.0, -1.0, part == 3);
        let pivot = vec3<f32>(side, 1.32, 0.04);
        if (is_quad) {
            let gallop_arm = sin(walk_phase + 0.6 + select(0.0, 0.15, part == 3)) * 0.75 * alive_mult;
            p = pivot + rot_x(p - pivot, -lean + gallop_arm);
        } else {
            p = pivot + rot_x(p - pivot, -0.85 + sign_s * swing * 0.35);
        }
        p = hip_pivot + rot_x(p - hip_pivot, lean);
        p.y = p.y - body_drop + bob;
    } else if (part == 6 || part == 7) {
        let yaw1 = sin(walk_phase * 1.65) * 0.48 * alive_mult;
        let pitch1 = cos(walk_phase * 1.3) * 0.22 * alive_mult;

        if (part == 7) {
            let yaw2 = sin(walk_phase * 1.65 - 1.1) * 0.72 * alive_mult;
            let pitch2 = cos(walk_phase * 1.3 - 0.8) * 0.35 * alive_mult;
            p = tail_mid + rot_y(rot_x(p - tail_mid, pitch2), yaw2);
        }

        p = tail_root + rot_y(rot_x(p - tail_root, pitch1), yaw1);
        let attached_root = hip_pivot + rot_x(tail_root - hip_pivot, lean);
        p = p + (attached_root - tail_root);
        p.y = p.y - body_drop + bob * 0.8;
    } else {
        if (part == 1) {
            let head_counter = select(-0.14, -0.82, is_quad);
            p = neck_pivot + rot_x(p - neck_pivot, head_counter);
        }
        p = hip_pivot + rot_x(p - hip_pivot, lean);
        p.y = p.y - body_drop + bob;
    }

    if (is_dying) {
        let fall_pivot = vec3<f32>(0.0, 0.14, 0.0);
        p = fall_pivot + rot_x(p - fall_pivot, death_t * 1.48);
        p.y = p.y - death_t * 0.05;
    }

    let world_pos = inst.pos_scale.xyz + rot_y(p, yaw) * scale;
    return scene.light_view_proj * vec4<f32>(world_pos, 1.0);
}
