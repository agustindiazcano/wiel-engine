// Exponential-depth 3D Froxel Volumetric Fog & Spotlights (160x90x64 / 80x45x32)
// with 6-neighbor variance-clipped temporal reprojection and analytical Beer-Lambert integration.

struct FroxelParams {
    view_proj: mat4x4<f32>,
    prev_view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    eye: vec4<f32>,       // w = time
    sun_dir: vec4<f32>,   // w = base fog density
    sun_color: vec4<f32>, // w = 1 when previous froxel history is valid
    ray: vec4<f32>,       // w = froxel near (m)
    ray_x: vec4<f32>,     // w = froxel far (m)
    ray_y: vec4<f32>,     // w = frame index (0..63)
    flash_pos: vec4<f32>,
    flash_dir: vec4<f32>,
    dims: vec4<u32>,        // x = w, y = h, z = d, w = 1 if space/goggles
    fog_color: vec4<f32>,   // w = height falloff (1 / mist_height)
    mist_params: vec4<f32>, // x = mist_speed, y = mist_height, zw = wind_xz
};

struct LocalLights {
    counts: vec4<u32>,
    params: vec4<f32>,
    tiles: vec4<u32>,
    grid: vec4<u32>,
    extra: vec4<u32>,
};

@group(0) @binding(0) var<uniform> fp: FroxelParams;
@group(0) @binding(1) var<uniform> lights: LocalLights;
@group(0) @binding(2) var shadow_map: texture_depth_2d;
@group(0) @binding(3) var shadow_sampler: sampler_comparison;
@group(0) @binding(4) var linear_sampler: sampler;
@group(0) @binding(5) var vol_in_a: texture_3d<f32>;
@group(0) @binding(6) var vol_in_b: texture_3d<f32>;
@group(0) @binding(7) var vol_out: texture_storage_3d<rgba16float, write>;
@group(0) @binding(8) var tile_lights: texture_2d_array<u32>;
@group(0) @binding(9) var light_data: texture_2d<f32>;

const PI: f32 = 3.14159265359;

fn frox_noise(p: vec3<f32>, frame: f32) -> f32 {
    let q = p.xy + vec2<f32>(p.z * 17.0, p.z * 31.0) + vec2<f32>(0.754877666 * frame * 37.0, 0.569840291 * frame * 37.0);
    return fract(52.9829189 * fract(dot(q, vec2<f32>(0.06711056, 0.00583715))));
}

fn slice_depth(slice: f32) -> f32 {
    let near = fp.ray.w;
    let far = fp.ray_x.w;
    return near * pow(far / near, slice / f32(fp.dims.z));
}

fn depth_to_slice_u(z: f32) -> f32 {
    let near = fp.ray.w;
    let far = fp.ray_x.w;
    return log2(max(z, near) / near) / max(log2(far / near), 1e-4);
}

fn hg_phase(cos_theta: f32, g: f32) -> f32 {
    let g2 = g * g;
    return (1.0 - g2) / (4.0 * PI * pow(max(1.0 + g2 - 2.0 * g * cos_theta, 0.02), 1.5));
}

fn froxel_ray(uv: vec2<f32>) -> vec3<f32> {
    return fp.ray.xyz + fp.ray_x.xyz * uv.x + fp.ray_y.xyz * uv.y;
}

fn mist_hash3(p: vec3<f32>) -> f32 {
    var q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn mist_noise3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let n00 = mix(mist_hash3(i + vec3<f32>(0.0, 0.0, 0.0)), mist_hash3(i + vec3<f32>(1.0, 0.0, 0.0)), u.x);
    let n10 = mix(mist_hash3(i + vec3<f32>(0.0, 1.0, 0.0)), mist_hash3(i + vec3<f32>(1.0, 1.0, 0.0)), u.x);
    let n01 = mix(mist_hash3(i + vec3<f32>(0.0, 0.0, 1.0)), mist_hash3(i + vec3<f32>(1.0, 0.0, 1.0)), u.x);
    let n11 = mix(mist_hash3(i + vec3<f32>(0.0, 1.0, 1.0)), mist_hash3(i + vec3<f32>(1.0, 1.0, 1.0)), u.x);
    return mix(mix(n00, n10, u.y), mix(n01, n11, u.y), u.z);
}

// Fast 2-octave world-space animated fBm for drifting 3D mist pockets.
fn mist_fbm3(p: vec3<f32>) -> f32 {
    return 0.65 * mist_noise3(p) + 0.35 * mist_noise3(p * 2.13 + vec3<f32>(7.1, 3.7, 11.3));
}

@compute @workgroup_size(8, 8, 1)
fn cs_froxel_inject(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= fp.dims.x || id.y >= fp.dims.y || id.z >= fp.dims.z) {
        return;
    }
    let coord = vec3<i32>(id);
    if (fp.dims.w != 0u) {
        textureStore(vol_out, coord, vec4<f32>(0.0));
        return;
    }

    let uv = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(fp.dims.xy);
    let jitter = frox_noise(vec3<f32>(id), fp.ray_y.w);
    let z = slice_depth(f32(id.z) + mix(0.25, 0.75, jitter));
    let ray = froxel_ray(uv);
    let view_dir = normalize(ray);
    let world = fp.eye.xyz + ray * z;

    // Subtle atmospheric base density + animated 3D moving mist pockets.
    let height_fade = exp(-max(world.y, -2.0) * fp.fog_color.w);
    var mist_mod = 1.0;
    if (fp.mist_params.x > 0.001 || fp.sun_dir.w > 0.02) {
        let advect = vec3<f32>(fp.mist_params.z, 0.12, fp.mist_params.w) * (fp.eye.w * fp.mist_params.x * 0.35);
        let n = mist_fbm3(world * 0.085 - advect);
        mist_mod = mix(0.42, 1.68, smoothstep(0.22, 0.82, n));
    }
    let base_sigma = fp.sun_dir.w * height_fade * mist_mod;
    var scatter = vec3<f32>(0.0);
    var sigma = base_sigma;
    // Ambient in-scattering for dense low-visibility mist so 1 m fog carries its fog tint.
    if (base_sigma > 0.015) {
        scatter += fp.fog_color.rgb * (base_sigma * 0.32);
    }

    // 1. Directional sun volumetric shafts (shadow-tested against near shadow map).
    let sun_power = max(fp.sun_color.r, max(fp.sun_color.g, fp.sun_color.b));
    if (sun_power > 0.02 && base_sigma > 1e-5) {
        let c = (fp.light_view_proj * vec4<f32>(world, 1.0)).xyz;
        var lit = 1.0;
        if (max(abs(c.x), abs(c.y)) < 1.0 && c.z > 0.0 && c.z < 1.0) {
            lit = textureSampleCompareLevel(shadow_map, shadow_sampler, vec2<f32>(c.x * 0.5 + 0.5, 0.5 - c.y * 0.5), c.z - 0.0012);
        }
        let mu = dot(view_dir, fp.sun_dir.xyz);
        let phase = hg_phase(mu, 0.62);
        scatter += fp.sun_color.rgb * (lit * base_sigma * max(phase - 0.05, 0.0) * 1.15);
    }

    // 2. Player tactical flashlight: crisp dust beam beyond 1.5 m (never washes close walls or gun).
    if (fp.flash_dir.w > 0.02 && z > 1.2) {
        let to_p = world - fp.flash_pos.xyz;
        let d2 = dot(to_p, to_p);
        let max_r = 26.0;
        if (d2 > 0.5 && d2 < max_r * max_r) {
            let inv_d = inverseSqrt(d2);
            let d = d2 * inv_d;
            let ldir = to_p * inv_d;
            let along = dot(ldir, fp.flash_dir.xyz);
            if (along > 0.80) {
                let cone = smoothstep(0.80, 0.96, along);
                let fall = (1.0 - d / max_r);
                let atten = fp.flash_dir.w * cone * fall * fall / (1.0 + 0.09 * d2);
                let phase = hg_phase(dot(view_dir, ldir), 0.65);
                let near_guard = smoothstep(1.2, 3.0, d);
                let beam_sigma = 0.012 * near_guard;
                scatter += vec3<f32>(1.0, 0.95, 0.84) * (atten * beam_sigma * (0.25 + phase * 1.6));
                sigma += beam_sigma * cone * 0.15;
            }
        }
    }

    // Tile lookup eliminates brute-force light loops across 921k froxels (15x-30x faster on iGPU).
    let tile_max = vec2<i32>(i32(max(lights.tiles.x, 1u)) - 1, i32(max(lights.tiles.y, 1u)) - 1);
    let tile = clamp(vec2<i32>(uv * vec2<f32>(lights.tiles.xy)), vec2<i32>(0), tile_max);
    let tile_meta = textureLoad(tile_lights, tile, 1, 0);
    let spot_mask = select(0u, tile_meta.y, lights.counts.z > 0u);
    let p_in_tile = select(0u, tile_meta.z, lights.counts.x > 0u);

    // 3. Local volumetric spotlights overlapping this screen tile (vehicle headlights, searchlights, spots).
    var s_bits = spot_mask;
    while (s_bits != 0u) {
        let i = countTrailingZeros(s_bits);
        s_bits &= s_bits - 1u;
        let base_x = i32(96u + i * 4u);
        let pr = textureLoad(light_data, vec2<i32>(base_x, 1), 0);
        let iv = textureLoad(light_data, vec2<i32>(base_x + 3, 1), 0);
        if (iv.y <= 0.001) {
            continue;
        }
        let to_p = world - pr.xyz;
        let d2 = dot(to_p, to_p);
        if (d2 >= pr.w * pr.w || d2 < 0.04) {
            continue;
        }
        let dc = textureLoad(light_data, vec2<i32>(base_x + 1, 1), 0);
        let inv_d = inverseSqrt(d2);
        let d = d2 * inv_d;
        let ldir = to_p * inv_d;
        let along = dot(ldir, dc.xyz);
        if (along <= dc.w) {
            continue;
        }
        let ci = textureLoad(light_data, vec2<i32>(base_x + 2, 1), 0);
        let cone = smoothstep(dc.w, max(iv.x, dc.w + 0.01), along);
        let q = d / pr.w;
        let win = 1.0 - q * q;
        let atten = ci.w * cone * win * win / (1.0 + 0.08 * d2);
        let phase = hg_phase(dot(view_dir, ldir), 0.68);
        let spot_sigma = max(base_sigma, 0.016) * iv.y;
        scatter += ci.rgb * (atten * spot_sigma * (0.22 + phase * 1.8));
        sigma += spot_sigma * cone * 0.10;
    }

    // 4. Subtle volumetric haze around tile-overlapping local point lights (capped at 4 per froxel for O(1) iGPU cost).
    if (p_in_tile > 0u) {
        let pmask = textureLoad(tile_lights, tile, 0, 0);
        let local_sigma = max(base_sigma, 0.006);
        var evaluated = 0u;
        for (var w = 0u; w < 4u; w = w + 1u) {
            var bits = pmask[w];
            let base = w * 32u;
            while (bits != 0u && evaluated < 4u) {
                let b = countTrailingZeros(bits);
                bits &= bits - 1u;
                let idx = base + b;
                let pr = textureLoad(light_data, vec2<i32>(i32(idx * 2u), 0), 0);
                let to_p = world - pr.xyz;
                let d2 = dot(to_p, to_p);
                let r2 = pr.w * pr.w;
                if (d2 >= r2 || r2 <= 1e-4) {
                    continue;
                }
                let ci = textureLoad(light_data, vec2<i32>(i32(idx * 2u + 1u), 0), 0);
                let q = d2 / r2;
                let win = 1.0 - q;
                let atten = ci.w * win * win / (1.0 + 10.0 * q);
                scatter += ci.rgb * (atten * local_sigma * 0.22);
                evaluated = evaluated + 1u;
            }
            if (evaluated >= 4u) {
                break;
            }
        }
    }

    textureStore(vol_out, coord, vec4<f32>(min(scatter, vec3<f32>(8.0)), min(sigma, 2.5)));
}

// 6-neighbor variance-clipped temporal accumulation (Frostbite / idTech 8 style).
@compute @workgroup_size(8, 8, 1)
fn cs_froxel_temporal(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= fp.dims.x || id.y >= fp.dims.y || id.z >= fp.dims.z) {
        return;
    }
    let coord = vec3<i32>(id);
    let curr = textureLoad(vol_in_a, coord, 0);
    if (fp.sun_color.w < 0.5 || fp.dims.w != 0u) {
        textureStore(vol_out, coord, curr);
        return;
    }

    let max_c = vec3<i32>(fp.dims.xyz) - 1;
    let n0 = textureLoad(vol_in_a, clamp(coord + vec3<i32>(-1, 0, 0), vec3<i32>(0), max_c), 0);
    let n1 = textureLoad(vol_in_a, clamp(coord + vec3<i32>(1, 0, 0), vec3<i32>(0), max_c), 0);
    let n2 = textureLoad(vol_in_a, clamp(coord + vec3<i32>(0, -1, 0), vec3<i32>(0), max_c), 0);
    let n3 = textureLoad(vol_in_a, clamp(coord + vec3<i32>(0, 1, 0), vec3<i32>(0), max_c), 0);
    let n4 = textureLoad(vol_in_a, clamp(coord + vec3<i32>(0, 0, -1), vec3<i32>(0), max_c), 0);
    let n5 = textureLoad(vol_in_a, clamp(coord + vec3<i32>(0, 0, 1), vec3<i32>(0), max_c), 0);

    let m1 = (curr + n0 + n1 + n2 + n3 + n4 + n5) * (1.0 / 7.0);
    let m2 = (curr * curr + n0 * n0 + n1 * n1 + n2 * n2 + n3 * n3 + n4 * n4 + n5 * n5) * (1.0 / 7.0);
    let sigma = sqrt(max(m2 - m1 * m1, vec4<f32>(0.0)));
    let box_lo = max(m1 - sigma * 1.25, vec4<f32>(0.0));
    let box_hi = m1 + sigma * 1.25;

    let uv = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(fp.dims.xy);
    let z = slice_depth(f32(id.z) + 0.5);
    let world = fp.eye.xyz + froxel_ray(uv) * z;
    let old_clip = fp.prev_view_proj * vec4<f32>(world, 1.0);
    if (old_clip.w <= fp.ray.w) {
        textureStore(vol_out, coord, curr);
        return;
    }
    let old_uv = vec2<f32>(old_clip.x / old_clip.w * 0.5 + 0.5, 0.5 - old_clip.y / old_clip.w * 0.5);
    let old_u = depth_to_slice_u(old_clip.w);
    if (any(old_uv < vec2<f32>(0.0)) || any(old_uv > vec2<f32>(1.0)) || old_u < 0.0 || old_u > 1.0) {
        textureStore(vol_out, coord, curr);
        return;
    }
    let prev = textureSampleLevel(vol_in_b, linear_sampler, vec3<f32>(old_uv, old_u), 0.0);
    let clamped = clamp(prev, box_lo, box_hi);
    textureStore(vol_out, coord, mix(clamped, curr, 0.14));
}

// Front-to-back analytical Beer-Lambert integration along each camera ray column.
@compute @workgroup_size(8, 8, 1)
fn cs_froxel_integrate(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= fp.dims.x || id.y >= fp.dims.y) {
        return;
    }
    let uv = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(fp.dims.xy);
    let ray_len = length(froxel_ray(uv));
    var accum_light = vec3<f32>(0.0);
    var accum_t = 1.0;
    var prev_z = fp.ray.w;

    for (var z = 0u; z < fp.dims.z; z = z + 1u) {
        let next_z = slice_depth(f32(z + 1u));
        let ds = max((next_z - prev_z) * ray_len, 0.01);
        prev_z = next_z;

        let val = textureLoad(vol_in_a, vec3<i32>(i32(id.x), i32(id.y), i32(z)), 0);
        let sigma = max(val.a, 0.0);
        let slice_t = exp(-sigma * ds);
        let int_scatter = (val.rgb - val.rgb * slice_t) / max(sigma, 1e-5);
        accum_light += accum_t * int_scatter;
        accum_t *= slice_t;
        textureStore(vol_out, vec3<i32>(i32(id.x), i32(id.y), i32(z)), vec4<f32>(accum_light, accum_t));
    }
}
