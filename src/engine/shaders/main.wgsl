struct SceneUniform {
    view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    sun_dir: vec4<f32>,   // xyz = normalized direction TO sun, w = ambient strength
    sun_color: vec4<f32>, // rgb = sun color, w = fog start
    fog_color: vec4<f32>, // rgb = fog color, w = fog end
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

    var sum = 0.0;
    for (var y = -1; y <= 1; y = y + 1) {
        for (var x = -1; x <= 1; x = x + 1) {
            let offset = vec2<f32>(f32(x), f32(y)) * texel;
            sum = sum + textureSampleCompareLevel(
                shadow_map,
                shadow_sampler,
                clamp(uv + offset, vec2<f32>(0.0), vec2<f32>(1.0)),
                proj.z - bias,
            );
        }
    }
    return sum / 9.0;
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

    // Warm directional sun
    let direct = scene.sun_color.rgb * n_dot_l * shadow;

    // Subtle crisp specular glint on edges/metal/helmets
    let h = normalize(l + v);
    let spec = pow(max(dot(n, h), 0.0), 24.0) * 0.10 * n_dot_l * shadow;

    // Cool sky / warm mud hemisphere ambient
    let hemi_t = clamp(n.y * 0.5 + 0.5, 0.0, 1.0);
    let mud_ground = vec3<f32>(0.24, 0.19, 0.13);
    let cool_sky = vec3<f32>(0.48, 0.58, 0.72);
    let ambient_strength = max(scene.sun_dir.w, 0.05);
    let ambient = mix(mud_ground, cool_sky, hemi_t) * ambient_strength;

    // Subtle rim light for strong tactical figure-ground separation
    let n_dot_v = max(dot(n, v), 0.0);
    let rim = pow(1.0 - n_dot_v, 3.0) * (0.35 + 0.65 * n_dot_l);
    let rim_color = mix(cool_sky, scene.sun_color.rgb, 0.45);
    let rim_light = rim_color * rim * 0.22;

    var lit = base_color * (ambient + direct) + rim_light * (0.35 + base_color) + scene.sun_color.rgb * spec;

    // Atmospheric distance fog
    lit = mix(lit, scene.fog_color.rgb, fog_t);

    // Subtle filmic tone mapping
    return vec4<f32>(tonemap_aces(lit), alpha_out);
}
