struct SceneUniform {
    view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,   // xyz = camera world pos, w = elapsed time
    sun_dir: vec4<f32>,      // xyz = normalized direction TO sun/moon, w = ambient strength
    sun_color: vec4<f32>,    // rgb = sun/moon color, w = fog start
    fog_color: vec4<f32>,    // rgb = fog color, w = fog end
    sky_color: vec4<f32>,    // rgb = sky hemisphere ambient, w = graphics_mode
    ground_color: vec4<f32>, // rgb = ground bounce ambient, w = time_of_day
    flash_pos: vec4<f32>,    // xyz = player flashlight / muzzle world pos, w = muzzle flash intensity
    flash_dir: vec4<f32>,    // xyz = player aim dir normalized, w = flashlight strength
};

@group(0) @binding(0)
var<uniform> scene: SceneUniform;
@group(0) @binding(1)
var shadow_map: texture_depth_2d;
@group(0) @binding(2)
var shadow_sampler: sampler_comparison;

struct VertexInput {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) color: vec4<f32>,
};

struct InstanceInput {
    @location(3) model_0: vec4<f32>,
    @location(4) model_1: vec4<f32>,
    @location(5) model_2: vec4<f32>,
    @location(6) model_3: vec4<f32>,
    @location(7) inst_color: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) vert_color: vec3<f32>,
    @location(3) inst_color: vec4<f32>,
    @location(4) light_pos: vec4<f32>,
};

fn normal_matrix_3x3(m: mat4x4<f32>) -> mat3x3<f32> {
    let c0 = m[0].xyz;
    let c1 = m[1].xyz;
    let c2 = m[2].xyz;
    let r0 = cross(c1, c2);
    let r1 = cross(c2, c0);
    let r2 = cross(c0, c1);
    let det = dot(c0, r0);
    if (abs(det) < 1e-6) {
        return mat3x3<f32>(c0, c1, c2);
    }
    let inv_det = 1.0 / det;
    return mat3x3<f32>(r0 * inv_det, r1 * inv_det, r2 * inv_det);
}

@vertex
fn vs_main(vert: VertexInput, inst: InstanceInput) -> VertexOutput {
    let model = mat4x4<f32>(
        inst.model_0,
        inst.model_1,
        inst.model_2,
        inst.model_3,
    );
    let world_pos4 = model * vec4<f32>(vert.pos, 1.0);
    let nmat = normal_matrix_3x3(model);

    var out: VertexOutput;
    out.clip_pos = scene.view_proj * world_pos4;
    out.world_pos = world_pos4.xyz;
    out.world_normal = normalize(nmat * vert.normal.xyz);
    out.vert_color = vert.color.rgb;
    out.inst_color = inst.inst_color;
    out.light_pos = scene.light_view_proj * world_pos4;
    return out;
}

fn sample_shadow_pcf(light_pos: vec4<f32>, n_dot_l: f32) -> f32 {
    let inv_w = 1.0 / max(light_pos.w, 1e-6);
    let proj = light_pos.xyz * inv_w;
    let uv = vec2<f32>(proj.x * 0.5 + 0.5, proj.y * -0.5 + 0.5);

    let in_bounds = uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0 && proj.z >= 0.0 && proj.z <= 1.0;
    if (!in_bounds) {
        return 1.0;
    }

    let bias = max(0.0028 * (1.0 - max(n_dot_l, 0.0)), 0.0008);
    let texel = 1.0 / vec2<f32>(textureDimensions(shadow_map));

    let depth_ref = proj.z - bias;
    // Early-out: the 4 corner taps first. If they agree (fully lit / fully shadowed, i.e. most
    // pixels) the 3x3 average equals them; only penumbra pixels pay for the remaining 5 taps.
    var corners = 0.0;
    for (var i = 0; i < 4; i = i + 1) {
        let o = vec2<f32>(f32((i & 1) * 2 - 1), f32((i >> 1u) * 2 - 1)) * texel;
        corners = corners + textureSampleCompareLevel(shadow_map, shadow_sampler, clamp(uv + o, vec2<f32>(0.0), vec2<f32>(1.0)), depth_ref);
    }
    if (corners <= 0.0 || corners >= 4.0) {
        return corners * 0.25;
    }
    var sum = corners;
    for (var y = -1; y <= 1; y = y + 1) {
        for (var x = -1; x <= 1; x = x + 1) {
            if (x != 0 && y != 0) {
                continue; // corners already sampled
            }
            let offset = vec2<f32>(f32(x), f32(y)) * texel;
            sum = sum + textureSampleCompareLevel(
                shadow_map,
                shadow_sampler,
                clamp(uv + offset, vec2<f32>(0.0), vec2<f32>(1.0)),
                depth_ref,
            );
        }
    }
    return sum / 9.0;
}

fn eval_tactical_lights(world_pos: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    var extra = vec3<f32>(0.0);

    // Lightweight tactical flashlight cone
    if (scene.flash_dir.w > 0.01) {
        let to_frag = world_pos - scene.flash_pos.xyz;
        let d = length(to_frag);
        let dir = to_frag / max(d, 1e-4);
        let cos_theta = dot(dir, normalize(scene.flash_dir.xyz));
        let cone = smoothstep(0.75, 0.94, cos_theta);
        let range_fade = clamp(1.0 - d / 28.0, 0.0, 1.0);
        let atten = (range_fade * range_fade) / (1.0 + 0.045 * d + 0.010 * d * d);
        let ndotl = clamp((dot(n, -dir) + 0.22) / 1.22, 0.0, 1.0);
        extra = extra + vec3<f32>(1.45, 1.36, 1.15) * (scene.flash_dir.w * cone * atten * ndotl);
    }

    // Warm muzzle flash point light
    if (scene.flash_pos.w > 0.01) {
        let to_frag = world_pos - scene.flash_pos.xyz;
        let d = length(to_frag);
        let dir = to_frag / max(d, 1e-4);
        let range_fade = clamp(1.0 - d / 14.0, 0.0, 1.0);
        let atten = (range_fade * range_fade) / (1.0 + 0.16 * d + 0.08 * d * d);
        let ndotl = clamp((dot(n, -dir) + 0.15) / 1.15, 0.0, 1.0);
        extra = extra + vec3<f32>(2.35, 1.42, 0.55) * (scene.flash_pos.w * atten * ndotl);
    }

    return extra;
}

fn tonemap_aces(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let dist = distance(in.world_pos, scene.camera_pos.xyz);
    let fog_start = scene.sun_color.w;
    let fog_end = max(scene.fog_color.w, fog_start + 0.001);
    let fog_linear = clamp((dist - fog_start) / (fog_end - fog_start), 0.0, 1.0);
    let fog_t = fog_linear * fog_linear * (3.0 - 2.0 * fog_linear);

    let alpha_out = clamp(in.inst_color.a, 0.0, 1.0);

    // Emissive fast-path (tracers, muzzle flashes, sparks)
    if (in.inst_color.a > 1.0) {
        let emissive = in.vert_color * in.inst_color.rgb * in.inst_color.a;
        let fogged = mix(emissive, scene.fog_color.rgb, fog_t * 0.35);
        return vec4<f32>(tonemap_aces(fogged), 1.0);
    }

    let n = normalize(in.world_normal);
    let l = normalize(scene.sun_dir.xyz);
    let v = normalize(scene.camera_pos.xyz - in.world_pos);
    let n_dot_l = max(dot(n, l), 0.0);

    var shadow = 0.0;
    if (n_dot_l > 0.001) {
        shadow = sample_shadow_pcf(in.light_pos, n_dot_l);
    }

    let base_color = in.vert_color * in.inst_color.rgb;

    // Directional sun / moon
    let direct = scene.sun_color.rgb * n_dot_l * shadow;

    // Subtle crisp specular glint on edges/metal/helmets
    let h = normalize(l + v);
    let spec = pow(max(dot(n, h), 0.0), 24.0) * 0.10 * n_dot_l * shadow;

    // Time-of-day sky / ground hemisphere ambient
    let hemi_t = clamp(n.y * 0.5 + 0.5, 0.0, 1.0);
    let ambient_strength = max(scene.sun_dir.w, 0.04);
    let ambient = mix(scene.ground_color.rgb, scene.sky_color.rgb, hemi_t) * ambient_strength;

    // Dynamic tactical flashlight & muzzle flash
    let dyn_light = eval_tactical_lights(in.world_pos, n);

    // Subtle rim light for strong tactical figure-ground separation
    let n_dot_v = max(dot(n, v), 0.0);
    let rim = pow(1.0 - n_dot_v, 3.0) * (0.35 + 0.65 * n_dot_l);
    let rim_color = mix(scene.sky_color.rgb, scene.sun_color.rgb, 0.45);
    let rim_light = rim_color * rim * 0.22;

    var lit = base_color * (ambient + direct + dyn_light)
        + rim_light * (0.35 + base_color)
        + scene.sun_color.rgb * spec;

    // Atmospheric distance fog
    lit = mix(lit, scene.fog_color.rgb, fog_t);

    // Subtle filmic tone mapping
    return vec4<f32>(tonemap_aces(lit), alpha_out);
}
