//! High-scale living-unit 2D separation, soft crowd dispersion, and pack-neighbor counting over a
//! 64x64 CSR spatial grid. Supports both classic linear separation and Inverse-Archimedes
//! spherical-cap volumetric overlap pressure, with C17 SIMD dispatch and pure-Rust fallback.

#[cfg(all(feature = "c-kernels", not(target_arch = "wasm32")))]
use crate::ffi::{self, Isa};

const CROWD_GRID: usize = 128;
const CROWD_CELLS: usize = CROWD_GRID * CROWD_GRID;

/// Repulsion law used when two units overlap (`d < r_i + r_j`).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum CrowdMode {
    /// Classic linear separation: `((min_d - d) / min_d) * (stiffness / d)`.
    #[default]
    Linear = 0,
    /// Inverse-Archimedes volumetric pressure: `stiffness * V_cap(h, r_eff) / d`, where
    /// `V_cap = h^2 * (3 * r_eff - h) / (4 * r_eff^3)` gives C1-smooth soft-to-hard repulsion.
    InverseArchimedes = 1,
}

/// Parameters for one crowd separation sweep.
#[derive(Copy, Clone, Debug)]
pub struct CrowdParams {
    pub mode: CrowdMode,
    pub crowd_radius: f32,
    pub pack_radius: f32,
    pub height_limit: f32,
    pub stiffness: f32,
}

impl Default for CrowdParams {
    fn default() -> Self {
        Self {
            mode: CrowdMode::Linear,
            crowd_radius: 2.6,
            pack_radius: 5.0,
            height_limit: 1.75,
            stiffness: 4.5,
        }
    }
}

/// Pre-allocated zero-alloc scratch buffers for `crowd_sep`.
pub struct CrowdScratch {
    pub(crate) cell_of: Vec<u32>,
    pub(crate) cells: Vec<u32>,
    pub(crate) sorted_id: Vec<u32>,
    pub(crate) sx: Vec<f32>,
    pub(crate) sz: Vec<f32>,
    pub(crate) slift: Vec<f32>,
    pub(crate) sr: Vec<f32>,
    pub(crate) sactive: Vec<f32>,
}

impl CrowdScratch {
    pub fn with_capacity(capacity: usize) -> Self {
        let cap = capacity + 8;
        Self {
            cell_of: vec![0; cap],
            cells: vec![0; CROWD_CELLS + 1],
            sorted_id: vec![0; cap],
            sx: vec![0.0; cap],
            sz: vec![0.0; cap],
            slift: vec![0.0; cap],
            sr: vec![0.0; cap],
            sactive: vec![0.0; cap],
        }
    }

    pub fn ensure(&mut self, n: usize) {
        let need = n + 8;
        if self.sx.len() < need {
            self.cell_of.resize(need, 0);
            self.sorted_id.resize(need, 0);
            self.sx.resize(need, 0.0);
            self.sz.resize(need, 0.0);
            self.slift.resize(need, 0.0);
            self.sr.resize(need, 0.0);
            self.sactive.resize(need, 0.0);
        }
    }
}

/// Outputs filled by `crowd_sep` (one entry per unit).
pub struct CrowdOut<'a> {
    pub sep_x: &'a mut [f32],
    pub sep_z: &'a mut [f32],
    pub crowd_x: &'a mut [f32],
    pub crowd_z: &'a mut [f32],
    pub pack_near: &'a mut [u32],
}

/// Pure-Rust reference implementation (also used when `c-kernels` is off or on `wasm32`).
#[allow(clippy::too_many_arguments)]
pub fn crowd_sep_rust(
    params: &CrowdParams,
    pos_x: &[f32],
    pos_z: &[f32],
    lift: &[f32],
    radius: &[f32],
    active: &[u8],
    out: &mut CrowdOut<'_>,
    scratch: &mut CrowdScratch,
) {
    let n = pos_x.len();
    if n == 0 {
        return;
    }
    scratch.ensure(n);
    let mut max_r = 0.3_f32;
    for &r in radius {
        max_r = max_r.max(r);
    }
    let mut search_r = 2.2 * max_r;
    if params.crowd_radius > search_r {
        search_r = params.crowd_radius;
    }
    if params.pack_radius > search_r {
        search_r = params.pack_radius;
    }
    let inv_cell = 1.0 / search_r.max(0.9);

    scratch.cells.fill(0);
    for i in 0..n {
        let cx = (pos_x[i] * inv_cell).floor() as i32 as usize & (CROWD_GRID - 1);
        let cz = (pos_z[i] * inv_cell).floor() as i32 as usize & (CROWD_GRID - 1);
        let cell = cz * CROWD_GRID + cx;
        scratch.cell_of[i] = cell as u32;
        scratch.cells[cell] += 1;
    }
    let mut sum = 0u32;
    for c in &mut scratch.cells {
        sum += *c;
        *c = sum;
    }
    for i in (0..n).rev() {
        let cell = scratch.cell_of[i] as usize;
        scratch.cells[cell] -= 1;
        let k = scratch.cells[cell] as usize;
        scratch.sx[k] = pos_x[i];
        scratch.sz[k] = pos_z[i];
        scratch.slift[k] = lift[i];
        scratch.sr[k] = radius[i];
        scratch.sactive[k] = if active[i] != 0 { 1.0 } else { 0.0 };
        scratch.sorted_id[k] = i as u32;
    }

    let h_lim = if params.height_limit > 0.0 { params.height_limit } else { 1.75 };
    let crowd_r2 = params.crowd_radius * params.crowd_radius;
    let pack_r2 = params.pack_radius * params.pack_radius;
    let stiff = if params.stiffness > 0.0 { params.stiffness } else { 4.5 };

    for i in 0..n {
        if active[i] == 0 {
            out.sep_x[i] = 0.0;
            out.sep_z[i] = 0.0;
            out.crowd_x[i] = 0.0;
            out.crowd_z[i] = 0.0;
            out.pack_near[i] = 0;
            continue;
        }
        let (px, pz, li, ri) = (pos_x[i], pos_z[i], lift[i], radius[i]);
        let gx = (px * inv_cell).floor() as i32;
        let gz = (pz * inv_cell).floor() as i32;
        let (mut sx, mut sz, mut cx_sum, mut cz_sum, mut pack) = (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0u32);

        for dz in -1..=1 {
            let row = ((gz + dz) as usize & (CROWD_GRID - 1)) * CROWD_GRID;
            for dx_c in -1..=1 {
                let col = (gx + dx_c) as usize & (CROWD_GRID - 1);
                let from = scratch.cells[row + col] as usize;
                let to = scratch.cells[row + col + 1] as usize;
                for k in from..to {
                    if scratch.sactive[k] <= 0.0 {
                        continue;
                    }
                    if (li - scratch.slift[k]).abs() >= h_lim {
                        continue;
                    }
                    let dx = px - scratch.sx[k];
                    let dzv = pz - scratch.sz[k];
                    let d2 = dx * dx + dzv * dzv;
                    if d2 <= 1e-6 {
                        continue;
                    }
                    let min_d = ri + scratch.sr[k];
                    let min_d2 = min_d * min_d;
                    let d = d2.sqrt();
                    let inv_d = 1.0 / d;
                    if d2 < min_d2 {
                        let factor = match params.mode {
                            CrowdMode::Linear => ((min_d - d) / min_d.max(1e-6)) * (stiff * inv_d),
                            CrowdMode::InverseArchimedes => {
                                let h = (min_d - d).max(0.0);
                                let re = 0.5 * min_d;
                                let re3 = (4.0 * re * re * re).max(1e-6);
                                let v_cap = h * h * (3.0 * re - h).max(0.0) / re3;
                                stiff * v_cap * inv_d
                            }
                        };
                        sx += dx * factor;
                        sz += dzv * factor;
                    } else if d2 < crowd_r2 {
                        cx_sum += dx * inv_d;
                        cz_sum += dzv * inv_d;
                    }
                    if d2 < pack_r2 {
                        pack += 1;
                    }
                }
            }
        }
        out.sep_x[i] = sx;
        out.sep_z[i] = sz;
        out.crowd_x[i] = cx_sum;
        out.crowd_z[i] = cz_sum;
        out.pack_near[i] = pack;
    }
}

/// Runs crowd separation in parallel across `threads` (bit-for-bit identical to 1 thread).
#[allow(clippy::too_many_arguments)]
pub fn crowd_sep_parallel(
    threads: usize,
    params: &CrowdParams,
    pos_x: &[f32],
    pos_z: &[f32],
    lift: &[f32],
    radius: &[f32],
    active: &[u8],
    out: &mut CrowdOut<'_>,
    scratch: &mut CrowdScratch,
) {
    #[cfg(all(feature = "c-kernels", not(target_arch = "wasm32")))]
    {
        let n = pos_x.len();
        if n == 0 {
            return;
        }
        scratch.ensure(n);
        ffi::crowd_sep_parallel_raw(
            ffi::best_isa(),
            threads,
            params,
            pos_x,
            pos_z,
            lift,
            radius,
            active,
            out,
            scratch,
        );
        return;
    }
    #[cfg(not(all(feature = "c-kernels", not(target_arch = "wasm32"))))]
    {
        let _ = threads;
        crowd_sep_rust(params, pos_x, pos_z, lift, radius, active, out, scratch);
    }
}

/// Runs crowd separation using C17 SIMD when available, or pure Rust otherwise.
#[allow(clippy::too_many_arguments)]
pub fn crowd_sep(
    params: &CrowdParams,
    pos_x: &[f32],
    pos_z: &[f32],
    lift: &[f32],
    radius: &[f32],
    active: &[u8],
    out: &mut CrowdOut<'_>,
    scratch: &mut CrowdScratch,
) {
    #[cfg(all(feature = "c-kernels", not(target_arch = "wasm32")))]
    {
        crowd_sep_isa(ffi::best_isa(), params, pos_x, pos_z, lift, radius, active, out, scratch);
        return;
    }
    #[cfg(not(all(feature = "c-kernels", not(target_arch = "wasm32"))))]
    crowd_sep_rust(params, pos_x, pos_z, lift, radius, active, out, scratch);
}

#[cfg(all(feature = "c-kernels", not(target_arch = "wasm32")))]
#[allow(clippy::too_many_arguments)]
pub fn crowd_sep_isa(
    isa: Isa,
    params: &CrowdParams,
    pos_x: &[f32],
    pos_z: &[f32],
    lift: &[f32],
    radius: &[f32],
    active: &[u8],
    out: &mut CrowdOut<'_>,
    scratch: &mut CrowdScratch,
) {
    let n = pos_x.len();
    assert_eq!(pos_z.len(), n);
    assert_eq!(lift.len(), n);
    assert_eq!(radius.len(), n);
    assert_eq!(active.len(), n);
    assert_eq!(out.sep_x.len(), n);
    assert_eq!(out.sep_z.len(), n);
    assert_eq!(out.crowd_x.len(), n);
    assert_eq!(out.crowd_z.len(), n);
    assert_eq!(out.pack_near.len(), n);
    if n == 0 {
        return;
    }
    scratch.ensure(n);
    ffi::crowd_sep_raw(isa, params, pos_x, pos_z, lift, radius, active, out, scratch);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_horde(n: usize) -> (Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>, Vec<u8>) {
        let mut px = Vec::with_capacity(n);
        let mut pz = Vec::with_capacity(n);
        let mut lift = vec![0.0_f32; n];
        let mut rad = vec![0.42_f32; n];
        let active = vec![1u8; n];
        for k in 0..n {
            // Vogel spiral (Author Technique 11) dense enough to cause real unit collisions.
            let angle = k as f32 * 2.399_963_2;
            let r = (k as f32).sqrt() * 0.62;
            px.push(angle.cos() * r);
            pz.push(angle.sin() * r);
            if k % 11 == 0 {
                rad[k] = 0.65;
            }
            if k % 29 == 0 {
                lift[k] = 0.1;
            }
        }
        (px, pz, lift, rad, active)
    }

    #[test]
    fn crowd_c17_matches_rust_both_modes() {
        let (px, pz, lift, rad, active) = make_horde(320);
        for mode in [CrowdMode::Linear, CrowdMode::InverseArchimedes] {
            let params = CrowdParams { mode, ..CrowdParams::default() };
            let mut s_r = CrowdScratch::with_capacity(px.len());
            let (mut rsx, mut rsz, mut rcx, mut rcz, mut rpk) =
                (vec![0.0; px.len()], vec![0.0; px.len()], vec![0.0; px.len()], vec![0.0; px.len()], vec![0u32; px.len()]);
            crowd_sep_rust(
                &params,
                &px,
                &pz,
                &lift,
                &rad,
                &active,
                &mut CrowdOut { sep_x: &mut rsx, sep_z: &mut rsz, crowd_x: &mut rcx, crowd_z: &mut rcz, pack_near: &mut rpk },
                &mut s_r,
            );

            #[cfg(all(feature = "c-kernels", not(target_arch = "wasm32")))]
            for isa in [Isa::Scalar, Isa::Sse2, Isa::Avx2] {
                let mut s_c = CrowdScratch::with_capacity(px.len());
                let (mut csx, mut csz, mut ccx, mut ccz, mut cpk) =
                    (vec![0.0; px.len()], vec![0.0; px.len()], vec![0.0; px.len()], vec![0.0; px.len()], vec![0u32; px.len()]);
                crowd_sep_isa(
                    isa,
                    &params,
                    &px,
                    &pz,
                    &lift,
                    &rad,
                    &active,
                    &mut CrowdOut { sep_x: &mut csx, sep_z: &mut csz, crowd_x: &mut ccx, crowd_z: &mut ccz, pack_near: &mut cpk },
                    &mut s_c,
                );
                for i in 0..px.len() {
                    assert!((rsx[i] - csx[i]).abs() < 1e-3, "{mode:?} {isa:?} sep_x[{i}]: {} vs {}", rsx[i], csx[i]);
                    assert!((rsz[i] - csz[i]).abs() < 1e-3, "{mode:?} {isa:?} sep_z[{i}]: {} vs {}", rsz[i], csz[i]);
                    assert!((rcx[i] - ccx[i]).abs() < 1e-3, "{mode:?} {isa:?} crowd_x[{i}]: {} vs {}", rcx[i], ccx[i]);
                    assert!((rcz[i] - ccz[i]).abs() < 1e-3, "{mode:?} {isa:?} crowd_z[{i}]: {} vs {}", rcz[i], ccz[i]);
                    assert_eq!(rpk[i], cpk[i], "{mode:?} {isa:?} pack[{i}]");
                }
            }
        }
    }

    #[test]
    fn crowd_parallel_matches_single_thread_bit_for_bit() {
        let (px, pz, lift, rad, active) = make_horde(1024);
        let params = CrowdParams { mode: CrowdMode::InverseArchimedes, crowd_radius: 0.0, pack_radius: 0.0, ..CrowdParams::default() };
        let mut s1 = CrowdScratch::with_capacity(px.len());
        let (mut sx1, mut sz1, mut cx1, mut cz1, mut pk1) =
            (vec![0.0; px.len()], vec![0.0; px.len()], vec![0.0; px.len()], vec![0.0; px.len()], vec![0u32; px.len()]);
        crowd_sep(
            &params, &px, &pz, &lift, &rad, &active,
            &mut CrowdOut { sep_x: &mut sx1, sep_z: &mut sz1, crowd_x: &mut cx1, crowd_z: &mut cz1, pack_near: &mut pk1 },
            &mut s1,
        );
        let mut s4 = CrowdScratch::with_capacity(px.len());
        let (mut sx4, mut sz4, mut cx4, mut cz4, mut pk4) =
            (vec![0.0; px.len()], vec![0.0; px.len()], vec![0.0; px.len()], vec![0.0; px.len()], vec![0u32; px.len()]);
        crowd_sep_parallel(
            4, &params, &px, &pz, &lift, &rad, &active,
            &mut CrowdOut { sep_x: &mut sx4, sep_z: &mut sz4, crowd_x: &mut cx4, crowd_z: &mut cz4, pack_near: &mut pk4 },
            &mut s4,
        );
        assert_eq!(sx1, sx4);
        assert_eq!(sz1, sz4);
        assert_eq!(pk1, pk4);
    }

    /// Benchmark living-unit collisions at 100 / 500 / 1000 / 5000 / 10000 (1T vs MT):
    /// `cargo test -p wiel_physics --release crowd_sep_bench -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn crowd_sep_bench() {
        let threads = crate::default_threads();
        let configs = [
            ("PURE COLLISION fine-grid (Linear)", CrowdParams { mode: CrowdMode::Linear, crowd_radius: 0.0, pack_radius: 0.0, ..CrowdParams::default() }),
            ("PURE COLLISION fine-grid (InverseArchimedes)", CrowdParams { mode: CrowdMode::InverseArchimedes, crowd_radius: 0.0, pack_radius: 0.0, ..CrowdParams::default() }),
            ("FULL TACTICAL 5m-pack (InverseArchimedes)", CrowdParams { mode: CrowdMode::InverseArchimedes, ..CrowdParams::default() }),
        ];
        for (label, params) in configs {
            println!("=== CROWD: {label} (threads={threads}) ===");
            for n in [100usize, 500, 1000, 5000, 10_000] {
                let (px, pz, lift, rad, active) = make_horde(n);
                let mut s_r = CrowdScratch::with_capacity(n);
                let (mut rsx, mut rsz, mut rcx, mut rcz, mut rpk) =
                    (vec![0.0; n], vec![0.0; n], vec![0.0; n], vec![0.0; n], vec![0u32; n]);
                let mut s_c = CrowdScratch::with_capacity(n);
                let (mut csx, mut csz, mut ccx, mut ccz, mut cpk) =
                    (vec![0.0; n], vec![0.0; n], vec![0.0; n], vec![0.0; n], vec![0u32; n]);
                let mut s_m = CrowdScratch::with_capacity(n);
                let (mut msx, mut msz, mut mcx, mut mcz, mut mpk) =
                    (vec![0.0; n], vec![0.0; n], vec![0.0; n], vec![0.0; n], vec![0u32; n]);

                let iters = if n >= 5000 { 40 } else { 100 };
                let (mut ms_r, mut ms_c, mut ms_m) = (Vec::with_capacity(iters), Vec::with_capacity(iters), Vec::with_capacity(iters));
                for _ in 0..iters {
                    let t = std::time::Instant::now();
                    crowd_sep_rust(
                        &params, &px, &pz, &lift, &rad, &active,
                        &mut CrowdOut { sep_x: &mut rsx, sep_z: &mut rsz, crowd_x: &mut rcx, crowd_z: &mut rcz, pack_near: &mut rpk },
                        &mut s_r,
                    );
                    ms_r.push(t.elapsed().as_secs_f64() * 1e3);

                    let t = std::time::Instant::now();
                    crowd_sep(
                        &params, &px, &pz, &lift, &rad, &active,
                        &mut CrowdOut { sep_x: &mut csx, sep_z: &mut csz, crowd_x: &mut ccx, crowd_z: &mut ccz, pack_near: &mut cpk },
                        &mut s_c,
                    );
                    ms_c.push(t.elapsed().as_secs_f64() * 1e3);

                    let t = std::time::Instant::now();
                    crowd_sep_parallel(
                        threads, &params, &px, &pz, &lift, &rad, &active,
                        &mut CrowdOut { sep_x: &mut msx, sep_z: &mut msz, crowd_x: &mut mcx, crowd_z: &mut mcz, pack_near: &mut mpk },
                        &mut s_m,
                    );
                    ms_m.push(t.elapsed().as_secs_f64() * 1e3);
                }
                ms_r.sort_by(f64::total_cmp);
                ms_c.sort_by(f64::total_cmp);
                ms_m.sort_by(f64::total_cmp);
                let (r50, c50, m50) = (ms_r[iters / 2], ms_c[iters / 2], ms_m[iters / 2]);
                println!(
                    "{n:>5} units: Rust 1T {r50:.3} ms | C17 1T {c50:.3} ms ({:.2}x) | C17 {threads}T {m50:.3} ms ({:.2}x vs Rust)",
                    r50 / c50, r50 / m50
                );
            }
        }
    }
}
