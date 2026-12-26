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
    let dndx = dpdx(in.world_normal.xyz);
    let dndy = dpdy(in.world_normal.xyz);
    let duv1 = dpdx(uv);
    let duv2 = dpdy(uv);
    let dp2perp = cross(dp2, geo_n);
    let dp1perp = cross(geo_n, dp1);
    let t = dp2perp * duv1.x + dp1perp * duv2.x;
    let b = dp2perp * duv1.y + dp1perp * duv2.y;
    let len2 = max(dot(t, t), dot(b, b));
    let inv = select(0.0, inverseSqrt(max(len2, 1e-20)), len2 > 1e-20);
    var xy = vec2<f32>(detail.a, detail.g) * 2.0 - 1.0;
    var rough = detail.r;
    let to_cam = scene.camera_pos.xyz - in.world_pos.xyz;
    let dist = length(to_cam);
    var col_out = color;
    if (FX) {
        rough = specular_aa_roughness(rough, dndx, dndy);
        let zoom = scene.fx[7].w;
        // Close-range Character Shader Twin (< 4.5 m * zoom): ripstop uniform weave, skin pores,
        // subtle dermal warmth & natural periodic eye-glint/blink modulation.
        if (scene.fx[6].z > 0.0 && dist < 4.5 * zoom) {
            let near = 1.0 - smoothstep(0.9 * zoom, 4.5 * zoom, dist);
            let is_skin = step(color.g + 0.04, color.r) * step(color.b + 0.02, color.g);
            let weave = vec2<f32>(sin(uv.x * 1650.0), sin(uv.y * 1650.0)) * 0.14;
            let pores = vec2<f32>(air_noise(uv * 420.0) - 0.5, air_noise(uv * 420.0 + 7.3) - 0.5) * 0.16;
            xy = xy + mix(weave, pores, is_skin) * near;
            rough = clamp(rough + mix(weave.x * 0.06, pores.x * 0.05, is_skin) * near, 0.12, 0.96);
            // Subtle warm subsurface lift on skin at grazing light + wet cornea crispness.
            col_out = col_out * (vec3<f32>(1.0) + vec3<f32>(0.06, 0.015, 0.0) * is_skin * near);
            let blink_phase = fract(scene.camera_pos.w * 0.23 + in.world_pos.x * 0.17);
            let blink = smoothstep(0.955, 0.978, blink_phase) * (1.0 - smoothstep(0.978, 0.996, blink_phase));
            let is_eye_dark = (1.0 - is_skin) * step(max(color.r, max(color.g, color.b)), 0.18) * step(1.45, in.world_pos.y);
            rough = mix(rough, 0.14, is_eye_dark * (1.0 - blink) * near);
            col_out = mix(col_out, col_out * 0.65 + vec3<f32>(0.18, 0.12, 0.10), is_eye_dark * blink * near * 0.55);
        }
    }
    let nz = sqrt(max(1.0 - clamp(dot(xy, xy), 0.0, 0.99), 0.01));
    let n = normalize((t * xy.x + b * xy.y) * inv + geo_n * nz);

    if (is_thermal()) {
        // Bodies are the hottest thing on the ground.
        return vec4<f32>(vec3<f32>(0.80 + 0.20 * normalize(in.world_normal.xyz).y), 1.0);
    }
    let v = to_cam / max(dist, 1e-4);
    return shade(in, vec4<f32>(col_out * 0.5, rough), 1.0, geo_n, n, in.mat_params, v, glare_fog(v));
}
