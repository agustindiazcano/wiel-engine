// Generic PBR UV-textured, skinned, and Fresnel-transmissive glass shader.
// Concatenated after `common.wgsl` so it shares `SceneUniform` (@group(0)).

struct PbrMatUniform {
    base_color: vec4<f32>,
    emissive_metallic: vec4<f32>,   // xyz = emissive, w = metallic
    rough_trans_ior_flags: vec4<f32>, // x = roughness, y = transmission, z = ior, w = bitflags
};

struct PbrDrawUniform {
    model: mat4x4<f32>,
    tint: vec4<f32>,
    joints: array<mat4x4<f32>, 64>,
};

@group(1) @binding(0) var pbr_base_tex: texture_2d<f32>;
@group(1) @binding(1) var pbr_normal_tex: texture_2d<f32>;
@group(1) @binding(2) var pbr_orm_tex: texture_2d<f32>;
@group(1) @binding(3) var pbr_sampler: sampler;
@group(1) @binding(4) var<uniform> pbr_mat: PbrMatUniform;

@group(2) @binding(0) var<uniform> pbr_draw: PbrDrawUniform;

struct PbrVsIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) joints: vec4<u32>,
    @location(5) weights: vec4<f32>,
};

struct PbrVsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) shadow_pos: vec4<f32>,
};

@vertex
fn vs_pbr(in: PbrVsIn) -> PbrVsOut {
    let wsum = in.weights.x + in.weights.y + in.weights.z + in.weights.w;
    var skin: mat4x4<f32>;
    if wsum > 0.001 {
        let inv = 1.0 / wsum;
        let w = in.weights * inv;
        skin = pbr_draw.joints[min(in.joints.x, 63u)] * w.x
             + pbr_draw.joints[min(in.joints.y, 63u)] * w.y
             + pbr_draw.joints[min(in.joints.z, 63u)] * w.z
             + pbr_draw.joints[min(in.joints.w, 63u)] * w.w;
    } else {
        skin = mat4x4<f32>(
            vec4<f32>(1.0, 0.0, 0.0, 0.0),
            vec4<f32>(0.0, 1.0, 0.0, 0.0),
            vec4<f32>(0.0, 0.0, 1.0, 0.0),
            vec4<f32>(0.0, 0.0, 0.0, 1.0),
        );
    }

    let world_m = pbr_draw.model * skin;
    let wp = (world_m * vec4<f32>(in.pos, 1.0)).xyz;
    let wn = normalize((world_m * vec4<f32>(in.normal, 0.0)).xyz + vec3<f32>(0.0, 1e-6, 0.0));

    var out: PbrVsOut;
    out.clip_pos = scene.view_proj * vec4<f32>(wp, 1.0);
    out.world_pos = wp;
    out.world_normal = wn;
    out.uv = in.uv;
    out.color = in.color;
    out.shadow_pos = scene.light_view_proj * vec4<f32>(wp + wn * 0.03, 1.0);
    return out;
}

fn pbr_ggx_dist(ndoth: f32, rough: f32) -> f32 {
    let a = rough * rough;
    let a2 = a * a;
    let d = ndoth * ndoth * (a2 - 1.0) + 1.0;
    return a2 / max(PI * d * d, 1e-5);
}

fn pbr_geom_smith(ndotv: f32, ndotl: f32, rough: f32) -> f32 {
    let r = rough + 1.0;
    let k = (r * r) * 0.125;
    let gv = ndotv / max(ndotv * (1.0 - k) + k, 1e-5);
    let gl = ndotl / max(ndotl * (1.0 - k) + k, 1e-5);
    return gv * gl;
}

fn pbr_fresnel(cos_t: f32, f0: vec3<f32>) -> vec3<f32> {
    return f0 + (vec3<f32>(1.0) - f0) * pow(clamp(1.0 - cos_t, 0.0, 1.0), 5.0);
}

struct PbrTbn {
    t: vec3<f32>,
    b: vec3<f32>,
    n: vec3<f32>,
};

fn pbr_cotangent_frame(world_pos: vec3<f32>, n: vec3<f32>, uv: vec2<f32>) -> PbrTbn {
    let dp1 = dpdx(world_pos);
    let dp2 = dpdy(world_pos);
    let duv1 = dpdx(uv);
    let duv2 = dpdy(uv);
    let dp2perp = cross(dp2, n);
    let dp1perp = cross(n, dp1);
    let t = dp2perp * duv1.x + dp1perp * duv2.x;
    let b = dp2perp * duv1.y + dp1perp * duv2.y;
    let invmax = inverseSqrt(max(dot(t, t), dot(b, b)) + 1e-8);
    return PbrTbn(t * invmax, b * invmax, n);
}

// Steep Parallax Occlusion Mapping (POM) with adaptive layer count and secant refinement.
// Returns vec3(displaced_uv.x, displaced_uv.y, surface_height).
fn pbr_parallax_pom(
    uv: vec2<f32>,
    ddx: vec2<f32>,
    ddy: vec2<f32>,
    v_ts: vec3<f32>,
    height_scale: f32,
) -> vec3<f32> {
    let ndotv = clamp(abs(v_ts.z), 0.12, 1.0);
    let layers = mix(32.0, 12.0, ndotv);
    let layer_step = 1.0 / layers;
    // Limit extreme grazing stretch so silhouettes never swim
    let p_dir = (v_ts.xy / max(ndotv, 0.30)) * height_scale;
    let duv = p_dir * layer_step;

    var cur_uv = uv;
    var cur_depth = 0.0;
    var cur_h = textureSampleGrad(pbr_normal_tex, pbr_sampler, cur_uv, ddx, ddy).a;
    var prev_uv = cur_uv;
    var prev_h = cur_h;
    var prev_depth = 0.0;

    let max_steps = u32(layers);
    for (var i = 0u; i < 32u; i = i + 1u) {
        if i >= max_steps || cur_depth >= (1.0 - cur_h) {
            break;
        }
        prev_uv = cur_uv;
        prev_h = cur_h;
        prev_depth = cur_depth;
        cur_uv -= duv;
        cur_depth += layer_step;
        cur_h = textureSampleGrad(pbr_normal_tex, pbr_sampler, cur_uv, ddx, ddy).a;
    }

    // Secant root interpolation between previous and current raymarch layers
    let after_d = (1.0 - cur_h) - cur_depth;
    let before_d = (1.0 - prev_h) - prev_depth;
    let weight = clamp(after_d / min(after_d - before_d, -1e-5), 0.0, 1.0);
    let final_uv = mix(cur_uv, prev_uv, weight);
    let final_h = mix(cur_h, prev_h, weight);
    return vec3<f32>(final_uv, final_h);
}

// Soft POM self-shadowing: marches from the displaced surface point toward the light in tangent space.
fn pbr_pom_self_shadow(
    uv: vec2<f32>,
    start_h: f32,
    ddx: vec2<f32>,
    ddy: vec2<f32>,
    l_ts: vec3<f32>,
    height_scale: f32,
) -> f32 {
    if l_ts.z <= 0.04 {
        return 0.0;
    }
    let steps = 10u;
    let step_h = (1.0 - start_h) / f32(steps);
    if step_h <= 1e-4 {
        return 1.0;
    }
    let l_dir = (l_ts.xy / max(l_ts.z, 0.25)) * height_scale;
    let duv = l_dir / f32(steps);

    var cur_uv = uv + duv;
    var ray_h = start_h + step_h;
    var occ = 0.0;
    for (var i = 1u; i <= steps; i = i + 1u) {
        let sample_h = textureSampleGrad(pbr_normal_tex, pbr_sampler, cur_uv, ddx, ddy).a;
        let diff = sample_h - ray_h;
        if diff > 0.0 {
            let weight = 1.0 - f32(i - 1u) / f32(steps);
            occ = max(occ, diff * weight * 5.2);
        }
        cur_uv += duv;
        ray_h += step_h;
    }
    return clamp(1.0 - occ, 0.06, 1.0);
}

fn pbr_eval_light(
    n: vec3<f32>,
    v: vec3<f32>,
    l: vec3<f32>,
    radiance: vec3<f32>,
    albedo: vec3<f32>,
    metallic: f32,
    roughness: f32,
    f0: vec3<f32>,
) -> vec3<f32> {
    let ndotl = max(dot(n, l), 0.0);
    if ndotl <= 0.0 {
        return vec3<f32>(0.0);
    }
    let h = normalize(v + l);
    let ndotv = max(dot(n, v), 0.001);
    let ndoth = max(dot(n, h), 0.0);
    let hdotv = max(dot(h, v), 0.0);

    let d = pbr_ggx_dist(ndoth, roughness);
    let g = pbr_geom_smith(ndotv, ndotl, roughness);
    let f = pbr_fresnel(hdotv, f0);

    let spec = (d * g * f) / max(4.0 * ndotv * ndotl, 0.001);
    let kd = (vec3<f32>(1.0) - f) * (1.0 - metallic);
    return (kd * albedo / PI + spec) * radiance * ndotl;
}

fn pbr_shadow_factor(shadow_pos: vec4<f32>) -> f32 {
    let proj = shadow_pos.xyz / max(shadow_pos.w, 1e-5);
    let uv = vec2<f32>(proj.x * 0.5 + 0.5, 0.5 - proj.y * 0.5);
    let in_bounds = uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0 && proj.z >= 0.0 && proj.z <= 1.0;
    let s = textureSampleCompare(shadow_map, shadow_sampler, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)), proj.z - 0.0015);
    return select(1.0, s, in_bounds);
}

@fragment
fn fs_pbr_opaque(in: PbrVsOut) -> @location(0) vec4<f32> {
    let flags = u32(pbr_mat.rough_trans_ior_flags.w + 0.5);
    let ddx_uv = dpdx(in.uv);
    let ddy_uv = dpdy(in.uv);
    let geom_n = normalize(in.world_normal);
    let to_cam = scene.camera_pos.xyz - in.world_pos;
    let dist_cam = length(to_cam);
    let v = to_cam / max(dist_cam, 1e-5);
    let tbn = pbr_cotangent_frame(in.world_pos, geom_n, in.uv);

    var sample_uv = in.uv;
    var pom_h = 1.0;
    let has_pom = (flags & 16u) != 0u;
    let pom_fade = smoothstep(42.0, 7.0, dist_cam);
    let pom_scale = 0.105 * pom_fade;
    if has_pom && pom_scale > 0.001 {
        let v_ts = vec3<f32>(dot(v, tbn.t), dot(v, tbn.b), dot(v, tbn.n));
        let pom = pbr_parallax_pom(in.uv, ddx_uv, ddy_uv, v_ts, pom_scale);
        sample_uv = pom.xy;
        pom_h = pom.z;
    }

    let tex_col = textureSampleGrad(pbr_base_tex, pbr_sampler, sample_uv, ddx_uv, ddy_uv);
    let orm = textureSampleGrad(pbr_orm_tex, pbr_sampler, sample_uv, ddx_uv, ddy_uv);
    let nrm_sample = textureSampleGrad(pbr_normal_tex, pbr_sampler, sample_uv, ddx_uv, ddy_uv);
    let map_n = nrm_sample.xyz * 2.0 - vec3<f32>(1.0);

    let albedo = tex_col.rgb * pbr_mat.base_color.rgb * in.color.rgb * pbr_draw.tint.rgb;
    let ao_raw = select(1.0, orm.r, (flags & 4u) != 0u);
    let ao = select(ao_raw, pow(ao_raw, 1.75) * mix(0.42, 1.08, pom_h), has_pom);
    let roughness = clamp(pbr_mat.rough_trans_ior_flags.x * select(1.0, orm.g, (flags & 4u) != 0u), 0.04, 1.0);
    let metallic = clamp(pbr_mat.emissive_metallic.w * select(1.0, orm.b, (flags & 4u) != 0u), 0.0, 1.0);

    var n = geom_n;
    if (flags & 2u) != 0u {
        n = normalize(tbn.t * map_n.x + tbn.b * map_n.y + tbn.n * map_n.z);
    }

    let f0 = mix(vec3<f32>(0.04), albedo, metallic);

    let sun_l = normalize(scene.sun_dir.xyz);
    var shadow = pbr_shadow_factor(in.shadow_pos);
    if has_pom && pom_scale > 0.001 {
        let l_ts = vec3<f32>(dot(sun_l, tbn.t), dot(sun_l, tbn.b), dot(sun_l, tbn.n));
        let pom_sh = pbr_pom_self_shadow(sample_uv, pom_h, ddx_uv, ddy_uv, l_ts, pom_scale);
        shadow *= pom_sh;
    }
    var lit = pbr_eval_light(n, v, sun_l, scene.sun_color.rgb * 2.35 * shadow, albedo, metallic, roughness, f0);
    // Wet resin / sculpted ridge clearcoat sheen on raised POM crests (matches MAT_RESIN pop)
    if has_pom {
        let crest = smoothstep(0.35, 0.88, pom_h) * (1.0 - roughness * 0.65);
        let h_sun = normalize(v + sun_l);
        let coat_d = pbr_ggx_dist(max(dot(n, h_sun), 0.0), 0.16);
        let coat_f = pbr_fresnel(max(dot(h_sun, v), 0.0), vec3<f32>(0.06));
        lit += coat_d * coat_f * 0.18 * crest * max(dot(n, sun_l), 0.0) * scene.sun_color.rgb * shadow;
    }

    // Dynamic point lights (studio 3-point rig, sirens, lamps)
    let pl_count = min(u32(scene.light_count.x + 0.5), MAX_POINT_LIGHTS);
    for (var i = 0u; i < pl_count; i = i + 1u) {
        let pos_rad = scene.point_lights[i * 2u];
        let col_int = scene.point_lights[i * 2u + 1u];
        let to_l = pos_rad.xyz - in.world_pos;
        let dist = length(to_l);
        if dist < pos_rad.w && dist > 1e-4 {
            let att = pow(clamp(1.0 - dist / pos_rad.w, 0.0, 1.0), 2.0) * col_int.w;
            lit += pbr_eval_light(n, v, to_l / dist, col_int.rgb * att * 2.4, albedo, metallic, roughness, f0);
        }
    }

    // Hemisphere sky/ground ambient + metallic reflection approximation
    let hemi = mix(scene.ground_color.rgb, scene.sky_color.rgb, n.y * 0.5 + 0.5);
    let amb_diff = hemi * albedo * (1.0 - metallic) * (0.45 + 0.55 * scene.sun_dir.w);
    let r_dir = reflect(-v, n);
    let env_spec = mix(scene.ground_color.rgb, scene.sky_color.rgb, clamp(r_dir.y * 0.5 + 0.5, 0.0, 1.0));
    let fres = pbr_fresnel(max(dot(n, v), 0.0), f0);
    let amb_spec = env_spec * fres * (1.0 - roughness * 0.72) * 0.85;

    var color = (lit + (amb_diff + amb_spec) * ao) + pbr_mat.emissive_metallic.rgb;

    if (local_water_at(in.world_pos) > 0u || scene.water_sss.w > 0.5) {
        color = submerge(color, in.world_pos, shadow);
    }

    // Distance fog
    let fog_t = clamp((dist_cam - scene.sun_color.w) / max(scene.fog_color.w - scene.sun_color.w, 1.0), 0.0, 1.0);
    color = mix(color, scene.fog_color.rgb, fog_t);

    // Toaster writes directly to swapchain (non-HDR), Photoreal/Advanced writes HDR
    if scene.sky_color.w < 0.5 {
        color = color / (color + vec3<f32>(1.0));
    }
    return vec4<f32>(color, 1.0);
}

@fragment
fn fs_pbr_glass(in: PbrVsOut, @builtin(front_facing) front_facing: bool) -> @location(0) vec4<f32> {
    let tex_col = textureSample(pbr_base_tex, pbr_sampler, in.uv);
    let tint = tex_col.rgb * pbr_mat.base_color.rgb * in.color.rgb * pbr_draw.tint.rgb;
    let roughness = clamp(pbr_mat.rough_trans_ior_flags.x, 0.02, 0.35);
    let transmission = clamp(pbr_mat.rough_trans_ior_flags.y, 0.15, 0.98);
    let ior = clamp(pbr_mat.rough_trans_ior_flags.z, 1.05, 2.4);

    var n = normalize(in.world_normal);
    if !front_facing {
        n = -n;
    }
    let v = normalize(scene.camera_pos.xyz - in.world_pos);
    let ndotv = max(dot(n, v), 0.0);

    // Physical Schlick Fresnel from IOR
    let f0_scalar = pow((ior - 1.0) / (ior + 1.0), 2.0);
    let fresnel = f0_scalar + (1.0 - f0_scalar) * pow(1.0 - ndotv, 5.0);

    let r_dir = reflect(-v, n);
    let env_refl = mix(scene.ground_color.rgb * 0.7, scene.sky_color.rgb * 1.45, clamp(r_dir.y * 0.5 + 0.5, 0.0, 1.0));

    // Sharp sun & point-light specular highlights on glass
    let sun_l = normalize(scene.sun_dir.xyz);
    let h_sun = normalize(v + sun_l);
    let spec_pow = mix(180.0, 24.0, roughness);
    var spec = scene.sun_color.rgb * pow(max(dot(n, h_sun), 0.0), spec_pow) * 1.8;

    let pl_count = min(u32(scene.light_count.x + 0.5), MAX_POINT_LIGHTS);
    for (var i = 0u; i < pl_count; i = i + 1u) {
        let pos_rad = scene.point_lights[i * 2u];
        let col_int = scene.point_lights[i * 2u + 1u];
        let to_l = pos_rad.xyz - in.world_pos;
        let dist = length(to_l);
        if dist < pos_rad.w && dist > 1e-4 {
            let l = to_l / dist;
            let att = pow(clamp(1.0 - dist / pos_rad.w, 0.0, 1.0), 2.0) * col_int.w;
            let h = normalize(v + l);
            spec += col_int.rgb * pow(max(dot(n, h), 0.0), spec_pow * 0.7) * att * 1.6;
        }
    }

    var color = mix(tint * 0.55, env_refl, clamp(fresnel * 1.35 + 0.12, 0.0, 1.0)) + spec + pbr_mat.emissive_metallic.rgb;
    let alpha = clamp(mix(1.0 - transmission * 0.80, 0.92, fresnel) + length(spec) * 0.25, 0.14, 0.96);

    if scene.sky_color.w < 0.5 {
        color = color / (color + vec3<f32>(1.0));
    }
    return vec4<f32>(color, alpha);
}
