// Full-screen passes of the advanced renderer: depth at half size, occlusion and contact shadows,
// light shafts, the image that joins several frames, bloom and the final grading.

struct Post {
    view_proj: mat4x4<f32>,
    prev_view_proj: mat4x4<f32>, // Neither of these two has jitter
    light_view_proj: mat4x4<f32>,
    far_light_view_proj: mat4x4<f32>,
    eye: vec4<f32>,      // w = time
    sun: vec4<f32>,      // w = radius of the occlusion in meters
    sun_color: vec4<f32>, // w = 1 when per-object velocity buffer is active
    ray: vec4<f32>,      // From the eye to the top left corner, one meter along the view; w = 1 when far_shadow_map is active
    ray_x: vec4<f32>,
    ray_y: vec4<f32>,
    size: vec4<f32>,     // Pixels drawn, pixels of the screen
    texel: vec4<f32>,    // xy = 1 / size of the drawn images, zw = part of `tex_a` in use (resolved or not)
    depth: vec4<f32>,    // xy = depth buffer to meters, z = half-size pixels per meter at one meter, w = frame
    jitter: vec4<f32>,   // xy = pixels, z = 1 with a last frame, w = meters that move with the camera
    q0: vec4<f32>,       // taps of the occlusion, contact shadows, steps of the shafts, motion blur
    q1: vec4<f32>,       // sharpen, bloom, vignette, grain
    q2: vec4<f32>,       // curve, exposure, contrast, saturation
    q3: vec4<f32>,       // join frames, shafts, sharp history, supersampling
    q4: vec4<f32>,       // fxaa, halation, color_grade, auto_exposure
    q5: vec4<f32>,       // gi_mode (0..3), skylighting, heat_haze, spotlights_vol
    flash_pos: vec4<f32>,
    flash_dir: vec4<f32>,
    heat: array<vec4<f32>, 4>, // [uv.x, uv.y, radius, strength]
};

@group(0) @binding(0) var<uniform> post: Post;
@group(0) @binding(1) var tex_a: texture_2d<f32>;
@group(0) @binding(2) var tex_b: texture_2d<f32>;
@group(0) @binding(3) var tex_raw: texture_2d<f32>;
@group(0) @binding(4) var smp: sampler;
@group(0) @binding(5) var shadow_map: texture_depth_2d;
@group(0) @binding(6) var shadow_sampler: sampler_comparison;
@group(0) @binding(7) var tex_c: texture_2d<f32>;
@group(0) @binding(8) var tex_vel: texture_2d<f32>;
@group(0) @binding(9) var far_shadow_map: texture_depth_2d;

const PI: f32 = 3.14159265359;

struct FsIn {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_full(@builtin(vertex_index) i: u32) -> FsIn {
    let p = vec2<f32>(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0);
    var out: FsIn;
    out.pos = vec4<f32>(p, 0.0, 1.0);
    out.uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return out;
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// Spatiotemporal blue-noise approximation (R2 golden-ratio shift over IGN).
fn noise(pixel: vec2<f32>, frame: f32) -> f32 {
    let f = frame % 64.0;
    let p = pixel + vec2<f32>(0.754877666 * f * 37.0, 0.569840291 * f * 37.0);
    return fract(52.9829189 * fract(dot(p, vec2<f32>(0.06711056, 0.00583715))));
}

fn meters(d: f32) -> f32 {
    return post.depth.y / (d - post.depth.x);
}

fn ray_at(uv: vec2<f32>) -> vec3<f32> {
    return post.ray.xyz + post.ray_x.xyz * uv.x + post.ray_y.xyz * uv.y;
}

// ---------------------------------------------------------------- depth at half size
@fragment
fn fs_half_depth(in: FsIn) -> @location(0) vec4<f32> {
    // The nearest and the farthest of the four take turns, so thin things survive.
    let p = vec2<i32>(in.pos.xy) * 2;
    let most = vec2<i32>(post.size.xy) - 1;
    let a = textureLoad(tex_raw, min(p, most), 0).r;
    let b = textureLoad(tex_raw, min(p + vec2<i32>(1, 0), most), 0).r;
    let c = textureLoad(tex_raw, min(p + vec2<i32>(0, 1), most), 0).r;
    let d = textureLoad(tex_raw, min(p + vec2<i32>(1, 1), most), 0).r;
    let odd = ((i32(in.pos.x) + i32(in.pos.y)) & 1) == 1;
    return vec4<f32>(meters(select(min(min(a, b), min(c, d)), max(max(a, b), max(c, d)), odd)), 0.0, 0.0, 1.0);
}

fn half_meters(p: vec2<i32>) -> f32 {
    return textureLoad(tex_raw, clamp(p, vec2<i32>(0), vec2<i32>(post.size.xy * 0.5) - 1), 0).r;
}

fn half_offset(p: vec2<i32>) -> vec3<f32> {
    let q = clamp(p, vec2<i32>(0), vec2<i32>(post.size.xy * 0.5) - 1);
    return ray_at((vec2<f32>(q) + 0.5) / (post.size.xy * 0.5)) * textureLoad(tex_raw, q, 0).r;
}

// ---------------------------------------------------------------- SSILVB (Bitmask AO + SSGI) + Skylighting + Contact Shadows
struct OccOut {
    @location(0) light: vec4<f32>, // r = SSILVB bitmask AO, g = contact shadow, b = skylighting, a = 1
    @location(1) gi: vec4<f32>,    // rgb = 1-bounce SSGI radiance, a = confidence
};

// Maps a slice horizon interval [h0, h1] in [-1, 1] into a 32-bit visibility bitmask (Therrien et al., 2023).
fn sector_bitmask(h_low: f32, h_high: f32) -> u32 {
    let a = clamp((h_low + 1.0) * 0.5, 0.0, 1.0);
    let b = clamp((h_high + 1.0) * 0.5, 0.0, 1.0);
    let lo = u32(clamp(floor(a * 32.0), 0.0, 31.0));
    let hi = u32(clamp(ceil(b * 32.0), 0.0, 32.0));
    if (hi <= lo) {
        return 0u;
    }
    let count = hi - lo;
    if (count >= 32u) {
        return 0xffffffffu;
    }
    return ((1u << count) - 1u) << lo;
}

@fragment
fn fs_occlusion(in: FsIn) -> OccOut {
    var out: OccOut;
    let px = vec2<i32>(in.pos.xy);
    let z = half_meters(px);
    if (z > 180.0) {
        out.light = vec4<f32>(1.0);
        out.gi = vec4<f32>(0.0);
        return out;
    }
    let p = half_offset(px);
    // Of each pair of neighbors, the one on the same surface.
    let l = half_offset(px - vec2<i32>(1, 0));
    let r = half_offset(px + vec2<i32>(1, 0));
    let u = half_offset(px - vec2<i32>(0, 1));
    let d = half_offset(px + vec2<i32>(0, 1));
    let dx = select(p - l, r - p, dot(r - p, r - p) < dot(p - l, p - l));
    let dy = select(p - u, d - p, dot(d - p, d - p) < dot(p - u, p - u));
    var n = normalize(cross(dy, dx) + vec3<f32>(0.0, 1e-7, 0.0));
    n = select(n, -n, dot(n, p) > 0.0);

    let turn = noise(in.pos.xy, post.depth.w);
    let half_sz = post.size.xy * 0.5;
    let view_dir = normalize(-p);
    let gi_mode = post.q5.x;
    let want_gi = gi_mode >= 1.5 && post.jitter.z > 0.0;
    let taps = i32(post.q0.x);

    var ambient = 1.0;
    var gi_accum = vec3<f32>(0.0);
    var sky_vis = 1.0;

    if (gi_mode >= 0.5 && taps > 0) {
        // SSILVB (Therrien et al., 2023): 32-bit visibility bitmask with finite surface thickness.
        let slices = select(2, select(3, 4, gi_mode >= 2.5), taps >= 12);
        let steps_per_side = clamp(taps / (slices * 2), 2, 6);
        let radius = max(post.sun.w * 1.45, z * 0.032);
        let reach = min(radius * post.depth.z / z, 110.0);
        let thickness = 0.42 + 0.018 * z;
        var vis_sum = 0.0;
        if (reach > 1.5) {
            for (var s = 0; s < slices; s = s + 1) {
                let angle = (f32(s) / f32(slices) + turn) * PI;
                let dir2 = vec2<f32>(cos(angle), sin(angle));
                var bitmask = 0u;
                for (var side = -1; side <= 1; side = side + 2) {
                    let sdir = dir2 * f32(side);
                    for (var step_i = 0; step_i < steps_per_side; step_i = step_i + 1) {
                        let k = (f32(step_i) + 0.35 + 0.45 * fract(turn * 7.13 + f32(s) * 0.37)) / f32(steps_per_side);
                        let q_px = clamp(px + vec2<i32>(sdir * (k * k * reach + 1.5)), vec2<i32>(0), vec2<i32>(half_sz) - 1);
                        let q = half_offset(q_px);
                        let delta = q - p;
                        let dist2 = dot(delta, delta);
                        if (dist2 < 1e-5 || dist2 > radius * radius * 2.2) {
                            continue;
                        }
                        let inv_d = inverseSqrt(dist2);
                        // Measure elevation above the surface tangent plane so flat floors/walls never self-occlude.
                        let elev_front = dot(delta, n) * inv_d;
                        if (elev_front <= 0.04) {
                            continue;
                        }
                        let dist = dist2 * inv_d;
                        let falloff = 1.0 - smoothstep(radius * 0.45, radius * 1.15, dist);
                        if (falloff <= 0.01) {
                            continue;
                        }
                        let back = delta - view_dir * thickness;
                        let elev_back = max(dot(back, n) * inverseSqrt(max(dot(back, back), 1e-5)), 0.0);
                        let lo = clamp(min(elev_front, elev_back), 0.0, 1.0) * falloff;
                        let hi = clamp(max(elev_front, elev_back), 0.0, 1.0) * falloff;
                        // Map hemisphere side into left [0..16) or right [16..32) half of the bitmask.
                        let sector = select(sector_bitmask(-hi, -lo), sector_bitmask(lo, hi), side > 0);
                        let new_bits = sector & (~bitmask);
                        if (new_bits != 0u) {
                            bitmask = bitmask | sector;
                            if (want_gi) {
                                let ndotl = max(elev_front, 0.0);
                                if (ndotl > 0.04) {
                                    let old_clip = post.prev_view_proj * vec4<f32>(q + post.eye.xyz, 1.0);
                                    if (old_clip.w > 0.1) {
                                        let suv = vec2<f32>(old_clip.x / old_clip.w * 0.5 + 0.5, 0.5 - old_clip.y / old_clip.w * 0.5);
                                        if (all(suv > vec2<f32>(0.01)) && all(suv < vec2<f32>(0.99))) {
                                            let rad = min(textureSampleLevel(tex_a, smp, suv, 0.0).rgb, vec3<f32>(4.5));
                                            let w_bits = f32(countOneBits(new_bits)) / 32.0;
                                            gi_accum += rad * (w_bits * ndotl * falloff);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                vis_sum += 1.0 - f32(countOneBits(bitmask)) / 32.0;
            }
            ambient = clamp(pow(vis_sum / f32(slices), 1.05), 0.22, 1.0);
            let gi_gain = select(2.0, 2.8, gi_mode >= 2.5);
            gi_accum = min(gi_accum * (gi_gain / f32(slices)), vec3<f32>(1.5));
        }
        ambient = mix(ambient, 1.0, smoothstep(110.0, 180.0, z));
        gi_accum = gi_accum * (1.0 - smoothstep(85.0, 150.0, z));
    } else if (taps > 0) {
        // Legacy SAO fallback when GI mode is Off but AO taps > 0.
        let radius = max(post.sun.w, z * 0.022);
        let reach = min(radius * post.depth.z / z, 90.0);
        let r2 = radius * radius;
        var sum = 0.0;
        if (reach > 1.0) {
            for (var i = 0; i < taps; i = i + 1) {
                let k = (f32(i) + 0.5) / f32(taps);
                let a = (k * 7.0 + turn) * 2.0 * PI;
                let v = half_offset(px + vec2<i32>(vec2<f32>(cos(a), sin(a)) * (k * reach + 1.0))) - p;
                let vv = dot(v, v);
                let f = max(r2 - vv, 0.0) / r2;
                sum += f * f * max((dot(v, n) - 0.012 - 0.0022 * z) / (vv + 0.02 * r2), 0.0) * radius;
            }
        }
        ambient = clamp(1.0 - sum * 1.35 / f32(taps), 0.0, 1.0);
        ambient = mix(ambient, 1.0, smoothstep(110.0, 180.0, z));
    }

    // Large-scale Skylighting: probes upward world-Y sky visibility (darkens interiors, roofs, alleys).
    if (post.q5.y > 0.0) {
        var blocked = 0.0;
        let sky_reach = clamp(4.5 * post.depth.z / max(z, 1.0), 8.0, 140.0);
        for (var i = 0; i < 6; i = i + 1) {
            let a = (f32(i) / 6.0 + turn) * 2.0 * PI;
            // Bias rays upward in screen space to catch roofs, canopies, and tall canyon walls.
            let step_px = vec2<f32>(cos(a) * 0.85, sin(a) * 0.55 - 0.65) * sky_reach * (0.45 + 0.55 * fract(f32(i) * 0.618 + turn));
            let q = half_offset(px + vec2<i32>(step_px));
            let dv = q - p;
            let len2 = dot(dv, dv);
            if (len2 > 0.25 && len2 < 650.0) {
                let up_sin = dv.y * inverseSqrt(len2);
                blocked += smoothstep(0.28, 0.78, up_sin);
            }
        }
        sky_vis = clamp(1.0 - (blocked / 6.0) * 0.85, 0.14, 1.0);
        sky_vis = mix(sky_vis, 1.0, smoothstep(120.0, 180.0, z));
    }

    var sun = 1.0;
    if (post.q0.y > 0.0 && dot(n, post.sun.xyz) > 0.0) {
        let reach = 0.30 + 0.016 * z;
        let thick = 0.12 + 0.012 * z;
        let origin = p + n * (0.006 + 0.0025 * z);
        for (var i = 0; i < 8; i = i + 1) {
            let k = (f32(i) + turn) / 8.0;
            let q = origin + post.sun.xyz * (reach * k * k + 0.004 * z);
            let clip = post.view_proj * vec4<f32>(q + post.eye.xyz, 1.0);
            let at = vec2<f32>(clip.x / clip.w * 0.5 + 0.5, 0.5 - clip.y / clip.w * 0.5);
            if (any(at < vec2<f32>(0.0)) || any(at > vec2<f32>(1.0))) {
                break;
            }
            let behind = clip.w - half_meters(vec2<i32>(at * half_sz));
            if (behind > 0.004 + 0.0022 * z && behind < thick) {
                sun = smoothstep(0.55, 1.0, k);
                break;
            }
        }
        sun = mix(sun, 1.0, smoothstep(90.0, 160.0, z));
    }
    out.light = vec4<f32>(ambient, sun, sky_vis, 1.0);
    out.gi = vec4<f32>(gi_accum, 1.0);
    return out;
}

// SIGMA-style tight depth edge-stopping filter for AO/contact/skylight + SVGF-style variance-guided
// filter for SSILVB indirect GI (tex_b).
@fragment
fn fs_occlusion_blur(in: FsIn) -> OccOut {
    let px = vec2<i32>(in.pos.xy);
    let most = vec2<i32>(post.size.xy * 0.5) - 1;
    let z = half_meters(px);
    let center_l = textureLoad(tex_a, px, 0).rgb;
    let center_g = textureLoad(tex_b, px, 0).rgb;
    let center_y = luma(center_g);
    var sum_l = center_l;
    var w_l = 1.0;
    var sum_g = center_g;
    var w_g = 1.0;
    let do_gi = post.q5.x >= 1.5;
    let do_world_gi = post.q5.w >= 1.5;
    for (var y = -1; y <= 1; y = y + 1) {
        for (var x = -1; x <= 1; x = x + 1) {
            if (x == 0 && y == 0) {
                continue;
            }
            let q = clamp(px + vec2<i32>(x, y), vec2<i32>(0), most);
            let dz = abs(half_meters(q) - z);
            // Tight SIGMA edge-stop for shadows/AO.
            let ws = max(1.0 - dz / (0.032 * z + 0.025), 0.0);
            sum_l += textureLoad(tex_a, q, 0).rgb * ws;
            w_l += ws;
            if (do_gi) {
                // Wider SVGF-style luma + depth bilateral filter for smooth noise-free SSGI bounce.
                let q2 = clamp(px + vec2<i32>(x * 2, y * 2), vec2<i32>(0), most);
                let gq = textureLoad(tex_b, q2, 0).rgb;
                let dz2 = abs(half_meters(q2) - z);
                let wg = max(1.0 - dz2 / (0.07 * z + 0.08), 0.0) * exp(-abs(luma(gq) - center_y) * 1.4);
                sum_g += gq * wg;
                w_g += wg;
            }
        }
    }
    var final_gi = select(vec3<f32>(0.0), sum_g / w_g, do_gi);
    if (do_world_gi) {
        // Upsample quarter-res compute SDF + spatial-hash World GI and fill off-screen bounce gaps.
        let wgi = textureSampleLevel(tex_c, smp, in.uv, 0.0);
        let ssgi_cov = clamp(luma(final_gi) * 0.55, 0.0, 0.65);
        final_gi = min(final_gi + wgi.rgb * (1.0 - ssgi_cov), vec3<f32>(1.65));
    }
    var out: OccOut;
    out.light = vec4<f32>(sum_l / w_l, 1.0);
    out.gi = vec4<f32>(final_gi, 1.0);
    return out;
}

// ---------------------------------------------------------------- light shafts
@fragment
fn fs_shafts(in: FsIn) -> @location(0) vec4<f32> {
    let steps = i32(post.q0.z);
    let ray = ray_at(in.uv);
    let far = min(half_meters(vec2<i32>(in.pos.xy) * 2), 130.0);
    let len = length(ray);
    let dir = ray / len;
    let stride = far / f32(steps);
    let offset = noise(in.pos.xy, post.depth.w);
    let has_far = post.ray.w > 0.5;
    var sum = 0.0;
    for (var i = 0; i < steps; i = i + 1) {
        let p = post.eye.xyz + ray * ((f32(i) + offset) * stride);
        let c = (post.light_view_proj * vec4<f32>(p, 1.0)).xyz;
        var lit = 1.0;
        let near_edge = max(abs(c.x), abs(c.y));
        if (near_edge < 1.0 && c.z > 0.0 && c.z < 1.0) {
            lit = textureSampleCompareLevel(shadow_map, shadow_sampler, vec2<f32>(c.x * 0.5 + 0.5, 0.5 - c.y * 0.5), c.z - 0.001);
        } else if (has_far) {
            let fc = (post.far_light_view_proj * vec4<f32>(p, 1.0)).xyz;
            let far_edge = max(abs(fc.x), abs(fc.y));
            if (far_edge < 1.0 && fc.z > 0.0 && fc.z < 1.0) {
                let far_lit = textureSampleCompareLevel(far_shadow_map, shadow_sampler, vec2<f32>(fc.x * 0.5 + 0.5, 0.5 - fc.y * 0.5), fc.z - 0.0012);
                lit = mix(far_lit, 1.0, smoothstep(0.86, 1.0, far_edge));
            }
        }
        sum += lit * exp(-max(p.y, 0.0) * 0.042);
    }
    // Forward scattering (Henyey-Greenstein, g = 0.62)
    let mu = dot(dir, post.sun.xyz);
    let phase = 0.6156 / (4.0 * PI * pow(1.3844 - 1.24 * mu, 1.5));
    return vec4<f32>(post.sun_color.rgb * (sum * stride * len * 0.0085 * max(phase - 0.09, 0.0)), 1.0);
}

@fragment
fn fs_shafts_blur(in: FsIn) -> @location(0) vec4<f32> {
    let px = vec2<i32>(in.pos.xy);
    let most = vec2<i32>(post.size.xy * 0.25) - 1;
    let z = half_meters(px * 2);
    var sum = vec3<f32>(0.0);
    var weight = 0.0;
    for (var y = -2; y <= 2; y = y + 1) {
        for (var x = -2; x <= 2; x = x + 1) {
            let q = clamp(px + vec2<i32>(x, y), vec2<i32>(0), most);
            let w = max(1.0 - abs(half_meters(q * 2) - z) / (0.15 * z + 0.5), 0.02);
            sum += textureLoad(tex_a, q, 0).rgb * w;
            weight += w;
        }
    }
    return vec4<f32>(sum / weight, 1.0);
}

// ---------------------------------------------------------------- joining frames
fn squash(c: vec3<f32>) -> vec3<f32> {
    return c / (1.0 + luma(c));
}

fn expand(c: vec3<f32>) -> vec3<f32> {
    return c / max(1.0 - luma(c), 1e-3);
}

// Where the last frame had what is seen at `uv`, `z` meters away, from the motion of the camera.
fn moved(uv: vec2<f32>, z: f32) -> vec2<f32> {
    // What the player holds goes with the camera.
    if (z < post.jitter.w) {
        return uv;
    }
    let old = post.prev_view_proj * vec4<f32>(post.eye.xyz + ray_at(uv) * z, 1.0);
    if (old.w <= 0.0) {
        return vec2<f32>(-1.0);
    }
    return vec2<f32>(old.x / old.w * 0.5 + 0.5, 0.5 - old.y / old.w * 0.5);
}

// Bicubic in five taps (Jimenez 2016): a bilinear one blurs a little more every frame.
fn sharp_history(uv: vec2<f32>) -> vec3<f32> {
    let size = post.size.zw;
    let at = uv * size;
    let c = floor(at - 0.5) + 0.5;
    let f = at - c;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let p0 = (c - 1.0) / size;
    let p12 = (c + w2 / w12) / size;
    let p3 = (c + 2.0) / size;
    var sum = vec4<f32>(textureSampleLevel(tex_b, smp, p12, 0.0).rgb, 1.0) * (w12.x * w12.y);
    sum += vec4<f32>(textureSampleLevel(tex_b, smp, vec2<f32>(p12.x, p0.y), 0.0).rgb, 1.0) * (w12.x * w0.y);
    sum += vec4<f32>(textureSampleLevel(tex_b, smp, vec2<f32>(p0.x, p12.y), 0.0).rgb, 1.0) * (w0.x * w12.y);
    sum += vec4<f32>(textureSampleLevel(tex_b, smp, vec2<f32>(p3.x, p12.y), 0.0).rgb, 1.0) * (w3.x * w12.y);
    sum += vec4<f32>(textureSampleLevel(tex_b, smp, vec2<f32>(p12.x, p3.y), 0.0).rgb, 1.0) * (w12.x * w3.y);
    return max(sum.rgb / sum.a, vec3<f32>(0.0));
}

// SGSR 2-style YCoCg color space for crisp temporal variance clipping without RGB chroma smear.
fn rgb_to_ycocg(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        0.25 * c.r + 0.5 * c.g + 0.25 * c.b,
        0.5 * c.r - 0.5 * c.b,
        -0.25 * c.r + 0.5 * c.g - 0.25 * c.b,
    );
}

fn ycocg_to_rgb(y: vec3<f32>) -> vec3<f32> {
    let tmp = y.x - y.z;
    return max(vec3<f32>(tmp + y.y, y.x + y.z, tmp - y.y), vec3<f32>(0.0));
}

@fragment
fn fs_resolve(in: FsIn) -> @location(0) vec4<f32> {
    if (post.q3.x == 0.0) {
        return vec4<f32>(textureSampleLevel(tex_a, smp, min(in.uv * post.size.xy, post.size.xy - 0.5) * post.texel.xy, 0.0).rgb, 1.0);
    }
    let at = in.uv * post.size.xy + post.jitter.xy;
    let base = floor(at);
    let most = vec2<i32>(post.size.xy) - 1;
    let f = at - base - 0.5;
    let p = vec2<i32>(base);
    // The pixel and the four beside it, evaluated in Karis-compressed YCoCg (SGSR 2).
    let c0 = rgb_to_ycocg(squash(textureLoad(tex_a, clamp(p, vec2<i32>(0), most), 0).rgb));
    let c1 = rgb_to_ycocg(squash(textureLoad(tex_a, vec2<i32>(max(p.x - 1, 0), min(p.y, most.y)), 0).rgb));
    let c2 = rgb_to_ycocg(squash(textureLoad(tex_a, min(p + vec2<i32>(1, 0), most), 0).rgb));
    let c3 = rgb_to_ycocg(squash(textureLoad(tex_a, vec2<i32>(min(p.x, most.x), max(p.y - 1, 0)), 0).rgb));
    let c4 = rgb_to_ycocg(squash(textureLoad(tex_a, min(p + vec2<i32>(0, 1), most), 0).rgb));
    // Responsive Lanczos-like kernel weighting subpixel hits higher.
    let side = exp(vec4<f32>(-f.x, f.x, -f.y, f.y) * 5.2 - 2.6);
    let best = exp(-2.6 * dot(f, f));
    let sum = c0 + c1 * side.x + c2 * side.y + c3 * side.z + c4 * side.w;
    let total = 1.0 + dot(side, vec4<f32>(1.0));
    // Edges move with what is in front of them: pick the closest depth and dilate its object velocity.
    let p0 = clamp(p, vec2<i32>(0), most);
    let p1 = clamp(p + vec2<i32>(-1, -1), vec2<i32>(0), most);
    let p2 = clamp(p + vec2<i32>(1, -1), vec2<i32>(0), most);
    let p3 = clamp(p + vec2<i32>(-1, 1), vec2<i32>(0), most);
    let p4 = clamp(p + vec2<i32>(1, 1), vec2<i32>(0), most);
    let d0 = textureLoad(tex_raw, p0, 0).r;
    let d1 = textureLoad(tex_raw, p1, 0).r;
    let d2 = textureLoad(tex_raw, p2, 0).r;
    let d3 = textureLoad(tex_raw, p3, 0).r;
    let d4 = textureLoad(tex_raw, p4, 0).r;
    var near = d0;
    var best_p = p0;
    if (d1 < near) { near = d1; best_p = p1; }
    if (d2 < near) { near = d2; best_p = p2; }
    if (d3 < near) { near = d3; best_p = p3; }
    if (d4 < near) { near = d4; best_p = p4; }
    let far_d = max(d0, max(max(d1, d2), max(d3, d4)));
    let now = sum / total;
    var delta_uv = vec2<f32>(0.0);
    if (post.sun_color.w > 0.5) {
        delta_uv = textureLoad(tex_vel, best_p, 0).rg;
    }
    let old_uv = moved(in.uv, meters(near)) + delta_uv;
    if (post.jitter.z == 0.0 || any(old_uv < vec2<f32>(0.0)) || any(old_uv > vec2<f32>(1.0))) {
        return vec4<f32>(expand(ycocg_to_rgb(now)), 1.0);
    }
    let mean = (c0 + c1 + c2 + c3 + c4) * 0.2;
    let variance = max((c0 * c0 + c1 * c1 + c2 * c2 + c3 * c3 + c4 * c4) * 0.2 - mean * mean, vec3<f32>(0.0));
    // Tighten variance box on depth edges & moving objects (SGSR 2 style) to eliminate unit/vehicle ghosting.
    let edge_gap = clamp((meters(far_d) - meters(near)) / max(meters(near) * 0.15, 0.2), 0.0, 1.0);
    let obj_speed = length(delta_uv * post.size.zw);
    let moving_tighten = clamp(obj_speed * 0.12, 0.0, 1.0);
    let gamma = mix(1.30, 0.78, max(edge_gap, moving_tighten * 0.75));
    let spread = sqrt(variance) * gamma;
    let speed = length((in.uv - old_uv) * post.size.zw);
    var last: vec3<f32>;
    if (post.q3.z > 0.0 && speed > 0.02) {
        last = sharp_history(old_uv);
    } else {
        last = textureSampleLevel(tex_b, smp, old_uv, 0.0).rgb;
    }
    let old = rgb_to_ycocg(squash(last));
    let away = old - mean;
    let over = abs(away) / max(spread, vec3<f32>(1e-4));
    let kept = mean + away / max(max(over.x, max(over.y, over.z)), 1.0);
    let share = 0.04 + 0.10 * best + min(speed * 0.005, 0.10) + edge_gap * 0.12 + moving_tighten * 0.08;
    return vec4<f32>(expand(ycocg_to_rgb(mix(kept, now, clamp(share, 0.04, 0.50)))), 1.0);
}

// ---------------------------------------------------------------- bloom
fn tap(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(tex_a, smp, uv, 0.0).rgb;
}

fn glowing(c: vec3<f32>) -> vec3<f32> {
    let l = luma(c);
    return min(c * mix(0.03, 1.0, smoothstep(0.75, 1.9, l)), vec3<f32>(9.0));
}

fn calm(c: vec3<f32>) -> vec4<f32> {
    return vec4<f32>(c, 1.0) / (1.0 + luma(c));
}

// First level at a quarter of the size: four taps cover every pixel.
@fragment
fn fs_first_quarter(in: FsIn) -> @location(0) vec4<f32> {
    let t = 1.0 / vec2<f32>(textureDimensions(tex_a));
    let uv = in.uv * post.texel.zw;
    let s = calm(tap(uv + t * vec2<f32>(-1.0, -1.0))) + calm(tap(uv + t * vec2<f32>(1.0, -1.0))) + calm(tap(uv + t * vec2<f32>(-1.0, 1.0))) + calm(tap(uv + t));
    return vec4<f32>(glowing(s.rgb / s.a), 1.0);
}

// 13 taps in five overlapping boxes (Jimenez 2014).
fn down(uv: vec2<f32>, first: bool) -> vec3<f32> {
    let t = 1.0 / vec2<f32>(textureDimensions(tex_a));
    let a = tap(uv + t * vec2<f32>(-2.0, -2.0));
    let b = tap(uv + t * vec2<f32>(0.0, -2.0));
    let c = tap(uv + t * vec2<f32>(2.0, -2.0));
    let d = tap(uv + t * vec2<f32>(-2.0, 0.0));
    let e = tap(uv);
    let f = tap(uv + t * vec2<f32>(2.0, 0.0));
    let g = tap(uv + t * vec2<f32>(-2.0, 2.0));
    let h = tap(uv + t * vec2<f32>(0.0, 2.0));
    let i = tap(uv + t * vec2<f32>(2.0, 2.0));
    let j = tap(uv + t * vec2<f32>(-1.0, -1.0));
    let k = tap(uv + t * vec2<f32>(1.0, -1.0));
    let l = tap(uv + t * vec2<f32>(-1.0, 1.0));
    let m = tap(uv + t * vec2<f32>(1.0, 1.0));
    let inner = (j + k + l + m) * 0.25;
    let nw = (a + b + d + e) * 0.25;
    let ne = (b + c + e + f) * 0.25;
    let sw = (d + e + g + h) * 0.25;
    let se = (e + f + h + i) * 0.25;
    if (first) {
        let s = calm(inner) * 0.5 + (calm(nw) + calm(ne) + calm(sw) + calm(se)) * 0.125;
        return s.rgb / s.a;
    }
    return inner * 0.5 + (nw + ne + sw + se) * 0.125;
}

@fragment
fn fs_first_half(in: FsIn) -> @location(0) vec4<f32> {
    return vec4<f32>(glowing(down(in.uv * post.texel.zw, true)), 1.0);
}

@fragment
fn fs_history_down(in: FsIn) -> @location(0) vec4<f32> {
    // Fast 4-tap bilinear box downsample for Rough SSR mip-chain (clamped to prevent HDR fireflies).
    let t = 0.5 / vec2<f32>(textureDimensions(tex_a));
    let a = min(tap(in.uv + vec2<f32>(-t.x, -t.y)), vec3<f32>(10.0));
    let b = min(tap(in.uv + vec2<f32>(t.x, -t.y)), vec3<f32>(10.0));
    let c = min(tap(in.uv + vec2<f32>(-t.x, t.y)), vec3<f32>(10.0));
    let d = min(tap(in.uv + vec2<f32>(t.x, t.y)), vec3<f32>(10.0));
    return vec4<f32>((a + b + c + d) * 0.25, 1.0);
}

@fragment
fn fs_down(in: FsIn) -> @location(0) vec4<f32> {
    return vec4<f32>(down(in.uv, false), 1.0);
}

@fragment
fn fs_up(in: FsIn) -> @location(0) vec4<f32> {
    let t = 1.0 / vec2<f32>(textureDimensions(tex_a));
    var s = tap(in.uv) * 4.0;
    s += (tap(in.uv + t * vec2<f32>(-1.0, 0.0)) + tap(in.uv + t * vec2<f32>(1.0, 0.0)) + tap(in.uv + t * vec2<f32>(0.0, -1.0)) + tap(in.uv + t * vec2<f32>(0.0, 1.0))) * 2.0;
    s += tap(in.uv - t) + tap(in.uv + t) + tap(in.uv + t * vec2<f32>(-1.0, 1.0)) + tap(in.uv + t * vec2<f32>(1.0, -1.0));
    return vec4<f32>(s / 16.0, 1.0);
}

// ---------------------------------------------------------------- image of the sky, rougher
fn unfold(uv: vec2<f32>) -> vec3<f32> {
    let p = uv * 2.0 - 1.0;
    var d = vec3<f32>(p.x, 1.0 - abs(p.x) - abs(p.y), p.y);
    if (d.y < 0.0) {
        let s = select(vec2<f32>(-1.0), vec2<f32>(1.0), p >= vec2<f32>(0.0));
        let q = (1.0 - abs(p.yx)) * s;
        d = vec3<f32>(q.x, d.y, q.y);
    }
    return normalize(d);
}

fn fold(d: vec3<f32>) -> vec2<f32> {
    let p = d.xz / (abs(d.x) + abs(d.y) + abs(d.z));
    let s = select(vec2<f32>(-1.0), vec2<f32>(1.0), p >= vec2<f32>(0.0));
    return select((1.0 - abs(p.yx)) * s, p, d.y >= 0.0) * 0.5 + 0.5;
}

@fragment
fn fs_sky_blur(in: FsIn) -> @location(0) vec4<f32> {
    let n = unfold(in.uv);
    let t = normalize(cross(select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(n.y) > 0.9), n));
    let b = cross(n, t);
    // The cone doubles with each level, as the texels do.
    let width = 5.0 / vec2<f32>(textureDimensions(tex_a)).x;
    var sum = textureSampleLevel(tex_a, smp, in.uv, 0.0).rgb;
    for (var i = 0; i < 12; i = i + 1) {
        let r = sqrt((f32(i) + 0.5) / 12.0) * width;
        let a = f32(i) * 2.399963;
        sum += textureSampleLevel(tex_a, smp, fold(normalize(n + (t * cos(a) + b * sin(a)) * r)), 0.0).rgb;
    }
    return vec4<f32>(sum / 13.0, 1.0);
}

// ---------------------------------------------------------------- grading
fn aces(x: vec3<f32>) -> vec3<f32> {
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3<f32>(0.0), vec3<f32>(1.0));
}

// AgX (Troy Sobotka), with the polynomial of Benjamin Wrensch and some of its "punchy" look.
fn agx(c: vec3<f32>) -> vec3<f32> {
    let inset = mat3x3<f32>(0.842479062253094, 0.0423282422610123, 0.0423756549057051, 0.0784335999999992, 0.878468636469772, 0.0784336, 0.0792237451477643, 0.0791661274605434, 0.879142973793104);
    let outset = mat3x3<f32>(1.19687900512017, -0.0528968517574562, -0.0529716355144438, -0.0980208811401368, 1.15190312990417, -0.0980434501171241, -0.0990297440797205, -0.0989611768448433, 1.15107367264116);
    let x = (clamp(log2(max(inset * c, vec3<f32>(1e-10))), vec3<f32>(-12.47393), vec3<f32>(4.026069)) + 12.47393) / 16.5;
    let x2 = x * x;
    let x4 = x2 * x2;
    var v = 15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x - 0.00232;
    v = pow(max(v, vec3<f32>(0.0)), vec3<f32>(1.22));
    v = mix(vec3<f32>(luma(v)), v, 1.30);
    return pow(clamp(outset * v, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(2.2));
}

// Khronos PBR Neutral.
fn neutral(c: vec3<f32>) -> vec3<f32> {
    let low = min(c.r, min(c.g, c.b));
    let offset = select(0.04, low - 6.25 * low * low, low < 0.08);
    let x = c - offset;
    let peak = max(x.r, max(x.g, x.b));
    let start = 0.8 - 0.04;
    if (peak < start) {
        return max(x, vec3<f32>(0.0));
    }
    let d = 1.0 - start;
    let new_peak = 1.0 - d * d / (peak + d - start);
    let g = 1.0 - 1.0 / (0.15 * (peak - new_peak) + 1.0);
    return clamp(mix(x * (new_peak / peak), vec3<f32>(new_peak), g), vec3<f32>(0.0), vec3<f32>(1.0));
}

// 3-way ASC-CDL-style lift / gamma / gain in post-tonemap linear space.
fn lift_gamma_gain(c: vec3<f32>, lift: vec3<f32>, gamma: vec3<f32>, gain: vec3<f32>) -> vec3<f32> {
    let lifted = clamp(c * gain + lift * (vec3<f32>(1.0) - c), vec3<f32>(0.0), vec3<f32>(1.0));
    return pow(max(lifted, vec3<f32>(1e-5)), vec3<f32>(1.0) / max(gamma, vec3<f32>(0.25)));
}

// Zero-cost artistic color grading presets (post-tonemap linear space) with 3-way lift/gamma/gain.
fn apply_grade(c: vec3<f32>, mode: f32) -> vec3<f32> {
    if (mode < 0.5) {
        return c;
    }
    let y = luma(c);
    if (mode < 1.5) {
        // Tactical: cool shadow lift, crisp neutral midtones, clean daylight gain.
        return lift_gamma_gain(c, vec3<f32>(-0.004, 0.000, 0.008), vec3<f32>(0.99, 1.00, 1.02), vec3<f32>(1.03, 1.01, 0.98));
    }
    if (mode < 2.5) {
        // Filmic: subtle teal shadow lift, balanced midtones, warm highlight gain.
        return lift_gamma_gain(c, vec3<f32>(-0.003, 0.002, 0.007), vec3<f32>(1.00, 1.00, 0.99), vec3<f32>(1.05, 1.01, 0.95));
    }
    if (mode < 3.5) {
        // Vibrant: punchy saturation with rich midtone gamma and crisp highlights.
        let boosted = mix(vec3<f32>(y), c, 1.18);
        return lift_gamma_gain(boosted, vec3<f32>(0.0, 0.002, 0.004), vec3<f32>(1.02, 1.03, 1.04), vec3<f32>(1.02, 1.03, 1.04));
    }
    // Gritty: wartime high-contrast slight desaturation with crushed warm-slate shadows.
    let muted = mix(vec3<f32>(y), c, 0.78);
    return lift_gamma_gain(muted, vec3<f32>(-0.006, -0.006, -0.004), vec3<f32>(0.97, 0.96, 0.94), vec3<f32>(1.04, 1.01, 0.95));
}

fn tonemap_curve(x: vec3<f32>) -> vec3<f32> {
    if (post.q2.x == 0.0) {
        return aces(x);
    }
    if (post.q2.x == 1.0) {
        return agx(x);
    }
    return neutral(x);
}

// Fast single-pass FXAA 3.11-style edge anti-aliasing when TAA is off.
fn fxaa_sample(uv: vec2<f32>, most: vec2<f32>) -> vec3<f32> {
    let t = 1.0 / vec2<f32>(textureDimensions(tex_a));
    let m = tap(uv);
    let nw = tap(min(uv + vec2<f32>(-t.x, -t.y), most));
    let ne = tap(min(uv + vec2<f32>(t.x, -t.y), most));
    let sw = tap(min(uv + vec2<f32>(-t.x, t.y), most));
    let se = tap(min(uv + vec2<f32>(t.x, t.y), most));
    let lm = luma(m);
    let lnw = luma(nw);
    let lne = luma(ne);
    let lsw = luma(sw);
    let lse = luma(se);
    let lmin = min(lm, min(min(lnw, lne), min(lsw, lse)));
    let lmax = max(lm, max(max(lnw, lne), max(lsw, lse)));
    let range = lmax - lmin;
    if (range < max(0.04, lmax * 0.12)) {
        return m;
    }
    var dir = vec2<f32>(-((lnw + lne) - (lsw + lse)), (lnw + lsw) - (lne + lse));
    let reduce = max((lnw + lne + lsw + lse) * 0.03125, 1.0 / 128.0);
    let rcp = 1.0 / (min(abs(dir.x), abs(dir.y)) + reduce);
    dir = clamp(dir * rcp, vec2<f32>(-4.0), vec2<f32>(4.0)) * t;
    let a = 0.5 * (tap(clamp(uv + dir * (1.0 / 3.0 - 0.5), vec2<f32>(0.0), most)) + tap(clamp(uv + dir * (2.0 / 3.0 - 0.5), vec2<f32>(0.0), most)));
    let b = a * 0.5 + 0.25 * (tap(clamp(uv - dir * 0.5, vec2<f32>(0.0), most)) + tap(clamp(uv + dir * 0.5, vec2<f32>(0.0), most)));
    let lb = luma(b);
    return select(b, a, lb < lmin || lb > lmax);
}

@fragment
fn fs_composite(in: FsIn) -> @location(0) vec4<f32> {
    let most = post.texel.zw - 0.5 / vec2<f32>(textureDimensions(tex_a));
    var sample_uv = in.uv;
    if (post.q5.z > 0.0) {
        // Post-pass thermal shimmer & shockwave distortion around fires, explosions and VTOL jets.
        let t = post.eye.w;
        var warp = vec2<f32>(0.0);
        for (var i = 0; i < 4; i = i + 1) {
            let h = post.heat[i];
            if (h.w > 0.01) {
                let d = sample_uv - h.xy;
                let r = length(d);
                if (r < h.z) {
                    let fall = (1.0 - r / h.z);
                    let ripple = vec2<f32>(sin(sample_uv.y * 140.0 - t * 18.0 + f32(i) * 3.1), cos(sample_uv.x * 110.0 - t * 14.0));
                    warp += ripple * (fall * fall * h.w * 0.0045);
                }
            }
        }
        sample_uv = clamp(sample_uv + warp, vec2<f32>(0.0), vec2<f32>(1.0));
    }
    let uv = min(sample_uv * post.texel.zw, most);
    var hdr = tap(uv);
    if (post.q4.x > 0.0) {
        hdr = fxaa_sample(uv, most);
    }

    var blur_mix = 0.0;
    if (post.q0.w > 0.0) {
        let px = clamp(vec2<i32>(in.uv * post.size.xy), vec2<i32>(0), vec2<i32>(post.size.xy) - 1);
        let d = textureLoad(tex_raw, px, 0).r;
        var delta_uv = vec2<f32>(0.0);
        if (post.sun_color.w > 0.5) {
            delta_uv = textureLoad(tex_vel, px, 0).rg;
        }
        var step = (in.uv - (moved(in.uv, meters(d)) + delta_uv)) * post.q0.w;
        let long = length(step * post.size.zw);
        if (long > 1.5 && long < 1000.0 && post.jitter.z > 0.0) {
            blur_mix = smoothstep(1.5, 5.0, long);
            step = step * min(1.0, 0.03 * post.size.w / long);
            let jitter = noise(in.pos.xy, post.depth.w) - 0.5;
            for (var i = 1; i < 8; i = i + 1) {
                let q = clamp(in.uv + step * ((f32(i) + jitter) / 8.0 - 0.5), vec2<f32>(0.0), vec2<f32>(1.0));
                hdr += tap(min(q * post.texel.zw, most));
            }
            hdr = hdr / 8.0;
        }
    }
    let bloom_raw = textureSampleLevel(tex_b, smp, in.uv, 0.0).rgb;
    // Energy-conserving bloom blend + optional reddish film emulsion halation on extreme highlights.
    let bloom_energy = clamp(post.q1.y * 0.42, 0.0, 0.45);
    hdr = mix(hdr, hdr + bloom_raw * (post.q1.y / max(bloom_energy, 1e-4)), bloom_energy);
    if (post.q4.y > 0.0) {
        let bright = max(bloom_raw - vec3<f32>(0.35), vec3<f32>(0.0));
        hdr += bright * vec3<f32>(1.35, 0.34, 0.14) * (post.q4.y * 0.22);
    }
    if (post.q3.y > 0.0) {
        hdr += textureSampleLevel(tex_c, smp, min(in.uv * post.size.xy * 0.25, post.size.xy * 0.25 - 0.5) / vec2<f32>(textureDimensions(tex_c)), 0.0).rgb;
    }
    // Gentle scene auto-exposure derived from 4-quadrant wide bloom average (stable, no single-texel pumping).
    var exp_scale = post.q2.y;
    if (post.q4.w > 0.0) {
        let b0 = textureSampleLevel(tex_b, smp, vec2<f32>(0.25, 0.25), 0.0).rgb;
        let b1 = textureSampleLevel(tex_b, smp, vec2<f32>(0.75, 0.25), 0.0).rgb;
        let b2 = textureSampleLevel(tex_b, smp, vec2<f32>(0.25, 0.75), 0.0).rgb;
        let b3 = textureSampleLevel(tex_b, smp, vec2<f32>(0.75, 0.75), 0.0).rgb;
        let scene_luma = max(luma((b0 + b1 + b2 + b3) * 0.25), 0.04);
        let auto_gain = clamp(pow(0.28 / scene_luma, 0.18), 0.82, 1.24);
        exp_scale = exp_scale * auto_gain;
    }
    let centered = (in.uv - 0.5) * vec2<f32>(1.15, 1.0);
    let vig_scale = exp_scale * (1.0 - smoothstep(0.55, 1.15, length(centered)) * 0.22 * post.q1.z);
    hdr = hdr * vig_scale;

    var c = tonemap_curve(hdr);
    // Contrast-adaptive sharpening (CAS) after tonemapping in perceptual space to avoid HDR highlight ringing.
    if (post.q1.x > 0.0 && blur_mix < 0.99) {
        let t = 1.0 / vec2<f32>(textureDimensions(tex_a));
        let a = tonemap_curve(tap(min(uv + vec2<f32>(t.x, 0.0), most)) * vig_scale);
        let b = tonemap_curve(tap(max(uv - vec2<f32>(t.x, 0.0), vec2<f32>(0.0))) * vig_scale);
        let d0 = tonemap_curve(tap(min(uv + vec2<f32>(0.0, t.y), most)) * vig_scale);
        let d1 = tonemap_curve(tap(max(uv - vec2<f32>(0.0, t.y), vec2<f32>(0.0))) * vig_scale);
        let low = min(c, min(min(a, b), min(d0, d1)));
        let high = max(c, max(max(a, b), max(d0, d1)));
        let amount = post.q1.x * (1.0 - blur_mix) * sqrt(clamp(luma(low) / max(luma(high), 1e-4), 0.0, 1.0));
        c = clamp(c + (c - (a + b + d0 + d1) * 0.25) * amount * 1.4, low * 0.90, high * 1.10);
    }
    c = apply_grade(c, post.q4.z);
    c = mix(vec3<f32>(luma(c)), c, post.q2.w);
    // Contrast around the middle gray that the eye sees, plus display gamma calibration (`ray_x.w`).
    var s = sqrt(max(c, vec3<f32>(0.0)));
    s = clamp((s - 0.42) * post.q2.z + 0.42, vec3<f32>(0.0), vec3<f32>(1.0));
    s = pow(max(s, vec3<f32>(0.0)), vec3<f32>(1.0 / clamp(post.ray_x.w, 0.75, 1.35)));
    let speck = noise(in.pos.xy, post.depth.w) - 0.5;
    s = max(s + speck * (1.0 / 255.0 + post.q1.w * 0.10 * (1.0 - s)), vec3<f32>(0.0));
    return vec4<f32>(s * s, 1.0);
}
