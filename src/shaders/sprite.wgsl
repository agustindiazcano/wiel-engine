// Soft smoke, fire and spray: quads that face the camera, blended over the scene.

struct SpriteIn {
    @location(0) pos_size: vec4<f32>,  // center and radius
    @location(1) color: vec4<f32>,     // sRGB-like albedo, opacity
    @location(2) params: vec3<f32>,    // x = turn, y = heat (0 smoke, 1 white-hot, negative = plain glow of that strength), z = erosion (0 whole, 1 gone)
};

struct SpriteOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) params: vec4<f32>,    // xy = offset in the noise, z = heat, w = erosion
    @location(3) light: vec3<f32>,     // direction of the sun seen from the quad
    @location(4) dist: f32,
    @location(5) world: vec3<f32>,
};

fn lattice(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1130));
    let d = q + dot(q, q.yx + 33.33);
    return fract((d.x + d.y) * d.x * 7.13);
}

fn billow(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(lattice(i), lattice(i + vec2<f32>(1.0, 0.0)), u.x), mix(lattice(i + vec2<f32>(0.0, 1.0)), lattice(i + vec2<f32>(1.0, 1.0)), u.x), u.y);
}

@vertex
fn vs_sprite(@builtin(vertex_index) i: u32, s: SpriteIn) -> SpriteOut {
    let corner = vec2<f32>(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
    let m = scene.view_proj;
    let right = normalize(vec3<f32>(m[0].x, m[1].x, m[2].x));
    let up = normalize(vec3<f32>(m[0].y, m[1].y, m[2].y));
    let c = cos(s.params.x);
    let n = sin(s.params.x);
    let turned = vec2<f32>(corner.x * c - corner.y * n, corner.x * n + corner.y * c);
    let world = s.pos_size.xyz + (right * turned.x + up * turned.y) * s.pos_size.w;
    let back = cross(right, up);
    let sun = scene.sun_dir.xyz;
    let flat_sun = vec2<f32>(dot(sun, right), dot(sun, up));
    var out: SpriteOut;
    out.clip = m * vec4<f32>(world, 1.0);
    out.uv = corner;
    out.color = s.color;
    out.params = vec4<f32>(fract(s.params.x * 3.7), fract(s.params.x * 5.3), s.params.y, s.params.z);
    // Turned back into the axes of the quad
    out.light = vec3<f32>(flat_sun.x * c + flat_sun.y * n, flat_sun.y * c - flat_sun.x * n, dot(sun, back));
    out.dist = distance(world, scene.camera_pos.xyz);
    out.world = world;
    return out;
}

@fragment
fn fs_sprite(in: SpriteOut) -> @location(0) vec4<f32> {
    let r2 = dot(in.uv, in.uv);
    if (r2 >= 1.0) {
        discard;
    }
    // Fades where it goes into something, instead of ending in a line.
    var soft = 1.0;
    if (FX && scene.fx[5].z > 0.0) {
        let behind = textureLoad(screen_depth, vec2<i32>(in.clip.xy * 0.5), 0).r - 1.0 / in.clip.w;
        soft = smoothstep(0.0, 0.7, behind);
    }
    if (in.params.z < 0.0) {
        // Light in the air: only adds
        var glow = in.color.rgb * (-in.params.z) * (in.color.a * soft) * (1.0 - r2) * (1.0 - r2) * (1.0 - 0.7 * fog_factor(in.dist));
        if (is_toaster()) {
            glow = tonemap_aces(glow);
        }
        return vec4<f32>(view_filter(glow), 0.0);
    }
    let time = scene.camera_pos.w;
    let heat_k = clamp(in.params.z, 0.0, 1.0);
    // Thermal convection rises faster in active flames than in cooling smoke.
    let rise = time * (0.42 + 1.35 * heat_k);
    let q_base = in.uv * 1.9 + in.params.xy * 61.0 + vec2<f32>(0.0, -rise);
    // 1-step domain warping makes smoke curl and fire lick organically over time.
    let warp_a = billow(q_base * 1.15 + vec2<f32>(time * 0.35, -time * 0.65)) - 0.5;
    let warp_b = billow(q_base * 1.15 + vec2<f32>(-time * 0.28 + 7.3, -time * 0.52 + 3.1)) - 0.5;
    let q = q_base + vec2<f32>(warp_a, warp_b) * (0.28 + 0.36 * heat_k);
    let noise = billow(q) * 0.62 + billow(q * 2.7 + 11.0) * 0.38;
    // Billows eat the edge, and the whole puff as it fades
    let body = (1.0 - r2) * 1.15 - (1.0 - noise) * 1.05 + 0.10 - in.params.w * 0.85;
    let alpha = smoothstep(0.0, 0.55, body) * in.color.a * soft;
    if (alpha < 0.004) {
        discard;
    }
    let n = normalize(vec3<f32>(in.uv + (noise - 0.5) * 0.5, sqrt(max(1.0 - r2, 0.0)) + 0.25));
    var col: vec3<f32>;
    if (FX) {
        // 6-way procedural lightmap (+X, -X, +Y, -Y, +Z, -Z) + backlit multi-scattering + local point lights.
        let nx = billow(q + vec2<f32>(0.35, 0.0)) - billow(q - vec2<f32>(0.35, 0.0));
        let ny = billow(q + vec2<f32>(0.0, 0.35)) - billow(q - vec2<f32>(0.0, 0.35));
        let lm_pos = vec3<f32>(clamp(0.5 + 0.5 * in.uv.x - nx * 0.55, 0.0, 1.0), clamp(0.5 + 0.5 * in.uv.y - ny * 0.55, 0.0, 1.0), clamp(1.0 - r2 * 0.65, 0.0, 1.0));
        let lm_neg = vec3<f32>(clamp(0.5 - 0.5 * in.uv.x + nx * 0.55, 0.0, 1.0), clamp(0.5 - 0.5 * in.uv.y + ny * 0.55, 0.0, 1.0), clamp(0.35 + 0.65 * (1.0 - alpha), 0.0, 1.0));
        let lp = max(in.light, vec3<f32>(0.0));
        let ln = max(-in.light, vec3<f32>(0.0));
        let six_way = dot(lm_pos, lp) + dot(lm_neg, ln);
        // Backlit silver-lining multi-scattering around thin edges of smoke plumes.
        let backlit = pow(max(-in.light.z, 0.0), 2.0) * (1.0 - alpha * 0.65) * 0.55;
        let ambient = mix(scene.ground_color.rgb, scene.sky_color.rgb, clamp(0.5 + 0.45 * in.uv.y, 0.0, 1.0)) * scene.sun_dir.w * 1.65;
        let local_l = eval_point_lights(in.world, vec3<f32>(0.0, 1.0, 0.0)) * 2.2;
        col = in.color.rgb * (ambient + scene.sun_color.rgb * (six_way * 0.95 + backlit) + local_l) * (0.76 + 0.44 * noise);
    } else {
        let lit = 0.5 + 0.5 * dot(n, in.light);
        let ambient = mix(scene.ground_color.rgb, scene.sky_color.rgb, 0.7) * scene.sun_dir.w * 1.7;
        col = in.color.rgb * (ambient + scene.sun_color.rgb * lit * lit * 0.85) * (0.72 + 0.5 * noise);
    }
    let heat = in.params.z * smoothstep(0.05, 0.85, body + noise * 0.35);
    var fire = mix(vec3<f32>(1.5, 0.16, 0.015), vec3<f32>(3.2, 1.55, 0.42), clamp(heat * 1.15, 0.0, 1.0));
    if (FX) {
        // Physical blackbody radiation (1000 K soot -> crimson -> orange -> 6500 K HDR white-yellow core).
        let t = clamp(heat * 1.25, 0.0, 1.0);
        let t2 = t * t;
        let t4 = t2 * t2;
        fire = vec3<f32>(1.8 * t + 3.4 * t2, 0.12 * t + 2.2 * t2 * t + 1.6 * t4, 0.02 * t + 2.4 * t4 * t);
    }
    col = mix(col, fire, clamp(in.params.z * 1.6, 0.0, 1.0) * clamp(heat * 2.4, 0.0, 1.0));
    col = mix(col, scene.fog_color.rgb, fog_factor(in.dist));
    if (is_toaster()) {
        col = tonemap_aces(col);
    }
    return vec4<f32>(view_filter(col) * alpha, alpha);
}
