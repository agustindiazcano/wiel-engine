// TOASTER characters: one color fetch and the interpolated normal.
@fragment
fn fs_character(in: VertexOutput) -> @location(0) vec4<f32> {
    let color = textureSample(char_color, char_sampler, in.obj_pos.xy, i32(in.mat_id)).rgb;
    if (is_thermal()) {
        // Bodies are the hottest thing on the ground.
        return vec4<f32>(vec3<f32>(0.80 + 0.20 * normalize(in.world_normal.xyz).y), 1.0);
    }
    return shade(in, vec4<f32>(color * 0.5, 0.82), in.mat_params);
}
