// TOASTER characters: one color fetch and the interpolated normal.
@fragment
fn fs_character(in: VertexOutput) -> @location(0) vec4<f32> {
    let color = textureSample(char_color, char_sampler, in.uv_pos.xy, i32(in.mat_id)).rgb;
    let to_cam = scene.camera_pos.xyz - in.world_pos;
    return shade(in, vec4<f32>(color * 0.5, 0.82), vec4<f32>(0.0, 0.0, 0.0, 0.04), to_cam, length(to_cam));
}
