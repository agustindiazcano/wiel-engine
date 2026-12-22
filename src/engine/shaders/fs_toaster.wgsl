// TOASTER fragment stage: one albedo/roughness fetch, Lambert + Blinn-Phong, PCF 3x3 with
// early-out, hemisphere ambient, fog and ACES. Shared by static meshes, zombies and xenomorphs.

fn sample_shadow_pcf(light_pos: vec4<f32>, n_dot_l: f32) -> f32 {
    let proj = light_pos.xyz / max(light_pos.w, 1e-6);
    let uv = vec2<f32>(proj.x * 0.5 + 0.5, proj.y * -0.5 + 0.5);
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 || proj.z < 0.0 || proj.z > 1.0) {
        return 1.0;
    }

    let depth_ref = proj.z - max(0.0014 * (1.0 - n_dot_l), 0.0003);
    let texel = 1.0 / vec2<f32>(textureDimensions(shadow_map));
    // Early-out: the 4 corner taps first. If they agree (fully lit / fully shadowed, i.e. most
    // pixels) the 3x3 average equals them; only penumbra pixels pay for the remaining 5 taps.
    var corners = 0.0;
    for (var i = 0; i < 4; i = i + 1) {
        let o = vec2<f32>(f32((i & 1) * 2 - 1), f32((i >> 1u) * 2 - 1)) * texel;
        corners = corners + textureSampleCompareLevel(shadow_map, shadow_sampler, uv + o, depth_ref);
    }
    if (corners <= 0.0 || corners >= 4.0) {
        return corners * 0.25;
    }
    var sum = corners + textureSampleCompareLevel(shadow_map, shadow_sampler, uv, depth_ref);
    sum = sum + textureSampleCompareLevel(shadow_map, shadow_sampler, uv + vec2<f32>(texel.x, 0.0), depth_ref);
    sum = sum + textureSampleCompareLevel(shadow_map, shadow_sampler, uv - vec2<f32>(texel.x, 0.0), depth_ref);
    sum = sum + textureSampleCompareLevel(shadow_map, shadow_sampler, uv + vec2<f32>(0.0, texel.y), depth_ref);
    sum = sum + textureSampleCompareLevel(shadow_map, shadow_sampler, uv - vec2<f32>(0.0, texel.y), depth_ref);
    return sum / 9.0;
}

fn eval_tactical_lights(world_pos: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    var extra = vec3<f32>(0.0);
    if (scene.flash_dir.w <= 0.01 && scene.flash_pos.w <= 0.01) {
        return extra;
    }
    let to_frag = world_pos - scene.flash_pos.xyz;
    let d = length(to_frag);
    let dir = to_frag / max(d, 1e-4);

    // Tactical flashlight cone
    if (scene.flash_dir.w > 0.01) {
        let cone = smoothstep(0.75, 0.94, dot(dir, scene.flash_dir.xyz));
        let range_fade = clamp(1.0 - d / 28.0, 0.0, 1.0);
        let atten = (range_fade * range_fade) / (1.0 + 0.045 * d + 0.010 * d * d);
        let ndotl = clamp((dot(n, -dir) + 0.22) / 1.22, 0.0, 1.0);
        extra = extra + vec3<f32>(1.45, 1.36, 1.15) * (scene.flash_dir.w * cone * atten * ndotl);
    }
    // Warm muzzle flash point light
    if (scene.flash_pos.w > 0.01) {
        let range_fade = clamp(1.0 - d / 14.0, 0.0, 1.0);
        let atten = (range_fade * range_fade) / (1.0 + 0.16 * d + 0.08 * d * d);
        let ndotl = clamp((dot(n, -dir) + 0.15) / 1.15, 0.0, 1.0);
        extra = extra + vec3<f32>(2.35, 1.42, 0.55) * (scene.flash_pos.w * atten * ndotl);
    }
    return extra;
}

// Lighting shared with characters. `ar` = albedo (0.5 neutral) and roughness, `mp` = material_params.
fn shade(in: VertexOutput, ar: vec4<f32>, mp: vec4<f32>, to_cam: vec3<f32>, dist: f32) -> vec4<f32> {
    let flash = in.uv_pos.w;
    let base_color = in.vert_color * in.inst_color.rgb * ar.rgb * 2.0;

    let fog_t = fog_factor(dist);
    let n = normalize(in.world_normal);
    let l = scene.sun_dir.xyz;
    let v = to_cam / max(dist, 1e-4);
    let n_dot_l = max(dot(n, l), 0.0);

    var shadow = 0.0;
    if (n_dot_l > 0.001) {
        shadow = sample_shadow_pcf(in.light_pos, n_dot_l);
    }
    let direct = scene.sun_color.rgb * (n_dot_l * shadow);

    // Gloss from the texture roughness: matte cloth/soil stay flat, metal and wet chitin glint.
    let gloss = (1.0 - ar.a) * (1.0 - ar.a);
    let spec_col = mix(vec3<f32>(mp.w * 6.0), base_color * 3.0 + vec3<f32>(0.10), mp.z);

    let ambient_strength = max(scene.sun_dir.w, 0.04);
    let ambient = mix(scene.ground_color.rgb, scene.sky_color.rgb, n.y * 0.5 + 0.5) * ambient_strength;
    let dyn_light = eval_tactical_lights(in.world_pos, n);

    let n_dot_v = max(dot(n, v), 0.0);
    let f2 = (1.0 - n_dot_v) * (1.0 - n_dot_v);
    let fres = f2 * f2;
    // Matte surfaces (most of the screen: soil, cloth, bark) skip highlights and reflections.
    var spec = 0.0;
    var sheen = vec3<f32>(0.0);
    if (gloss > 0.05) {
        let h = normalize(l + v);
        spec = pow(max(dot(n, h), 0.0), 8.0 + gloss * 110.0) * (0.15 + gloss * 2.2);
        sheen = sky_env(reflect(-v, n)) * (gloss * (0.25 + fres) * ambient_strength);
        let k = smoothstep(0.05, 0.16, gloss);
        spec = spec * k;
        sheen = sheen * k;
    }
    let rim = mix(scene.sky_color.rgb, scene.sun_color.rgb, 0.45) * (fres * (0.35 + 0.65 * n_dot_l) * 0.14);

    var lit = base_color * (ambient + direct + dyn_light)
        + spec_col * (direct + dyn_light * 0.5) * spec
        + sheen
        + rim * (0.25 + base_color);

    // Hit flash: warm on flesh, acid green on LV-426 creatures.
    let flash_col = select(vec3<f32>(1.0, 0.42, 0.28), vec3<f32>(0.22, 0.95, 0.18), in.mat_id == MAT_CHITIN);
    lit = lit + flash_col * (flash * (0.12 + 0.40 * fres));

    lit = mix(lit, scene.fog_color.rgb, fog_t);
    return vec4<f32>(tonemap_aces(lit), 1.0);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let mp = material_params(in.mat_id);
    let suv = surface_uv(in.uv_pos.xyz, in.uv_n, mp.x);

    let to_cam = scene.camera_pos.xyz - in.world_pos;
    let dist = length(to_cam);
    let fog_t = fog_factor(dist);

    // Emissive fast-path (tracers, muzzle flashes, sparks)
    if (in.inst_color.a > 1.0) {
        let emissive = in.vert_color * in.inst_color.rgb * in.inst_color.a;
        return vec4<f32>(tonemap_aces(mix(emissive, scene.fog_color.rgb, fog_t * 0.35)), 1.0);
    }

    let ar = textureSampleLevel(mat_albedo_rough, mat_sampler, suv.uv, i32(in.mat_id), round(suv.lod));
    return shade(in, ar, mp, to_cam, dist);
}
