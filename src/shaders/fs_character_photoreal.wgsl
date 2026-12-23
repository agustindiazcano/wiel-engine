// PHOTOREAL characters: painted color, tangent-space normal map and roughness.
@fragment
fn fs_character(in: VertexOutput) -> @location(0) vec4<f32> {
    let layer = i32(in.mat_id);
    let uv = in.obj_pos.xy;
    let color = textureSample(char_color, char_sampler, uv, layer).rgb;
    let detail = textureSample(char_detail, char_sampler, uv, layer);

    // Cotangent frame from screen-space derivatives (no tangents in the vertex format).
    let geo_n = normalize(in.world_normal.xyz);
    let dp1 = dpdx(in.world_pos.xyz);
    let dp2 = dpdy(in.world_pos.xyz);
    let duv1 = dpdx(uv);
    let duv2 = dpdy(uv);
    let dp2perp = cross(dp2, geo_n);
    let dp1perp = cross(geo_n, dp1);
    let t = dp2perp * duv1.x + dp1perp * duv2.x;
    let b = dp2perp * duv1.y + dp1perp * duv2.y;
    let len2 = max(dot(t, t), dot(b, b));
    let inv = select(0.0, inverseSqrt(max(len2, 1e-20)), len2 > 1e-20);
    let xy = vec2<f32>(detail.a, detail.g) * 2.0 - 1.0;
    let nz = sqrt(max(1.0 - dot(xy, xy), 0.01));
    let n = normalize((t * xy.x + b * xy.y) * inv + geo_n * nz);

    if (is_thermal()) {
        // Bodies are the hottest thing on the ground.
        return vec4<f32>(vec3<f32>(0.80 + 0.20 * normalize(in.world_normal.xyz).y), 1.0);
    }
    let v = normalize(scene.camera_pos.xyz - in.world_pos.xyz);
    return shade(in, vec4<f32>(color * 0.5, detail.r), 1.0, geo_n, n, in.mat_params, v, glare_fog(v));
}
