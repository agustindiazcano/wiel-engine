//! Stateful shallow-water simulation: "virtual pipes" model (Mei et al. 2007, O'Brien & Hodgins 1995).
//!
//! State per cell: water depth `h` and four outflow fluxes (-x,+x,-z,+z). Each substep:
//!   f_dir <- max(0, damp*f_dir + dt*dx*(g*(H_cell - H_neighbor) + a_vortex . e_dir * h))
//!   scale outflow so no cell goes negative, then h <- h + dt*(inflow - outflow)/dx^2.
//! Simplifications: flat bed, no advection of momentum beyond what the fluxes carry (no semi-Lagrangian
//! term), no surface tension, no wet/dry thin-film handling, box obstacle as a no-flux solid mask.
//! Domain 10 m x 10 m, `n` x `n` cells (default 128), 4 substeps per 60 Hz step (CFL ~0.2).
use super::*;

const L: f32 = 10.0;
const G: f32 = 9.81;
const SUBSTEPS: u32 = 4;

pub struct WaterScene {
    n: usize,
    dx: f32,
    h: Vec<f32>,
    f: [Vec<f32>; 4], // -x, +x, -z, +z outflow
    solid: Vec<bool>,
    step_idx: u32,
    groups: Vec<DrawGroup>,
    verts: Vec<f32>,
    wet: u32,
}

impl WaterScene {
    pub fn new(n: u32, _seed: u32) -> Self {
        let n = (n as usize).clamp(32, 254);
        let dx = L / n as f32;
        let mut solid = vec![false; n * n];
        let mut h = vec![0.0f32; n * n];
        let at = |x: f32| ((x + L * 0.5) / dx) as isize;
        for j in 0..n {
            for i in 0..n {
                let x = (i as f32 + 0.5) * dx - L * 0.5;
                let z = (j as f32 + 0.5) * dx - L * 0.5;
                if i == 0 || j == 0 || i == n - 1 || j == n - 1 {
                    solid[j * n + i] = true;
                    continue;
                }
                // obstacle: 1.2 m square pillar at (2.0, 0.0)
                if (x - 2.0).abs() < 0.6 && (z - 0.0).abs() < 0.6 {
                    solid[j * n + i] = true;
                    continue;
                }
                // pool 0.25 m everywhere, plus a 1.2 m high water block on the left (dam break)
                h[j * n + i] = if x < -2.5 { 1.2 } else { 0.25 };
            }
        }
        let _ = at;
        let mut groups = vec![
            DrawGroup { mesh: MESH_CUBE, ..Default::default() },
            DrawGroup { mesh: MESH_SPHERE, ..Default::default() },
        ];
        let c = &mut groups[0];
        let mut add = |c: &mut DrawGroup, p: [f32; 3], s: [f32; 3], col: [f32; 3]| {
            c.mats.extend_from_slice(&compose(p, [0.0, 0.0, 0.0, 1.0], s));
            c.colors.extend_from_slice(&[col[0], col[1], col[2], 1.0]);
            c.n_static += 1;
        };
        add(c, [0.0, -0.06, 0.0], [L * 0.5 + 0.3, 0.05, L * 0.5 + 0.3], [0.32, 0.30, 0.27]); // floor
        add(c, [2.0, 0.6, 0.0], [0.6, 0.6, 0.6], [0.55, 0.52, 0.5]); // pillar
        let wall = [0.25, 0.26, 0.3];
        add(c, [0.0, 0.4, L * 0.5 + 0.15], [L * 0.5 + 0.3, 0.4, 0.15], wall);
        add(c, [0.0, 0.4, -L * 0.5 - 0.15], [L * 0.5 + 0.3, 0.4, 0.15], wall);
        add(c, [L * 0.5 + 0.15, 0.4, 0.0], [0.15, 0.4, L * 0.5], wall);
        add(c, [-L * 0.5 - 0.15, 0.4, 0.0], [0.15, 0.4, L * 0.5], wall);
        let nv = (n + 1) * (n + 1);
        let mut s = Self {
            n,
            dx,
            h,
            f: [vec![0.0; n * n], vec![0.0; n * n], vec![0.0; n * n], vec![0.0; n * n]],
            solid,
            step_idx: 0,
            groups,
            verts: vec![0.0; nv * 9],
            wet: 0,
        };
        s.build_mesh();
        s
    }

    fn vortex_accel(&self, x: f32, z: f32) -> (f32, f32) {
        if self.step_idx < 150 {
            return (0.0, 0.0);
        }
        // Tangential forcing around (0.5, 0.0), radius 2.2 m, peak 9 m/s^2 with smooth falloff.
        let (dx, dz) = (x - 0.5, z - 0.0);
        let r = (dx * dx + dz * dz).sqrt();
        let rad = 2.2;
        if r >= rad || r < 1e-4 {
            return (0.0, 0.0);
        }
        let t = 1.0 - r / rad;
        let a = 9.0 * t * t * (3.0 - 2.0 * t);
        (-dz / r * a, dx / r * a)
    }

    fn substep(&mut self, dt: f32) {
        let n = self.n;
        let dx = self.dx;
        let vort_on = self.step_idx >= 150;
        for j in 1..n - 1 {
            for i in 1..n - 1 {
                let c = j * n + i;
                if self.solid[c] {
                    continue;
                }
                let hc = self.h[c];
                let (ax, az) = if vort_on {
                    self.vortex_accel((i as f32 + 0.5) * dx - L * 0.5, (j as f32 + 0.5) * dx - L * 0.5)
                } else {
                    (0.0, 0.0)
                };
                let nb = [c - 1, c + 1, c - n, c + n];
                let e = [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)];
                let mut sum = 0.0;
                for d in 0..4 {
                    let k = nb[d];
                    let v = if self.solid[k] {
                        0.0
                    } else {
                        let dh = hc - self.h[k];
                        let acc = G * dh + (ax * e[d].0 + az * e[d].1) * hc.max(0.02);
                        (self.f[d][c] * 0.9993 + dt * dx * acc).max(0.0)
                    };
                    self.f[d][c] = v;
                    sum += v;
                }
                let k = (hc * dx * dx / (sum * dt + 1e-9)).min(1.0);
                if k < 1.0 {
                    for d in 0..4 {
                        self.f[d][c] *= k;
                    }
                }
            }
        }
        let inv = dt / (dx * dx);
        for j in 1..n - 1 {
            for i in 1..n - 1 {
                let c = j * n + i;
                if self.solid[c] {
                    continue;
                }
                let out = self.f[0][c] + self.f[1][c] + self.f[2][c] + self.f[3][c];
                let inn = self.f[1][c - 1] + self.f[0][c + 1] + self.f[3][c - n] + self.f[2][c + n];
                self.h[c] = (self.h[c] + (inn - out) * inv).max(0.0);
            }
        }
    }

    fn cell_h(&self, i: isize, j: isize) -> f32 {
        let n = self.n as isize;
        let (i, j) = (i.clamp(0, n - 1) as usize, j.clamp(0, n - 1) as usize);
        let c = j * self.n + i;
        if self.solid[c] { -1.0 } else { self.h[c] }
    }

    fn build_mesh(&mut self) {
        let n = self.n;
        let dx = self.dx;
        let w = n + 1;
        // vertex heights (average of adjacent non-solid cells)
        let mut ht = vec![0.0f32; w * w];
        let mut wet = 0u32;
        for j in 0..w {
            for i in 0..w {
                let mut s = 0.0;
                let mut k = 0.0;
                for (di, dj) in [(-1, -1), (0, -1), (-1, 0), (0, 0)] {
                    let v = self.cell_h(i as isize + di, j as isize + dj);
                    if v >= 0.0 {
                        s += v;
                        k += 1.0;
                    }
                }
                ht[j * w + i] = if k > 0.0 { s / k } else { 0.0 };
            }
        }
        for c in 0..n * n {
            if self.h[c] > 0.01 {
                wet += 1;
            }
        }
        self.wet = wet;
        for j in 0..w {
            for i in 0..w {
                let idx = j * w + i;
                let x = i as f32 * dx - L * 0.5;
                let z = j as f32 * dx - L * 0.5;
                let y = ht[idx];
                let hl = ht[j * w + i.saturating_sub(1)];
                let hr = ht[j * w + (i + 1).min(w - 1)];
                let hu = ht[j.saturating_sub(1) * w + i];
                let hd = ht[(j + 1).min(w - 1) * w + i];
                let (gx, gz) = ((hr - hl) / (2.0 * dx), (hd - hu) / (2.0 * dx));
                let inv = 1.0 / (gx * gx + 1.0 + gz * gz).sqrt();
                // depth color + foam from surface roughness
                let depth = (y / 1.2).clamp(0.0, 1.0);
                let foam = ((gx * gx + gz * gz).sqrt() * 1.6 - 0.35).clamp(0.0, 1.0);
                let base = [0.10 + 0.12 * (1.0 - depth), 0.38 + 0.14 * (1.0 - depth), 0.55 + 0.1 * (1.0 - depth)];
                let col = [base[0] + (0.95 - base[0]) * foam, base[1] + (0.97 - base[1]) * foam, base[2] + (1.0 - base[2]) * foam];
                let o = idx * 9;
                self.verts[o..o + 9].copy_from_slice(&[x, y.max(0.0) + 0.002, z, -gx * inv, inv, -gz * inv, col[0], col[1], col[2]]);
            }
        }
    }
}

impl Scene for WaterScene {
    fn step(&mut self) {
        let dt = DT / SUBSTEPS as f32;
        for _ in 0..SUBSTEPS {
            self.substep(dt);
        }
        self.step_idx += 1;
        self.build_mesh();
    }
    fn groups(&self) -> &[DrawGroup] {
        &self.groups
    }
    fn dynamic_vertices(&self) -> Option<&[f32]> {
        Some(&self.verts)
    }
    fn stats(&self) -> SimStats {
        SimStats { bodies: (self.n * self.n) as u32, active: self.wet, contacts: 0 }
    }
    fn step_index(&self) -> u32 {
        self.step_idx
    }
    fn phases(&self) -> Vec<Phase> {
        vec![
            Phase { name: "dam_break", start: 30, end: 150 },
            Phase { name: "vortex", start: 150, end: 480 },
        ]
    }
    fn total_steps(&self) -> u32 {
        480
    }
}

impl WaterScene {
    /// Total water volume (m^3); conserved by construction apart from float error (used by tests).
    pub fn volume(&self) -> f64 {
        self.h.iter().map(|&v| v as f64).sum::<f64>() * (self.dx * self.dx) as f64
    }
}
