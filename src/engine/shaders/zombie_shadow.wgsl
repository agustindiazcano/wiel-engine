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
    @location(3) pos_scale: vec4<f32>,   // xyz = world base pos, w = uniform scale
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

    if (part == 4) {
        let pivot = vec3<f32>(-0.15, 0.68, 0.0);
        p = pivot + rot_x(p - pivot, swing * 0.58);
    } else if (part == 5) {
        let pivot = vec3<f32>(0.15, 0.68, 0.0);
        p = pivot + rot_x(p - pivot, -swing * 0.58);
    } else if (part == 2) {
        let pivot = vec3<f32>(-0.34, 1.28, 0.0);
        p = pivot + rot_x(p - pivot, -1.18 + swing * 0.25);
        p = hip_pivot + rot_x(p - hip_pivot, lean);
        p.y = p.y + bob;
    } else if (part == 3) {
        let pivot = vec3<f32>(0.34, 1.28, 0.0);
        p = pivot + rot_x(p - pivot, -1.18 - swing * 0.25);
        p = hip_pivot + rot_x(p - hip_pivot, lean);
        p.y = p.y + bob;
    } else {
        p = hip_pivot + rot_x(p - hip_pivot, lean);
        p.y = p.y + bob;
    }

    if (is_dying) {
        let fall_pivot = vec3<f32>(0.0, 0.12, 0.0);
        p = fall_pivot + rot_x(p - fall_pivot, death_t * 1.48);
        p.y = p.y - death_t * 0.05;
    }

    let world_pos = inst.pos_scale.xyz + rot_y(p, yaw) * inst.pos_scale.w;
    return scene.light_view_proj * vec4<f32>(world_pos, 1.0);
}
