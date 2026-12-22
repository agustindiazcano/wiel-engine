// TOASTER characters: one color fetch and the interpolated normal.
@fragment
fn fs_character(in: VertexOutput) -> @location(0) vec4<f32> {
    let color = textureSample(char_color, char_sampler, in.obj_pos.xy, i32(in.mat_id)).rgb;
    return shade(in, vec4<f32>(color * 0.5, 0.82), in.mat_params);
}
