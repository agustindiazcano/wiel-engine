@fragment
fn fs_refract_fft(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_pos.xyz;
    let plane = normalize(cross(dpdy(p), dpdx(p)));
    let up = plane * select(1.0, -1.0, plane.y < 0.0);
    let shadow = refraction_shadow(in);
    let local_id = u32(in.mat_params.w);
    if (in.mat_id == MAT_GLASS) {
        return glass_surface(p, normalize(in.world_normal.xyz), in.tint.rgb, shadow, in.clip_pos.xy);
    }
    if (golden_optics() && local_id == 0u) {
        return golden_surface(p, shadow, in.clip_pos.xy);
    }
    if (local_id > 0u || scene.light_count.y < 0.5) {
        return resolve_water(in, analytic_water(p, in.tint.rgb, shadow, in.clip_pos.xy, local_id), shadow, up);
    }
    return resolve_water(in, fft_water(in, shadow, defers_water_view(ocean_r.optics, 0.0)), shadow, up);
}
