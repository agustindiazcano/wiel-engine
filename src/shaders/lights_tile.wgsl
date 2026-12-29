// 16x16 screen-space tile light culling for up to 128 point lights, 24 LTC area lights,
// and 16 spotlights. Writes a 2-layer Rgba32Uint bitmask texture (layer 0 = 128-bit point mask,
// layer 1 = [area_mask, spot_mask, point_count, 0]).

struct TileParams {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,  // w = 1 when half_depth is valid
    screen_size: vec4<f32>, // xy = drawn pixels, zw = half_depth pixels
    tiles: vec4<u32>,       // x = tile_cols, y = tile_rows
};

struct LocalLights {
    counts: vec4<u32>, // point, area, spot, srs_budget
    params: vec4<f32>, // froxel_near, froxel_far, fog_density, froxel_active
    tiles: vec4<u32>,  // tile_cols, tile_rows, froxel_w, froxel_h
    grid: vec4<u32>,   // froxel_d, has_tiles, has_area, has_spot
    extra: vec4<u32>,  // probe_count, smoke_count, flags, 0
};

@group(0) @binding(0) var<uniform> tp: TileParams;
@group(0) @binding(1) var<uniform> lights: LocalLights;
@group(0) @binding(2) var half_depth: texture_2d<f32>;
@group(0) @binding(3) var tile_out: texture_storage_2d_array<rgba32uint, write>;
@group(0) @binding(4) var light_data: texture_2d<f32>;

var<workgroup> wg_min_z: atomic<u32>;
var<workgroup> wg_max_z: atomic<u32>;
var<workgroup> wg_mask: array<atomic<u32>, 4>;
var<workgroup> wg_area: atomic<u32>;
var<workgroup> wg_spot: atomic<u32>;

fn unproject_ray(ndc_xy: vec2<f32>, eye: vec3<f32>) -> vec3<f32> {
    let p = tp.inv_view_proj * vec4<f32>(ndc_xy, 0.5, 1.0);
    return normalize(p.xyz / p.w - eye);
}

fn plane_normal(a: vec3<f32>, b: vec3<f32>, inside: vec3<f32>) -> vec3<f32> {
    var n = normalize(cross(a, b));
    if (dot(n, inside) < 0.0) {
        n = -n;
    }
    return n;
}

fn sphere_in_tile(
    center: vec3<f32>,
    radius: f32,
    eye: vec3<f32>,
    fwd: vec3<f32>,
    n_l: vec3<f32>,
    n_r: vec3<f32>,
    n_t: vec3<f32>,
    n_b: vec3<f32>,
    min_z: f32,
    max_z: f32,
) -> bool {
    if (radius <= 0.0) {
        return false;
    }
    let rel = center - eye;
    let z = dot(rel, fwd);
    if (z + radius < min_z || z - radius > max_z) {
        return false;
    }
    return dot(rel, n_l) >= -radius
        && dot(rel, n_r) >= -radius
        && dot(rel, n_t) >= -radius
        && dot(rel, n_b) >= -radius;
}

@compute @workgroup_size(8, 8, 1)
fn cs_tile_cull(
    @builtin(workgroup_id) wg_id: vec3<u32>,
    @builtin(local_invocation_id) lid: vec3<u32>,
    @builtin(local_invocation_index) tid: u32,
) {
    let tile = wg_id.xy;
    if (tile.x >= tp.tiles.x || tile.y >= tp.tiles.y) {
        return;
    }

    if (tid == 0u) {
        atomicStore(&wg_min_z, bitcast<u32>(1e9));
        atomicStore(&wg_max_z, bitcast<u32>(0.0));
        atomicStore(&wg_mask[0], 0u);
        atomicStore(&wg_mask[1], 0u);
        atomicStore(&wg_mask[2], 0u);
        atomicStore(&wg_mask[3], 0u);
        atomicStore(&wg_area, 0u);
        atomicStore(&wg_spot, 0u);
    }
    workgroupBarrier();

    // Each 16x16 full-res tile covers 8x8 half-res depth texels (one per thread).
    if (tp.camera_pos.w > 0.5) {
        let half_max = vec2<i32>(tp.screen_size.zw) - 1;
        let hp = clamp(vec2<i32>(tile * 8u + lid.xy), vec2<i32>(0), half_max);
        let z = textureLoad(half_depth, hp, 0).r;
        if (z > 0.01 && z < 10000.0) {
            let bits = bitcast<u32>(z);
            atomicMin(&wg_min_z, bits);
            atomicMax(&wg_max_z, bits);
        }
    }
    workgroupBarrier();

    var min_z = 0.05;
    var max_z = 500.0;
    if (tp.camera_pos.w > 0.5) {
        let lo = bitcast<f32>(atomicLoad(&wg_min_z));
        let hi = bitcast<f32>(atomicLoad(&wg_max_z));
        if (hi >= lo) {
            min_z = max(lo - 0.5, 0.05);
            max_z = hi + 0.5;
        }
    }

    // Build 4 inward-facing frustum planes for this 16x16 tile.
    let eye = tp.camera_pos.xyz;
    let inv_sz = 1.0 / tp.screen_size.xy;
    let uv0 = vec2<f32>(tile * 16u) * inv_sz;
    let uv1 = min(vec2<f32>((tile + 1u) * 16u) * inv_sz, vec2<f32>(1.0));
    let nx0 = uv0.x * 2.0 - 1.0;
    let nx1 = uv1.x * 2.0 - 1.0;
    let ny0 = 1.0 - uv0.y * 2.0; // top
    let ny1 = 1.0 - uv1.y * 2.0; // bottom

    let c00 = unproject_ray(vec2<f32>(nx0, ny0), eye);
    let c10 = unproject_ray(vec2<f32>(nx1, ny0), eye);
    let c01 = unproject_ray(vec2<f32>(nx0, ny1), eye);
    let c11 = unproject_ray(vec2<f32>(nx1, ny1), eye);
    let mid = normalize(c00 + c10 + c01 + c11);
    let fwd = normalize(vec3<f32>(tp.view_proj[0].w, tp.view_proj[1].w, tp.view_proj[2].w));

    let n_l = plane_normal(c00, c01, mid);
    let n_r = plane_normal(c10, c11, mid);
    let n_t = plane_normal(c00, c10, mid);
    let n_b = plane_normal(c01, c11, mid);

    // 64 threads test 2 point lights each -> 128 point lights total.
    let p_count = lights.counts.x;
    for (var pass_i = 0u; pass_i < 2u; pass_i = pass_i + 1u) {
        let idx = tid + pass_i * 64u;
        if (idx < p_count) {
            let pr = textureLoad(light_data, vec2<i32>(i32(idx * 2u), 0), 0);
            if (sphere_in_tile(pr.xyz, pr.w, eye, fwd, n_l, n_r, n_t, n_b, min_z, max_z)) {
                atomicOr(&wg_mask[idx >> 5u], 1u << (idx & 31u));
            }
        }
    }

    // Threads 0..24 test LTC area lights; threads 32..48 test spotlights (0.05..max_z so mid-air beams stay visible).
    if (tid < lights.counts.y && tid < 24u) {
        let c = textureLoad(light_data, vec2<i32>(i32(tid * 4u), 1), 0).xyz;
        let r = textureLoad(light_data, vec2<i32>(i32(tid * 4u + 2u), 1), 0).w;
        if (sphere_in_tile(c, r, eye, fwd, n_l, n_r, n_t, n_b, min_z, max_z)) {
            atomicOr(&wg_area, 1u << tid);
        }
    }
    if (tid >= 32u && tid < 48u) {
        let s_idx = tid - 32u;
        if (s_idx < lights.counts.z) {
            let base_x = i32(96u + s_idx * 4u);
            let pr = textureLoad(light_data, vec2<i32>(base_x, 1), 0);
            let dir = textureLoad(light_data, vec2<i32>(base_x + 1, 1), 0).xyz;
            // Conservative bounding sphere around the spotlight cone; keep near bound at 0.05 for mid-air froxel beams.
            let center = pr.xyz + dir * (pr.w * 0.5);
            let rad = pr.w * 0.62;
            if (sphere_in_tile(center, rad, eye, fwd, n_l, n_r, n_t, n_b, 0.05, max_z)) {
                atomicOr(&wg_spot, 1u << s_idx);
            }
        }
    }

    workgroupBarrier();

    if (tid == 0u) {
        let m0 = atomicLoad(&wg_mask[0]);
        let m1 = atomicLoad(&wg_mask[1]);
        let m2 = atomicLoad(&wg_mask[2]);
        let m3 = atomicLoad(&wg_mask[3]);
        let p_in_tile = countOneBits(m0) + countOneBits(m1) + countOneBits(m2) + countOneBits(m3);
        textureStore(tile_out, vec2<i32>(tile), 0, vec4<u32>(m0, m1, m2, m3));
        textureStore(tile_out, vec2<i32>(tile), 1, vec4<u32>(atomicLoad(&wg_area), atomicLoad(&wg_spot), p_in_tile, 0u));
    }
}
