// Toaster forward pass for beast rigs. Prepended with scene.wgsl + beast_anim.wgsl.
@group(0) @binding(1)
var shadow_map: texture_depth_2d;
@group(0) @binding(2)
var shadow_sampler: sampler_comparison;

struct VertexInput {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec4<f32>, // xyz = normal, w = part_id / 127
    @location(2) color: vec4<f32>,  // rgb = albedo, a = material id / 255
};

struct VertexOutput {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) vert_color: vec3<f32>,
    @location(3) inst_color: vec4<f32>,
    @location(4) light_pos: vec4<f32>,
    @location(5) @interpolate(flat) flags: u32, // bit0 = glow, bit1 = metal
};

@vertex
fn vs_main(vert: VertexInput, inst: BeastInstanceInput, @location(5) inst_color: vec4<f32>) -> VertexOutput {
    let part = i32(round(vert.normal.w * 127.0));
    let posed = beast_world(animate_beast(part, vert.pos, vert.normal.xyz, inst.anim_params, scene.camera_pos.w), inst);
    let wp = vec4<f32>(posed.p, 1.0);
    var out: VertexOutput;
    out.clip_pos = scene.view_proj * wp;
    out.world_pos = posed.p;
    out.world_normal = posed.n;
    out.vert_color = vert.color.rgb;
    out.inst_color = inst_color;
    out.light_pos = scene.light_view_proj * wp;
    let glow = u32(round(vert.color.a * 255.0)) == MAT_GLOW_ID;
    out.flags = select(0u, 1u, glow) | select(0u, 2u, part >= 32);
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
    let hit_flash = clamp(in.inst_color.a, 0.0, 1.0);

    // Eyes, sensors and bioluminescence: untinted, brighten on hit.
    if ((in.flags & 1u) != 0u) {
        let glow = in.vert_color * (1.9 + hit_flash);
        return vec4<f32>(tonemap_aces(mix(glow, scene.fog_color.rgb, fog_t * 0.4)), 1.0);
    }

    let metal = (in.flags & 2u) != 0u;
    let n = normalize(in.world_normal);
    let l = normalize(scene.sun_dir.xyz);
    let v = normalize(scene.camera_pos.xyz - in.world_pos);
    let n_dot_l = max(dot(n, l), 0.0);
    var shadow = 0.0;
    if (n_dot_l > 0.001) {
        shadow = sample_shadow_pcf(in.light_pos, n_dot_l);
    }

    let flash_color = select(vec3<f32>(1.6, 0.35, 0.2), vec3<f32>(1.8, 1.4, 0.6), metal);
    let base = mix(in.vert_color * in.inst_color.rgb, flash_color, hit_flash * 0.6);
    let hemi_t = clamp(n.y * 0.5 + 0.5, 0.0, 1.0);
    let ambient = mix(scene.ground_color.rgb, scene.sky_color.rgb, hemi_t) * max(scene.sun_dir.w, 0.04);
    let direct = scene.sun_color.rgb * n_dot_l * shadow;
    let dyn = eval_tactical_lights(in.world_pos, n) + eval_point_lights(in.world_pos, n);
    let h = normalize(l + v);
    let spec_pow = select(18.0, 56.0, metal);
    let spec_k = select(0.12, 0.65, metal);
    let spec = pow(max(dot(n, h), 0.0), spec_pow) * spec_k * n_dot_l * shadow;
    // Machines reflect the sky; flesh gets a soft rim.
    let r = reflect(-v, n);
    let env = mix(scene.ground_color.rgb, scene.sky_color.rgb, clamp(r.y * 0.5 + 0.5, 0.0, 1.0));
    let n_dot_v = max(dot(n, v), 0.0);
    let rim = pow(1.0 - n_dot_v, 3.0) * 0.25;
    var lit = base * (ambient + direct + dyn)
        + scene.sun_color.rgb * spec
        + select(vec3<f32>(0.0), env * base * 0.35, metal)
        + mix(scene.sky_color.rgb, scene.sun_color.rgb, 0.4) * rim
        + flash_color * hit_flash * 0.35;
    lit = mix(lit, scene.fog_color.rgb, fog_t);
    return vec4<f32>(tonemap_aces(lit), 1.0);
}
