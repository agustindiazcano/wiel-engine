// Photoreal (HDR) pass for beast rigs. Prepended with scene.wgsl + beast_anim.wgsl.
// Bindings 3..5 (material textures) exist in the layout but are not sampled here.
@group(0) @binding(1)
var shadow_map: texture_depth_2d;
@group(0) @binding(2)
var shadow_sampler: sampler_comparison;

const PI: f32 = 3.14159265359;

var<private> POISSON_25: array<vec2<f32>, 25> = array<vec2<f32>, 25>(
    vec2<f32>(-0.9787, -0.0884),
    vec2<f32>(-0.8411,  0.5212),
    vec2<f32>(-0.7177, -0.5032),
    vec2<f32>(-0.7005,  0.1966),
    vec2<f32>(-0.5937, -0.7794),
    vec2<f32>(-0.4659,  0.8439),
    vec2<f32>(-0.3826, -0.2442),
    vec2<f32>(-0.3518,  0.4910),
    vec2<f32>(-0.2421, -0.6085),
    vec2<f32>(-0.1510,  0.1325),
    vec2<f32>(-0.0837, -0.9461),
    vec2<f32>(-0.0521,  0.7128),
    vec2<f32>( 0.0000,  0.0000),
    vec2<f32>( 0.0825, -0.3512),
    vec2<f32>( 0.1489,  0.3918),
    vec2<f32>( 0.2156,  0.9163),
    vec2<f32>( 0.2894, -0.7521),
    vec2<f32>( 0.3412, -0.0865),
    vec2<f32>( 0.4368,  0.6251),
    vec2<f32>( 0.5112, -0.4227),
    vec2<f32>( 0.6245,  0.1819),
    vec2<f32>( 0.6921, -0.6654),
    vec2<f32>( 0.7740,  0.4902),
    vec2<f32>( 0.8712, -0.1843),
    vec2<f32>( 0.9483,  0.1726),
);

// 8 outer taps of POISSON_25 (r ~0.94..0.99, spread over all directions), sampled first for early-out.
var<private> POISSON_OUTER: array<i32, 8> = array<i32, 8>(0, 1, 4, 5, 10, 15, 21, 24);

fn is_outer_tap(i: i32) -> bool {
    return i == 0 || i == 1 || i == 4 || i == 5 || i == 10 || i == 15 || i == 21 || i == 24;
}

fn interleaved_gradient_noise(p: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(p, vec2<f32>(0.06711056, 0.00583715))));
}

fn sample_shadow_poisson_pcf(light_pos: vec4<f32>, n_dot_l: f32, frag_xy: vec2<f32>) -> f32 {
    let inv_w = 1.0 / max(light_pos.w, 1e-6);
    let proj = light_pos.xyz * inv_w;
    let uv = vec2<f32>(proj.x * 0.5 + 0.5, proj.y * -0.5 + 0.5);

    let in_bounds = uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0 && proj.z >= 0.0 && proj.z <= 1.0;
    if (!in_bounds) {
        return 1.0;
    }

    let bias = max(0.0026 * (1.0 - max(n_dot_l, 0.0)), 0.0007);
    let texel = 1.0 / vec2<f32>(textureDimensions(shadow_map));
    let spread = texel * 2.4;

    let angle = interleaved_gradient_noise(frag_xy) * (2.0 * PI);
    let cs = cos(angle);
    let sn = sin(angle);
    let rot = mat2x2<f32>(cs, sn, -sn, cs);

    // Early-out: 8 outermost Poisson taps first (POISSON_OUTER). If all agree the pixel is
    // fully lit / fully shadowed and the 25-tap mean equals them; penumbra pixels take all 25.
    var outer = 0.0;
    for (var k = 0; k < 8; k = k + 1) {
        let off = (rot * POISSON_25[POISSON_OUTER[k]]) * spread;
        outer = outer + textureSampleCompareLevel(shadow_map, shadow_sampler, clamp(uv + off, vec2<f32>(0.0), vec2<f32>(1.0)), proj.z - bias);
    }
    if (outer <= 0.0 || outer >= 8.0) {
        return outer * 0.125;
    }
    var sum = outer;
    for (var i = 0; i < 25; i = i + 1) {
        if (is_outer_tap(i)) {
            continue;
        }
        let off = (rot * POISSON_25[i]) * spread;
        sum = sum + textureSampleCompareLevel(
            shadow_map,
            shadow_sampler,
            clamp(uv + off, vec2<f32>(0.0), vec2<f32>(1.0)),
            proj.z - bias,
        );
    }
    return sum * (1.0 / 25.0);
}

fn distribution_ggx(n_dot_h: f32, roughness: f32) -> f32 {
    let a = roughness * roughness;
    let a2 = a * a;
    let denom = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
    return a2 / max(PI * denom * denom, 1e-5);
}

fn geometry_schlick_ggx(n_dot_v: f32, roughness: f32) -> f32 {
    let r = roughness + 1.0;
    let k = (r * r) * 0.125;
    return n_dot_v / max(n_dot_v * (1.0 - k) + k, 1e-5);
}

fn geometry_smith(n_dot_v: f32, n_dot_l: f32, roughness: f32) -> f32 {
    return geometry_schlick_ggx(n_dot_v, roughness) * geometry_schlick_ggx(n_dot_l, roughness);
}

fn fresnel_schlick(cos_theta: f32, f0: vec3<f32>) -> vec3<f32> {
    let m = clamp(1.0 - cos_theta, 0.0, 1.0);
    let m2 = m * m;
    return f0 + (vec3<f32>(1.0) - f0) * (m2 * m2 * m);
}

fn eval_ggx_light(
    n: vec3<f32>,
    v: vec3<f32>,
    l: vec3<f32>,
    radiance: vec3<f32>,
    albedo: vec3<f32>,
    roughness: f32,
    f0: vec3<f32>,
    n_dot_v: f32,
) -> vec3<f32> {
    let n_dot_l = max(dot(n, l), 0.0);
    if (n_dot_l <= 0.0001) {
        return vec3<f32>(0.0);
    }
    let h = normalize(v + l);
    let n_dot_h = max(dot(n, h), 0.0);
    let h_dot_v = max(dot(h, v), 0.0);

    let ndf = distribution_ggx(n_dot_h, roughness);
    let geom = geometry_smith(n_dot_v, n_dot_l, roughness);
    let fres = fresnel_schlick(h_dot_v, f0);

    let spec = (ndf * geom * fres) / max(4.0 * n_dot_v * n_dot_l, 0.001);
    let kd = vec3<f32>(1.0) - fres;
    let diffuse = kd * albedo * (1.0 / PI);

    return (diffuse + spec) * radiance * n_dot_l;
}

struct VertexInput {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) color: vec4<f32>,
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

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let to_cam = scene.camera_pos.xyz - in.world_pos;
    let dist = length(to_cam);
    let v = to_cam / max(dist, 1e-4);
    let fog_start = scene.sun_color.w;
    let fog_end = max(scene.fog_color.w, fog_start + 0.001);
    let fog_linear = clamp((dist - fog_start) / (fog_end - fog_start), 0.0, 1.0);
    let fog_t = fog_linear * fog_linear * (3.0 - 2.0 * fog_linear);
    let l = normalize(scene.sun_dir.xyz);
    let fog_col = scene.fog_color.rgb + pow(max(dot(-v, l), 0.0), 8.0) * 0.32 * scene.sun_color.rgb;
    let hit_flash = clamp(in.inst_color.a, 0.0, 1.0);

    if ((in.flags & 1u) != 0u) {
        let glow = in.vert_color * (4.0 + 3.0 * hit_flash);
        return vec4<f32>(mix(glow, fog_col, fog_t * 0.3), 1.0);
    }

    let metal = (in.flags & 2u) != 0u;
    let n = normalize(in.world_normal);
    let n_dot_v = max(dot(n, v), 0.001);
    let n_dot_l = max(dot(n, l), 0.0);
    var shadow = 0.0;
    if (n_dot_l > 0.001) {
        shadow = sample_shadow_poisson_pcf(in.light_pos, n_dot_l, in.clip_pos.xy);
    }

    let flash_color = select(vec3<f32>(2.4, 0.4, 0.25), vec3<f32>(2.6, 2.0, 0.8), metal);
    let tint = in.vert_color * in.inst_color.rgb;
    // Metals: albedo becomes F0 (chrome / gunmetal), flesh: wet dielectric skin.
    let albedo = select(tint, tint * 0.08, metal);
    let f0 = select(vec3<f32>(0.035), clamp(tint * 1.1, vec3<f32>(0.04), vec3<f32>(0.95)), metal);
    let roughness = select(0.48, 0.26, metal);

    var color = eval_ggx_light(n, v, l, scene.sun_color.rgb * (2.8 * shadow), albedo, roughness, f0, n_dot_v);
    let hemi_t = clamp(n.y * 0.5 + 0.5, 0.0, 1.0);
    let ambient_strength = max(scene.sun_dir.w, 0.04);
    let irrad = mix(scene.ground_color.rgb, scene.sky_color.rgb, hemi_t) * ambient_strength;
    color = color + albedo * irrad;
    let r = reflect(-v, n);
    let env = mix(scene.ground_color.rgb * 0.6, scene.sky_color.rgb * 1.5, clamp(r.y * 0.5 + 0.5, 0.0, 1.0));
    color = color + env * fresnel_schlick(n_dot_v, f0) * (0.55 + ambient_strength * 0.6);
    let pl = eval_point_lights(in.world_pos, n) * 2.4;
    color = color + albedo * pl + f0 * pl * 0.5;

    if (scene.flash_dir.w > 0.01) {
        let to_frag = in.world_pos - scene.flash_pos.xyz;
        let d = length(to_frag);
        let dir = to_frag / max(d, 1e-4);
        let cone = smoothstep(0.75, 0.94, dot(dir, normalize(scene.flash_dir.xyz)));
        let range_fade = clamp(1.0 - d / 30.0, 0.0, 1.0);
        let atten = (range_fade * range_fade) / (1.0 + 0.040 * d + 0.009 * d * d);
        color = color + eval_ggx_light(n, v, -dir, vec3<f32>(4.2, 3.85, 3.25) * (scene.flash_dir.w * cone * atten), albedo, roughness, f0, n_dot_v);
    }
    if (scene.flash_pos.w > 0.01) {
        let to_frag = in.world_pos - scene.flash_pos.xyz;
        let d = length(to_frag);
        let dir = to_frag / max(d, 1e-4);
        let range_fade = clamp(1.0 - d / 16.0, 0.0, 1.0);
        let atten = (range_fade * range_fade) / (1.0 + 0.14 * d + 0.07 * d * d);
        color = color + eval_ggx_light(n, v, -dir, vec3<f32>(6.8, 3.8, 1.35) * (scene.flash_pos.w * atten), albedo, roughness, f0, n_dot_v);
    }
    let rim = pow(1.0 - n_dot_v, 2.8) * 0.16;
    color = color + mix(scene.sky_color.rgb, scene.sun_color.rgb, 0.4) * rim + flash_color * (hit_flash * 0.4);
    return vec4<f32>(mix(color, fog_col, fog_t), 1.0);
}
