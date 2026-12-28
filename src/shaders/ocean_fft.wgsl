// 3-Cascade GPU JONSWAP/TMA FFT Ocean Simulation (64x64 per cascade, workgroup shared-memory radix-2 IFFT).
// Pass 1 (`cs_ocean_h_row`): evolves H0(k) in time (dispersion omega = sqrt(g*k*tanh(k*h))) and runs horizontal IFFT for 4 channels.
// Pass 2 (`cs_ocean_col`): runs vertical IFFT, builds 3D choppy displacement, surface slopes, Jacobian det(J) folding whitecaps with temporal persistence.

struct OceanUniform {
    // x = time, y = choppiness, z = water_depth, w = dt_decay
    params: vec4<f32>,
    // xyz = cascade patch sizes in meters (L0, L1, L2), w = foam_scale
    patch_sizes: vec4<f32>,
    // x = caustic_strength, y = wind_speed, z = wind_dir, w = active (1.0)
    extra: vec4<f32>,
};

// Initial spectrum per wavevector k: xy = H0(k), zw = H0*(-k)
@group(0) @binding(0) var<uniform> ocean: OceanUniform;
@group(0) @binding(1) var h0_tex: texture_2d_array<f32>;
@group(0) @binding(2) var inter_out: texture_storage_2d_array<rgba16float, write>;
// Pass 2 bindings (separate bind group layout -> zero storage/sampled aliasing):
@group(0) @binding(3) var inter_in: texture_2d_array<f32>;
@group(0) @binding(4) var prev_disp: texture_2d_array<f32>;
@group(0) @binding(5) var disp_out: texture_storage_2d_array<rgba16float, write>;
@group(0) @binding(6) var grad_out: texture_storage_2d_array<rgba16float, write>;

const N: u32 = 64u;
const LOG_N: u32 = 6u;
const PI: f32 = 3.14159265359;
const TAU: f32 = 6.28318530718;
const GRAVITY: f32 = 9.81;

var<workgroup> sm_a: array<vec4<f32>, 64>; // two complex channels packed: xy = ch0, zw = ch1
var<workgroup> sm_b: array<vec4<f32>, 64>; // two complex channels packed: xy = ch2, zw = ch3

fn cmul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

fn bit_reverse_6(x: u32) -> u32 {
    var r = 0u;
    r |= ((x >> 0u) & 1u) << 5u;
    r |= ((x >> 1u) & 1u) << 4u;
    r |= ((x >> 2u) & 1u) << 3u;
    r |= ((x >> 3u) & 1u) << 2u;
    r |= ((x >> 4u) & 1u) << 1u;
    r |= ((x >> 5u) & 1u) << 0u;
    return r;
}

fn patch_len(cascade: u32) -> f32 {
    if (cascade == 0u) { return ocean.patch_sizes.x; }
    if (cascade == 1u) { return ocean.patch_sizes.y; }
    return ocean.patch_sizes.z;
}

// In-place radix-2 IFFT over 64 complex elements in sm_a and sm_b.
fn ifft_64(tid: u32) {
    // Bit-reversal permutation via register read before barrier.
    let rev = bit_reverse_6(tid);
    let va = sm_a[rev];
    let vb = sm_b[rev];
    workgroupBarrier();
    sm_a[tid] = va;
    sm_b[tid] = vb;
    workgroupBarrier();

    for (var stage = 0u; stage < LOG_N; stage = stage + 1u) {
        let half_m = 1u << stage;
        let m = half_m << 1u;
        let k = tid & (half_m - 1u);
        let group = (tid >> stage) * m;
        let i0 = group + k;
        let i1 = i0 + half_m;

        // Only lower half of each butterfly pair computes, or every thread computes its own half:
        // Having every thread compute its own index avoids branch divergence.
        let is_hi = (tid & half_m) != 0u;
        let base = tid & (~(m - 1u));
        let j = tid & (half_m - 1u);
        let idx0 = base + j;
        let idx1 = idx0 + half_m;

        let angle = TAU * f32(j) / f32(m);
        let tw = vec2<f32>(cos(angle), sin(angle));

        let a0 = sm_a[idx0];
        let a1 = sm_a[idx1];
        let b0 = sm_b[idx0];
        let b1 = sm_b[idx1];

        let ta0 = cmul(a1.xy, tw);
        let ta1 = cmul(a1.zw, tw);
        let tb0 = cmul(b1.xy, tw);
        let tb1 = cmul(b1.zw, tw);

        var out_a: vec4<f32>;
        var out_b: vec4<f32>;
        if (!is_hi) {
            out_a = vec4<f32>(a0.xy + ta0, a0.zw + ta1);
            out_b = vec4<f32>(b0.xy + tb0, b0.zw + tb1);
        } else {
            out_a = vec4<f32>(a0.xy - ta0, a0.zw - ta1);
            out_b = vec4<f32>(b0.xy - tb0, b0.zw - tb1);
        }
        // Silence unused helper locals.
        let _u = i0 + i1;
        workgroupBarrier();
        sm_a[tid] = out_a;
        sm_b[tid] = out_b;
        workgroupBarrier();
    }
}

// Pass 1: evolve spectrum H(k, t) with finite-depth TMA dispersion and run horizontal IFFT.
// Dispatched as (1, 64, 3) with workgroup_size(64, 1, 1).
@compute @workgroup_size(64, 1, 1)
fn cs_ocean_rows(
    @builtin(local_invocation_id) lid: vec3<u32>,
    @builtin(workgroup_id) wid: vec3<u32>,
) {
    let x = lid.x;
    let y = wid.y;
    let c = wid.z;

    let l_patch = patch_len(c);
    let nx = f32(i32(x) - i32(N / 2u));
    let nz = f32(i32(y) - i32(N / 2u));
    let k_vec = vec2<f32>(nx, nz) * (TAU / l_patch);
    let k_len = length(k_vec);

    let h0 = textureLoad(h0_tex, vec2<i32>(i32(x), i32(y)), i32(c), 0);
    // Finite-depth dispersion relation: omega(k) = sqrt(g * k * tanh(k * depth)).
    let kh = clamp(k_len * ocean.params.z, 0.001, 20.0);
    let omega = sqrt(GRAVITY * k_len * tanh(kh));
    let phase = omega * ocean.params.x;
    let exp_pos = vec2<f32>(cos(phase), sin(phase));
    let exp_neg = vec2<f32>(exp_pos.x, -exp_pos.y);

    // H(k, t) = H0(k) * e^(i*w*t) + H0*(-k) * e^(-i*w*t)
    let h = cmul(h0.xy, exp_pos) + cmul(h0.zw, exp_neg);
    let inv_k = select(0.0, 1.0 / k_len, k_len > 1e-5);
    let k_norm = k_vec * inv_k;

    // -i * k_norm * H = (k_norm * H.y, -k_norm * H.x) for horizontal choppy displacement (dx, dz).
    let ih = vec2<f32>(-h.y, h.x); // i * H
    let dx = vec2<f32>(h.y, -h.x) * k_norm.x;
    let dz = vec2<f32>(h.y, -h.x) * k_norm.y;
    // Pack slope_x = i * kx * H, slope_z = i * kz * H into ch2/ch3 via complex Trick or separate Jacobian:
    // We pack:
    // sm_a.xy = H (dy)
    // sm_a.zw = dx (real) + i * dz (imag) -> WAIT: both dx and dz are real in spatial domain!
    // By conjugate symmetry of H(k,t), real(IFFT(A + i*B)) = ifft(A) and imag(IFFT(A + i*B)) = ifft(B)!
    // That packs TWO real spatial fields per complex IFFT channel (8 real fields in 4 complex channels)!
    // ch0 = H (dy_real) + i * (kx * ih) -> WAIT: kx * ih is i * kx * H = slope_x!
    // Check: ifft(H) is real (dy), ifft(i * kx * H) is real (slope_x), so ifft(H + i * (i * kx * H)) = dy + i * slope_x!
    let ch0 = h + vec2<f32>(-ih.y, ih.x) * k_vec.x;           // real = dy, imag = slope_x
    let ch1 = dx + vec2<f32>(-dz.y, dz.x);                    // real = dx, imag = dz
    // ch2: real = slope_z = ifft(i * kz * H), imag = d(dx)/dx = ifft(i * kx * dx) = ifft(kx * k_norm.x * H)
    let sx_z = ih * k_vec.y;
    let jxx = h * (k_vec.x * k_norm.x);
    let ch2 = sx_z + vec2<f32>(-jxx.y, jxx.x);                // real = slope_z, imag = d(dx)/dx
    // ch3: real = d(dz)/dz = ifft(kz * k_norm.y * H), imag = d(dx)/dz = ifft(kz * k_norm.x * H)
    let jzz = h * (k_vec.y * k_norm.y);
    let jxz = h * (k_vec.y * k_norm.x);
    let ch3 = jzz + vec2<f32>(-jxz.y, jxz.x);                 // real = d(dz)/dz, imag = d(dx)/dz

    sm_a[x] = vec4<f32>(ch0, ch1);
    sm_b[x] = vec4<f32>(ch2, ch3);
    workgroupBarrier();

    ifft_64(x);

    let layer_base = i32(c * 2u);
    textureStore(inter_out, vec2<i32>(i32(x), i32(y)), layer_base, sm_a[x]);
    textureStore(inter_out, vec2<i32>(i32(x), i32(y)), layer_base + 1, sm_b[x]);
}

// Pass 2: vertical IFFT, sign flip for centered k-grid, Jacobian folding foam with temporal washout.
// Dispatched as (64, 1, 3) with workgroup_size(1, 64, 1).
@compute @workgroup_size(1, 64, 1)
fn cs_ocean_cols(
    @builtin(local_invocation_id) lid: vec3<u32>,
    @builtin(workgroup_id) wid: vec3<u32>,
) {
    let x = wid.x;
    let y = lid.y;
    let c = wid.z;
    let layer_base = i32(c * 2u);

    sm_a[y] = textureLoad(inter_in, vec2<i32>(i32(x), i32(y)), layer_base, 0);
    sm_b[y] = textureLoad(inter_in, vec2<i32>(i32(x), i32(y)), layer_base + 1, 0);
    workgroupBarrier();

    ifft_64(y);

    // Centered k-grid (-N/2..N/2) introduces (-1)^(x+y) sign alternation in spatial domain.
    let sign_flip = select(1.0, -1.0, ((x + y) & 1u) != 0u);
    let norm = sign_flip / f32(N * N);
    let a = sm_a[y] * norm;
    let b = sm_b[y] * norm;

    let dy = a.x;
    let slope_x = a.y;
    let chop = ocean.params.y;
    let dx = a.z * chop;
    let dz = a.w * chop;
    let slope_z = b.x;
    let jxx = 1.0 + chop * b.y;
    let jzz = 1.0 + chop * b.z;
    let jxz = chop * b.w;

    // Folding Jacobian determinant: det(J) < 0 indicates wave crest overturning -> whitecaps!
    let det_j = jxx * jzz - jxz * jxz;
    let fold_foam = clamp((0.68 - det_j) * 1.65 * ocean.patch_sizes.w, 0.0, 1.5);
    let prev = textureLoad(prev_disp, vec2<i32>(i32(x), i32(y)), i32(c), 0).a;
    let persist = max(prev * ocean.params.w, fold_foam);

    textureStore(disp_out, vec2<i32>(i32(x), i32(y)), i32(c), vec4<f32>(dx, dy, dz, clamp(persist, 0.0, 1.0)));
    textureStore(grad_out, vec2<i32>(i32(x), i32(y)), i32(c), vec4<f32>(slope_x, slope_z, det_j, clamp(dy * 0.5 + 0.5, 0.0, 1.0)));
}
