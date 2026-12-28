// Per-vertex skeletal screen-space velocity delta for moving textured characters.
// Prepended with `common.wgsl` and `character_vs.wgsl`.

struct CharVelOut {
    @builtin(position) @invariant clip_pos: vec4<f32>,
    @location(0) cam_prev_clip: vec4<f32>,
    @location(1) obj_prev_clip: vec4<f32>,
};

fn prev_skin_matrix(v: SkinnedInput) -> mat4x4<f32> {
    return character.prev_bones[v.joints.x] * v.weights.x
        + character.prev_bones[v.joints.y] * v.weights.y
        + character.prev_bones[v.joints.z] * v.weights.z
        + character.prev_bones[v.joints.w] * v.weights.w;
}

@vertex
fn vs_character_velocity(v: SkinnedInput) -> CharVelOut {
    let curr_world = skin_matrix(v) * vec4<f32>(v.pos, 1.0);
    let prev_world = prev_skin_matrix(v) * vec4<f32>(v.pos, 1.0);
    var out: CharVelOut;
    out.clip_pos = scene.view_proj * curr_world;
    out.cam_prev_clip = scene.prev_view_proj * curr_world;
    out.obj_prev_clip = scene.prev_view_proj * prev_world;
    return out;
}

@fragment
fn fs_character_velocity(in: CharVelOut) -> @location(0) vec4<f32> {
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
