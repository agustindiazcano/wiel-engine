// Per-vertex animated screen-space velocity delta for GPU-animated creatures.
// Prepended with `common.wgsl` and the rig's `animate(vert, inst) -> Posed` module.

struct Posed {
    p: vec3<f32>,
    n: vec3<f32>,
};

fn turn(q: Posed, pivot: vec3<f32>, angle: f32) -> Posed {
    let sc = sin_cos(angle);
    return Posed(pivot + rot_x(q.p - pivot, sc), rot_x(q.n, sc));
}

fn creature_world(p: vec3<f32>, yaw: vec2<f32>, inst: CreatureInstance) -> vec3<f32> {
    return inst.pos_scale.xyz + rot_y(p, yaw) * abs(inst.pos_scale.w);
}

struct PrevCreatureInput {
    @location(6) prev_pos_scale: vec4<f32>,
    @location(7) prev_anim_params: vec3<f32>,
    @location(8) prev_inst_color: vec4<f32>,
};

struct CreatureVelOut {
    @builtin(position) @invariant clip_pos: vec4<f32>,
    @location(0) cam_prev_clip: vec4<f32>,
    @location(1) obj_prev_clip: vec4<f32>,
};

@vertex
fn vs_velocity(vert: VertexInput, inst: CreatureInstance, prev: PrevCreatureInput) -> CreatureVelOut {
    let posed = animate(vert, inst);
    let curr_world = creature_world(posed.p, sin_cos(inst.anim_params.x), inst);
    let prev_inst = CreatureInstance(prev.prev_pos_scale, prev.prev_anim_params, prev.prev_inst_color);
    let prev_posed = animate(vert, prev_inst);
    let prev_world = creature_world(prev_posed.p, sin_cos(prev_inst.anim_params.x), prev_inst);
    var out: CreatureVelOut;
    out.clip_pos = scene.view_proj * vec4<f32>(curr_world, 1.0);
    out.cam_prev_clip = scene.prev_view_proj * vec4<f32>(curr_world, 1.0);
    out.obj_prev_clip = scene.prev_view_proj * vec4<f32>(prev_world, 1.0);
    return out;
}

@fragment
fn fs_velocity(in: CreatureVelOut) -> @location(0) vec4<f32> {
    if (in.cam_prev_clip.w <= 1e-4 || in.obj_prev_clip.w <= 1e-4) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    let cam_old_uv = vec2<f32>(
        in.cam_prev_clip.x / in.cam_prev_clip.w * 0.5 + 0.5,
        0.5 - in.cam_prev_clip.y / in.cam_prev_clip.w * 0.5,
    );
    let obj_old_uv = vec2<f32>(
        in.obj_prev_clip.x / in.obj_prev_clip.w * 0.5 + 0.5,
        0.5 - in.obj_prev_clip.y / in.obj_prev_clip.w * 0.5,
    );
    let delta = clamp(obj_old_uv - cam_old_uv, vec2<f32>(-2.0), vec2<f32>(2.0));
    return vec4<f32>(delta, 0.0, 1.0);
}
