// Per-object screen-space velocity delta for moving rigid/instanced meshes.
// Writes `obj_old_uv - cam_old_uv` into an Rg16Float render target so static pixels stay (0, 0).

struct VelocityInstanceInput {
    @location(3) row_0: vec4<f32>,
    @location(4) row_1: vec4<f32>,
    @location(5) row_2: vec4<f32>,
    @location(6) prev_row_0: vec4<f32>,
    @location(7) prev_row_1: vec4<f32>,
    @location(8) prev_row_2: vec4<f32>,
};

struct VelOut {
    @builtin(position) @invariant clip_pos: vec4<f32>,
    @location(0) cam_prev_clip: vec4<f32>,
    @location(1) obj_prev_clip: vec4<f32>,
};

@vertex
fn vs_velocity(vert: VertexInput, inst: VelocityInstanceInput) -> VelOut {
    let p = vec4<f32>(vert.pos, 1.0);
    let curr_world = apply_wind(vec3<f32>(dot(inst.row_0, p), dot(inst.row_1, p), dot(inst.row_2, p)), vert.normal.w);
    let prev_world = apply_wind(vec3<f32>(dot(inst.prev_row_0, p), dot(inst.prev_row_1, p), dot(inst.prev_row_2, p)), vert.normal.w);
    var out: VelOut;
    out.clip_pos = scene.view_proj * vec4<f32>(curr_world, 1.0);
    out.cam_prev_clip = scene.prev_view_proj * vec4<f32>(curr_world, 1.0);
    out.obj_prev_clip = scene.prev_view_proj * vec4<f32>(prev_world, 1.0);
    return out;
}

@fragment
fn fs_velocity(in: VelOut) -> @location(0) vec4<f32> {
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
