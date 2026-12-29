// Lightweight World-Space SDF GI + Two-Level Spatial-Hash Radiance Cache (GI-1.0 / Brixelizer-style, no RT cores).
// Pass 1 (`cs_gi_inject`): projects previous-frame visible surface radiance into a 3D spatial-hash cache.
// Pass 2 (`cs_gi_trace`): traces short jittered hemisphere rays against proxy SDF occluders at quarter-res,
//                         reading cached off-screen radiance on hits while keeping dark interiors leak-free.

struct GiParams {
    view_proj: mat4x4<f32>,
    prev_view_proj: mat4x4<f32>,
    eye: vec4<f32>,       // xyz = camera world pos, w = frame index
    sun_dir: vec4<f32>,   // xyz = sun dir, w = outdoor factor (0 in dark underground maps, 1 outdoors)
    sun_color: vec4<f32>, // rgb = sun color, w = occluder count
    sky_color: vec4<f32>, // rgb = sky ambient, w = ground floor y
    ray: vec4<f32>,       // xyz = top-left view ray at z=1, w = valid_history (0 or 1)
    ray_x: vec4<f32>,
    ray_y: vec4<f32>,
    dims: vec4<u32>,      // x = half_w, y = half_h, z = out_w, w = out_h
    depth: vec4<f32>,     // x = cell_near, y = cell_far, z = gi_strength, w = bounce_decay
};

// Axis-aligned proxy SDF box for world-space occlusion and off-screen bounce estimation (32 bytes).
struct GiOccluder {
    center_r: vec4<f32>,  // xyz = box center, w = bounding radius
    half_ext: vec4<f32>,  // xyz = half extents, w = bounce albedo luma
};

// One slot of the spatial-hash radiance cache (32 bytes).
struct HashCell {
    radiance: vec4<f32>,  // rgb = EMA linear HDR radiance, a = sample weight
    info: vec4<u32>,      // x = hash key, y = last frame touched, z = normal octant, w = level
};

@group(0) @binding(0) var<uniform> gi: GiParams;
@group(0) @binding(1) var<storage, read> occluders: array<GiOccluder>;
@group(0) @binding(2) var<storage, read_write> hash_cache: array<HashCell>;
@group(0) @binding(3) var half_depth: texture_2d<f32>;
@group(0) @binding(4) var last_frame: texture_2d<f32>;
@group(0) @binding(5) var linear_smp: sampler;
@group(0) @binding(6) var out_gi: texture_storage_2d<rgba16float, write>;

const CACHE_MASK: u32 = 16383u; // 16384 cells = 512 KB VRAM
const PI: f32 = 3.14159265359;

fn gi_noise(p: vec2<f32>, frame: f32) -> f32 {
    let f = frame % 64.0;
    let q = p + vec2<f32>(0.754877666 * f * 37.0, 0.569840291 * f * 37.0);
    return fract(52.9829189 * fract(dot(q, vec2<f32>(0.06711056, 0.00583715))));
}

fn ray_at(uv: vec2<f32>) -> vec3<f32> {
    return gi.ray.xyz + gi.ray_x.xyz * uv.x + gi.ray_y.xyz * uv.y;
}

fn half_world(px: vec2<i32>) -> vec4<f32> {
    let lim = vec2<i32>(i32(gi.dims.x) - 1, i32(gi.dims.y) - 1);
    let q = clamp(px, vec2<i32>(0), lim);
    let z = textureLoad(half_depth, q, 0).r;
    let uv = (vec2<f32>(q) + 0.5) / vec2<f32>(f32(gi.dims.x), f32(gi.dims.y));
    return vec4<f32>(gi.eye.xyz + ray_at(uv) * z, z);
}

fn reconstruct_normal(px: vec2<i32>, p: vec3<f32>) -> vec3<f32> {
    let l = half_world(px - vec2<i32>(1, 0)).xyz;
    let r = half_world(px + vec2<i32>(1, 0)).xyz;
    let u = half_world(px - vec2<i32>(0, 1)).xyz;
    let d = half_world(px + vec2<i32>(0, 1)).xyz;
    let dx = select(p - l, r - p, dot(r - p, r - p) < dot(p - l, p - l));
    let dy = select(p - u, d - p, dot(d - p, d - p) < dot(p - u, p - u));
    var n = normalize(cross(dy, dx) + vec3<f32>(0.0, 1e-6, 0.0));
    if (dot(n, p - gi.eye.xyz) > 0.0) {
        n = -n;
    }
    return n;
}

fn normal_octant(n: vec3<f32>) -> u32 {
    let a = abs(n);
    if (a.y >= a.x && a.y >= a.z) {
        return select(1u, 0u, n.y >= 0.0);
    }
    if (a.x >= a.z) {
        return select(3u, 2u, n.x >= 0.0);
    }
    return select(5u, 4u, n.z >= 0.0);
}

fn spatial_hash(cell: vec3<i32>, oct: u32, level: u32) -> vec2<u32> {
    let x = bitcast<u32>(cell.x);
    let y = bitcast<u32>(cell.y);
    let z = bitcast<u32>(cell.z);
    var h = x * 73856093u ^ y * 19349663u ^ z * 83492791u ^ (oct * 2654435761u) ^ (level * 1597334677u);
    h = (h ^ (h >> 16u)) * 0x45d9f3bu;
    h = h ^ (h >> 16u);
    let key = (x * 1664525u + y * 1013904223u) ^ (z * 2246822519u) ^ ((oct + level * 8u) * 3266489917u) | 1u;
    return vec2<u32>(h & CACHE_MASK, key);
}

fn lookup_cache(world_p: vec3<f32>, n: vec3<f32>, frame: u32) -> vec4<f32> {
    let oct = normal_octant(n);
    // Check cascade 0 (fine 1.2 m cells) then cascade 1 (coarse 3.6 m cells).
    for (var lvl = 0u; lvl < 2u; lvl = lvl + 1u) {
        let cell_sz = select(gi.depth.y, gi.depth.x, lvl == 0u);
        let c = vec3<i32>(floor(world_p / cell_sz));
        let hk = spatial_hash(c, oct, lvl);
        let slot = hash_cache[hk.x];
        if (slot.info.x == hk.y && slot.radiance.a > 0.01) {
            let age = frame - slot.info.y;
            if (age < 90u) {
                let fresh = clamp(1.0 - f32(age) / 90.0, 0.0, 1.0);
                return vec4<f32>(slot.radiance.rgb, fresh * clamp(slot.radiance.a, 0.0, 1.0));
            }
        }
    }
    return vec4<f32>(0.0);
}

fn sdf_box(p: vec3<f32>, center: vec3<f32>, half_e: vec3<f32>) -> f32 {
    let q = abs(p - center) - half_e;
    return length(max(q, vec3<f32>(0.0))) + min(max(q.x, max(q.y, q.z)), 0.0);
}

// Evaluates lightweight world SDF: ground plane + up to 32 nearby proxy occluders.
// Returns (signed distance, approximate hit albedo luma).
fn eval_world_sdf(p: vec3<f32>, occ_count: u32) -> vec2<f32> {
    var d = p.y - gi.sky_color.w;
    var alb = 0.42;
    for (var i = 0u; i < occ_count; i = i + 1u) {
        let o = occluders[i];
        let to_c = p - o.center_r.xyz;
        if (dot(to_c, to_c) > (o.center_r.w + 4.0) * (o.center_r.w + 4.0)) {
            continue;
        }
        let bd = sdf_box(p, o.center_r.xyz, o.half_ext.xyz);
        if (bd < d) {
            d = bd;
            alb = o.half_ext.w;
        }
    }
    return vec2<f32>(d, alb);
}

// Pass 1: inject visible previous-frame surface radiance into both spatial-hash cascades.
// Dispatched over 1/8 screen grid (e.g. 80x45 -> 3600 threads) for negligible GPU cost.
@compute @workgroup_size(8, 8, 1)
fn cs_gi_inject(@builtin(global_invocation_id) id: vec3<u32>) {
    if (gi.ray.w < 0.5) {
        return;
    }
    let step_px = vec2<u32>(4u, 4u);
    let px = vec2<i32>(id.xy * step_px + vec2<u32>((u32(gi.eye.w) * 3u) & 3u, (u32(gi.eye.w) * 5u) & 3u));
    if (px.x >= i32(gi.dims.x) || px.y >= i32(gi.dims.y)) {
        return;
    }
    let wz = half_world(px);
    if (wz.w <= 0.25 || wz.w > 110.0) {
        return;
    }
    let old_clip = gi.prev_view_proj * vec4<f32>(wz.xyz, 1.0);
    if (old_clip.w <= 0.1) {
        return;
    }
    let suv = vec2<f32>(old_clip.x / old_clip.w * 0.5 + 0.5, 0.5 - old_clip.y / old_clip.w * 0.5);
    if (any(suv < vec2<f32>(0.01)) || any(suv > vec2<f32>(0.99))) {
        return;
    }
    let rad = min(textureSampleLevel(last_frame, linear_smp, suv, 1.0).rgb, vec3<f32>(5.0));
    let n = reconstruct_normal(px, wz.xyz);
    let oct = normal_octant(n);
    let frame = u32(gi.eye.w);

    // Populate fine cell near camera (< 32 m) and coarse cell everywhere (< 110 m).
    let lvl_start = select(1u, 0u, wz.w < 32.0);
    for (var lvl = lvl_start; lvl < 2u; lvl = lvl + 1u) {
        let cell_sz = select(gi.depth.y, gi.depth.x, lvl == 0u);
        let c = vec3<i32>(floor(wz.xyz / cell_sz));
        let hk = spatial_hash(c, oct, lvl);
        let cur = hash_cache[hk.x];
        if (cur.info.x == hk.y && (frame - cur.info.y) < 90u) {
            let blend = 0.18;
            hash_cache[hk.x].radiance = vec4<f32>(mix(cur.radiance.rgb, rad, blend), min(cur.radiance.a + 0.25, 1.0));
            hash_cache[hk.x].info = vec4<u32>(hk.y, frame, oct, lvl);
        } else {
            hash_cache[hk.x].radiance = vec4<f32>(rad, 0.45);
            hash_cache[hk.x].info = vec4<u32>(hk.y, frame, oct, lvl);
        }
    }
}

// Pass 2: quarter-res compute SDF hemisphere trace + spatial-hash radiance cache query.
@compute @workgroup_size(8, 8, 1)
fn cs_gi_trace(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= gi.dims.z || id.y >= gi.dims.w) {
        return;
    }
    let out_px = vec2<i32>(id.xy);
    let half_px = min(out_px * 2 + vec2<i32>(1, 1), vec2<i32>(i32(gi.dims.x) - 1, i32(gi.dims.y) - 1));
    let wz = half_world(half_px);
    if (wz.w <= 0.1 || wz.w > 135.0) {
        textureStore(out_gi, out_px, vec4<f32>(0.0));
        return;
    }
    let p = wz.xyz;
    let n = reconstruct_normal(half_px, p);
    let up = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(n.y) > 0.9);
    let t = normalize(cross(up, n));
    let b = cross(n, t);

    let occ_count = min(u32(gi.sun_color.w), 32u);
    let frame = u32(gi.eye.w);
    let r0 = gi_noise(vec2<f32>(id.xy), gi.eye.w);
    let r1 = gi_noise(vec2<f32>(id.xy) + vec2<f32>(17.3, 31.7), gi.eye.w);
    let outdoor = gi.sun_dir.w;

    // Also probe local spatial-hash cell for smooth multi-bounce fallback.
    let local_hit = lookup_cache(p + n * 0.6, n, frame);
    var accum = local_hit.rgb * (0.28 * local_hit.a);

    // Two cosine-weighted hemisphere rays with 4-step SDF sphere-tracing.
    for (var ray_i = 0; ray_i < 2; ray_i = ray_i + 1) {
        let u1 = fract(r0 + f32(ray_i) * 0.5);
        let u2 = fract(r1 + f32(ray_i) * 0.6180339);
        let phi = u1 * 2.0 * PI;
        let cos_theta = sqrt(clamp(1.0 - u2 * 0.88, 0.08, 1.0));
        let sin_theta = sqrt(max(1.0 - cos_theta * cos_theta, 0.0));
        let dir = normalize(t * (cos(phi) * sin_theta) + b * (sin(phi) * sin_theta) + n * cos_theta);

        var dist = 0.45;
        var hit = false;
        var hit_p = p;
        var hit_alb = 0.42;
        for (var s = 0; s < 4; s = s + 1) {
            let q = p + n * 0.18 + dir * dist;
            let sdf = eval_world_sdf(q, occ_count);
            if (sdf.x < 0.22) {
                hit = true;
                hit_p = q;
                hit_alb = sdf.y;
                break;
            }
            dist = min(dist + clamp(sdf.x, 0.55, 5.5), 18.0);
        }

        if (hit) {
            let cached = lookup_cache(hit_p, -dir, frame);
            if (cached.a > 0.05) {
                accum += cached.rgb * (cached.a * 0.72);
            } else if (outdoor > 0.05) {
                // Analytical sun-lit bounce proxy when a surface hasn't been seen on-screen yet.
                let sun_bounce = gi.sun_color.rgb * max(gi.sun_dir.y, 0.0) * hit_alb * 0.32;
                accum += sun_bounce * outdoor;
            }
        } else if (outdoor > 0.05) {
            // Ray escaped to open sky: contribute sky bounce ONLY outdoors (never leaks into underground interiors).
            let sky_hemi = gi.sky_color.rgb * (0.22 + 0.35 * max(dir.y, 0.0));
            accum += sky_hemi * outdoor;
        }
    }

    let fade = 1.0 - smoothstep(85.0, 135.0, wz.w);
    let final_gi = min(accum * (gi.depth.z * 0.5 * fade), vec3<f32>(1.35));
    textureStore(out_gi, out_px, vec4<f32>(final_gi, fade));
}
