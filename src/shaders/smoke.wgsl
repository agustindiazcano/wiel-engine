// Smoke sheets: a simulated explosion or fire on a quad that faces the camera. Only with FX.

// Rows of 8 frames in the sheet.
override SMOKE_ROWS: f32 = 8.0;

struct SmokeFrame {
    window: vec4<f32>,  // center and half size, in meters from the foot
    play: vec4<f32>,    // xy = meters of a full step of the motion, z = 1 if it was taken from above
};

@group(1) @binding(0) var<uniform> smoke_frames: array<SmokeFrame, 192>;
@group(1) @binding(1) var smoke_light: texture_2d<f32>;  // light from +X, -X and +Y, opacity
@group(1) @binding(2) var smoke_heat: texture_2d<f32>;   // light from -Y, the eye and behind, heat
@group(1) @binding(3) var smoke_motion: texture_2d<f32>;
@group(1) @binding(4) var smoke_sampler: sampler;

struct PlumeIn {
    @location(0) pos_scale: vec4<f32>,
    @location(1) color: vec4<f32>,
    @location(2) play: vec4<f32>,   // frame, next one, heat, erosion
};

struct PlumeOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) q: vec2<f32>,       // meters of the simulation
    @location(1) @interpolate(flat) color: vec4<f32>,
    @location(2) @interpolate(flat) play: vec4<f32>,
    @location(3) @interpolate(flat) light: vec3<f32>,
    @location(4) world: vec3<f32>,
    @location(5) @interpolate(flat) seed: vec3<f32>,  // xy = place in the noise, z = scale
};

@vertex
fn vs_smoke(@builtin(vertex_index) i: u32, p: PlumeIn) -> PlumeOut {
    let a = smoke_frames[u32(p.play.x)].window;
    let b = smoke_frames[u32(p.play.y)].window;
    let lo = min(a.xy - a.zw, b.xy - b.zw);
    let hi = max(a.xy + a.zw, b.xy + b.zw);
    let q = mix(lo, hi, vec2<f32>(f32(i & 1u), f32(i >> 1u)));
    let scale = abs(p.pos_scale.w);
    let side = sign(p.pos_scale.w);
    let m = scene.view_proj;
    let right = normalize(vec3<f32>(m[0].x, m[1].x, m[2].x));
    let view_up = normalize(vec3<f32>(m[0].y, m[1].y, m[2].y));
    // It stands upright, and leans back to the eye only when seen from above. A picture taken from above always faces it
    let above = smoke_frames[u32(p.play.x)].play.z;
    let up = normalize(mix(vec3<f32>(0.0, 1.0, 0.0), view_up, max(above, smoothstep(0.35, 0.9, 1.0 - view_up.y))));
    let toward = normalize(scene.camera_pos.xyz - p.pos_scale.xyz);
    // From above, what is on the near side of the foot must not sink into the ground
    let near = 0.6 + above * max(-lo.y, 0.0) * up.y / max(toward.y, 0.3);
    let world = p.pos_scale.xyz + (right * (q.x * side) + up * q.y + toward * near) * scale;
    let sun = scene.sun_dir.xyz;
    var out: PlumeOut;
    out.clip = m * vec4<f32>(world, 1.0);
    out.q = q;
    out.color = p.color;
    out.play = p.play;
    out.light = vec3<f32>(dot(sun, right) * side, dot(sun, up), dot(sun, cross(right, up)));
    out.world = world;
    out.seed = vec3<f32>(fract(p.pos_scale.xz * 0.137) * 40.0, scale);
    return out;
}

fn smoke_hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1130));
    let d = q + dot(q, q.yx + 33.33);
    return fract((d.x + d.y) * d.x * 7.13);
}

fn smoke_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(smoke_hash(i), smoke_hash(i + vec2<f32>(1.0, 0.0)), u.x), mix(smoke_hash(i + vec2<f32>(0.0, 1.0)), smoke_hash(i + vec2<f32>(1.0, 1.0)), u.x), u.y);
}

// Place of `q` in the cell of a frame, 0..1.
fn smoke_cell(q: vec2<f32>, w: vec4<f32>) -> vec2<f32> {
    return vec2<f32>((q.x - w.x) / w.z, (w.y - q.y) / w.w) * 0.5 + 0.5;
}

fn smoke_atlas(frame: u32, u: vec2<f32>) -> vec2<f32> {
    return (vec2<f32>(f32(frame & 7u), f32(frame >> 3u)) + clamp(u, vec2<f32>(0.012), vec2<f32>(0.988))) / vec2<f32>(8.0, SMOKE_ROWS);
}

fn smoke_step(frame: u32, q: vec2<f32>) -> vec2<f32> {
    let f = smoke_frames[frame];
    let v = textureSampleLevel(smoke_motion, smoke_sampler, smoke_atlas(frame, smoke_cell(q, f.window)), 0.0).xy;
    return (v * 255.0 - 128.0) / 127.0 * f.play.xy;
}

struct Seen { light: vec4<f32>, heat: vec4<f32> };

// Both pictures weighed by the opacity.
fn smoke_at(frame: u32, q: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>) -> Seen {
    let w = smoke_frames[frame].window;
    let u = smoke_cell(q, w);
    let e = min(u, 1.0 - u);
    let inside = smoothstep(0.0, 0.03, min(e.x, e.y));
    let k = 0.5 / (vec2<f32>(8.0, SMOKE_ROWS) * w.zw);
    let at = smoke_atlas(frame, u);
    let a = textureSampleGrad(smoke_light, smoke_sampler, at, gx * k, gy * k);
    let b = textureSampleGrad(smoke_heat, smoke_sampler, at, gx * k, gy * k);
    let o = a.a * inside;
    return Seen(vec4<f32>(a.rgb * o, o), b * o);
}

@fragment
fn fs_smoke(in: PlumeOut) -> @location(0) vec4<f32> {
    let gx = dpdx(in.q);
    let gy = dpdy(in.q);
    let k = fract(in.play.x);
    let fa = u32(in.play.x);
    let fb = u32(in.play.y);
    // Curls finer than the pictures, only where a pixel can show them
    let meters = max(length(gx), length(gy));
    let fine = clamp(1.5 - meters * 22.0, 0.0, 1.0);
    let n = in.q * 3.1 + in.seed.xy;
    let wide = smoke_noise(in.q * 0.55 + in.seed.yx);
    var q = in.q;
    if (fine > 0.0) {
        q += (vec2<f32>(smoke_noise(n) + 0.5 * smoke_noise(n * 2.3), smoke_noise(n + 17.0) + 0.5 * smoke_noise(n * 2.3 + 9.0)) - 0.75) * 0.20 * fine;
    }
    // Each frame is carried to the moment between both
    let a = smoke_at(fa, q - smoke_step(fa, q) * k, gx, gy);
    let b = smoke_at(fb, q + smoke_step(fa, q) * (1.0 - k), gx, gy);
    let light = mix(a.light, b.light, k);
    let dark = mix(a.heat, b.heat, k);
    if (light.a < 0.004) {
        discard;
    }
    let side = light.rgb / light.a;
    let deep = dark / light.a;
    // The wind opens holes in old smoke
    let holes = smoothstep(in.play.w * 1.3 - 0.5, in.play.w * 1.3, wide * 0.65 + light.a * 0.35);
    var alpha = light.a * in.color.a * holes;
    // It thins out where it touches the ground, which is never as flat as the cut. From above there is no cut
    alpha *= max(smoke_frames[fa].play.z, smoothstep(-0.25, 0.9, in.q.y + (wide - 0.5) * 0.8));
    let dist = distance(in.world, scene.camera_pos.xyz);
    if (scene.fx[5].z > 0.0) {
        let behind = textureLoad(screen_depth, vec2<i32>(in.clip.xy * 0.5), 0).r - 1.0 / in.clip.w;
        alpha *= smoothstep(-0.05, 0.9 * in.seed.z, behind);
    }
    // Who walks into it is not hit by a wall
    alpha *= smoothstep(0.6, 3.0, dist);
    if (alpha < 0.004) {
        discard;
    }
    let lp = max(in.light, vec3<f32>(0.0));
    let ln = max(-in.light, vec3<f32>(0.0));
    let direct = side.x * lp.x + side.y * ln.x + side.z * lp.y + deep.x * ln.y + deep.y * lp.z + deep.z * ln.z;
    let around = (side.x + side.y + deep.y) / 3.0;
    let sky = (scene.sky_color.rgb * (side.z * 0.65 + around * 0.35) + scene.ground_color.rgb * deep.x * 0.35) * scene.sun_dir.w * 0.95;
    let near = eval_point_lights(in.world, vec3<f32>(0.0, 1.0, 0.0)) * around * 1.4;
    var col = in.color.rgb * (sky + scene.sun_color.rgb * direct * 0.9 + near);
    // Hot soot, from a dull red to white
    let t = clamp((deep.a * in.play.z - 0.13) * 1.15, 0.0, 1.0);
    let t2 = t * t;
    col += vec3<f32>(0.25 * t + 8.5 * t2, 0.02 * t + 5.0 * t2 * t, 2.8 * t2 * t2 * t);
    col = mix(col, scene.fog_color.rgb, fog_factor(dist));
    return vec4<f32>(view_filter(col) * alpha, alpha);
}
