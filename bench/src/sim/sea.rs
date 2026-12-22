//! Sea surface simulation (CPU, shared by every pipeline).
//!
//! Surface height = analytic Gerstner wave sum (5 waves, dispersion w = sqrt(g k))
//!                + a swirl: the wave-space coordinates are rotated by an angle that decays as a
//!                  Gaussian around the vortex centre (and a funnel depression is subtracted)
//!                + a *stateful* damped 2D wave equation (ripples) excited by the orbiting orbs.
//! Output per vertex: position, analytic+ripple normal, and (water depth over the floor, foam, 0).
//! Simplifications: no wave-ripple coupling to Gerstner horizontal displacement beyond vertex motion,
//! no breaking/spray, ripple grid is the same resolution as the render grid, floor is a static
//! procedural heightfield.
use super::*;

pub const DOMAIN: f32 = 24.0;
const G: f32 = 9.81;
pub const N_ORBS: usize = 6;
pub const VORTEX: [f32; 2] = [2.0, -1.0];

struct Wave {
    dir: [f32; 2],
    k: f32,
    amp: f32,
    q: f32,
}

pub struct SeaScene {
    m: usize,
    dx: f32,
    waves: Vec<Wave>,
    rip_h: Vec<f32>,
    rip_v: Vec<f32>,
    floor_h: Vec<f32>,
    floor_mesh: Vec<f32>,
    verts: Vec<f32>,
    groups: Vec<DrawGroup>,
    step_idx: u32,
    orb_pos: [[f32; 3]; N_ORBS],
}

pub fn floor_height(x: f32, z: f32) -> f32 {
    // Shelf: shallow (-0.35 m) on the +x/+z side, dropping to -5.5 m on the -x side, with sandbars.
    let t = ((8.0 - x * 0.55 + z * 0.15) / 16.0).clamp(0.0, 1.0);
    let base = -0.35 - 5.2 * t * t * (3.0 - 2.0 * t);
    base + 0.18 * (x * 0.9).sin() * (z * 0.7 + 1.3).cos() + 0.10 * (x * 2.3 + z * 1.7).sin()
}

impl SeaScene {
    pub fn new(n: u32, seed: u32) -> Self {
        let m = (n.max(32) as usize).min(254);
        let dx = DOMAIN / m as f32;
        let mut rng = rng::Rng::new(seed);
        let defs: [(f32, f32, f32, f32); 5] = [(0.3, 7.5, 0.16, 0.55), (1.2, 4.2, 0.09, 0.5), (2.3, 2.6, 0.05, 0.45), (-0.8, 1.7, 0.025, 0.4), (3.6, 1.1, 0.012, 0.3)];
        let waves = defs
            .iter()
            .map(|&(a, len, amp, q)| {
                let a = a + rng.range(-0.05, 0.05);
                Wave { dir: [a.cos(), a.sin()], k: std::f32::consts::TAU / len, amp, q }
            })
            .collect();
        let w = m + 1;
        let mut floor_h = vec![0.0; w * w];
        let mut floor_mesh = vec![0.0; w * w * 9];
        for j in 0..w {
            for i in 0..w {
                let x = i as f32 * dx - DOMAIN * 0.5;
                let z = j as f32 * dx - DOMAIN * 0.5;
                let y = floor_height(x, z);
                floor_h[j * w + i] = y;
                let e = 0.05;
                let (gx, gz) = ((floor_height(x + e, z) - floor_height(x - e, z)) / (2.0 * e), (floor_height(x, z + e) - floor_height(x, z - e)) / (2.0 * e));
                let inv = 1.0 / (gx * gx + 1.0 + gz * gz).sqrt();
                let sand = 0.55 + 0.1 * (x * 1.7).sin() * (z * 1.3).cos();
                let o = (j * w + i) * 9;
                floor_mesh[o..o + 9].copy_from_slice(&[x, y, z, -gx * inv, inv, -gz * inv, sand, sand * 0.88, sand * 0.62]);
            }
        }
        let mut groups = vec![DrawGroup { mesh: MESH_SPHERE, ..Default::default() }];
        for i in 0..N_ORBS {
            let c = [[1.0, 0.45, 0.15], [0.2, 0.8, 1.0], [0.9, 0.2, 0.8], [0.4, 1.0, 0.4], [1.0, 0.9, 0.3], [0.5, 0.5, 1.0]][i];
            groups[0].mats.extend_from_slice(&[0.0; 16]);
            groups[0].colors.extend_from_slice(&[c[0], c[1], c[2], 4.0]); // a > 1 => HDR emissive
        }
        let mut s = Self {
            m,
            dx,
            waves,
            rip_h: vec![0.0; w * w],
            rip_v: vec![0.0; w * w],
            floor_h,
            floor_mesh,
            verts: vec![0.0; w * w * 9],
            groups,
            step_idx: 0,
            orb_pos: [[0.0; 3]; N_ORBS],
        };
        s.update_surface(0.0);
        s
    }

    fn swirl(&self, x: f32, z: f32, t: f32) -> (f32, f32, f32) {
        // rotate (x,z) around the vortex centre by an angle that decays with r; returns rotated coords and
        // the funnel depression.
        let (dx, dz) = (x - VORTEX[0], z - VORTEX[1]);
        let r2 = dx * dx + dz * dz;
        let g = (-r2 / (2.5 * 2.5)).exp();
        let ang = 1.6 * g * (0.6 + 0.4 * (t * 0.5).sin());
        let (s, c) = ang.sin_cos();
        (VORTEX[0] + dx * c - dz * s, VORTEX[1] + dx * s + dz * c, -0.28 * g)
    }

    fn eval(&self, x: f32, z: f32, t: f32) -> ([f32; 3], [f32; 3]) {
        let (sx, sz, funnel) = self.swirl(x, z, t);
        let (mut px, mut py, mut pz) = (x, funnel, z);
        let (mut nx, mut ny, mut nz) = (0.0, 1.0, 0.0);
        for w in &self.waves {
            let om = (G * w.k).sqrt();
            let ph = w.k * (w.dir[0] * sx + w.dir[1] * sz) - om * t;
            let (s, c) = ph.sin_cos();
            px += w.q * w.amp * w.dir[0] * c;
            pz += w.q * w.amp * w.dir[1] * c;
            py += w.amp * s;
            let wa = w.k * w.amp;
            nx -= w.dir[0] * wa * c;
            nz -= w.dir[1] * wa * c;
            ny -= w.q * wa * s;
        }
        ([px, py, pz], [nx, ny, nz])
    }

    fn update_surface(&mut self, t: f32) {
        let m = self.m;
        let w = m + 1;
        let dx = self.dx;
        for j in 0..w {
            for i in 0..w {
                let x = i as f32 * dx - DOMAIN * 0.5;
                let z = j as f32 * dx - DOMAIN * 0.5;
                let (mut p, mut n) = self.eval(x, z, t);
                let idx = j * w + i;
                let rh = self.rip_h[idx];
                p[1] += rh;
                // ripple gradient
                let rl = self.rip_h[j * w + i.saturating_sub(1)];
                let rr = self.rip_h[j * w + (i + 1).min(m)];
                let ru = self.rip_h[j.saturating_sub(1) * w + i];
                let rd = self.rip_h[(j + 1).min(m) * w + i];
                n[0] -= (rr - rl) / (2.0 * dx);
                n[2] -= (rd - ru) / (2.0 * dx);
                let il = 1.0 / (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                let depth = (p[1] - self.floor_h[idx]).max(0.0);
                let crest = ((p[1] - 0.22) * 4.0).clamp(0.0, 1.0) * 0.6;
                let shore = ((0.35 - depth) * 2.5).clamp(0.0, 1.0) * 0.7;
                let foam = (crest + shore + (rh.abs() - 0.02).max(0.0) * 6.0).clamp(0.0, 1.0);
                let o = idx * 9;
                self.verts[o..o + 9].copy_from_slice(&[p[0], p[1], p[2], n[0] * il, n[1] * il, n[2] * il, depth, foam, 0.0]);
            }
        }
    }

    fn ripples(&mut self, dt: f32) {
        let m = self.m;
        let w = m + 1;
        let c2 = 4.0f32;
        let k = c2 * dt * dt / (self.dx * self.dx);
        for j in 1..m {
            for i in 1..m {
                let c = j * w + i;
                let lap = self.rip_h[c - 1] + self.rip_h[c + 1] + self.rip_h[c - w] + self.rip_h[c + w] - 4.0 * self.rip_h[c];
                self.rip_v[c] = (self.rip_v[c] + k * lap) * 0.992;
            }
        }
        for c in 0..w * w {
            self.rip_h[c] += self.rip_v[c];
            self.rip_h[c] *= 0.998;
        }
        // absorbing border
        for i in 0..w {
            for (a, b) in [(i, 0), (i, m), (0, i), (m, i)] {
                self.rip_h[b * w + a] = 0.0;
                self.rip_v[b * w + a] = 0.0;
            }
        }
    }
}

impl Scene for SeaScene {
    fn step(&mut self) {
        let t = self.step_idx as f32 * DT;
        // orbs orbit the vortex centre at different radii / speeds, bobbing above the surface
        for i in 0..N_ORBS {
            let f = i as f32 / N_ORBS as f32;
            let r = 2.4 + 1.1 * (i % 3) as f32;
            let a = t * (0.55 - 0.07 * (i % 3) as f32) + f * std::f32::consts::TAU;
            let (x, z) = (VORTEX[0] + r * a.cos(), VORTEX[1] + r * a.sin());
            let (p, _) = self.eval(x, z, t);
            let y = p[1] + 0.42 + 0.08 * (t * 2.0 + i as f32).sin();
            self.orb_pos[i] = [x, y, z];
            self.groups[0].mats[i * 16..i * 16 + 16].copy_from_slice(&compose([x, y, z], [0.0, 0.0, 0.0, 1.0], [0.3, 0.3, 0.3]));
            // excite ripples where the orb passes over the surface
            let gi = ((x + DOMAIN * 0.5) / self.dx) as isize;
            let gj = ((z + DOMAIN * 0.5) / self.dx) as isize;
            let w = self.m + 1;
            for dj in -2..=2isize {
                for di in -2..=2isize {
                    let (ii, jj) = (gi + di, gj + dj);
                    if ii > 1 && jj > 1 && (ii as usize) < self.m - 1 && (jj as usize) < self.m - 1 {
                        let d2 = (di * di + dj * dj) as f32;
                        // zero-mean (Mexican hat) kernel: a monopole source would pump the mean level up
                        self.rip_v[jj as usize * w + ii as usize] += 0.006 * (1.0 - d2 / 2.0) * (-d2 / 2.0).exp();
                    }
                }
            }
        }
        self.ripples(DT);
        self.step_idx += 1;
        self.update_surface(self.step_idx as f32 * DT);
    }
    fn groups(&self) -> &[DrawGroup] {
        &self.groups
    }
    fn dynamic_vertices(&self) -> Option<&[f32]> {
        Some(&self.verts)
    }
    fn static_vertices(&self) -> Option<&[f32]> {
        Some(&self.floor_mesh)
    }
    fn stats(&self) -> SimStats {
        SimStats { bodies: N_ORBS as u32, active: ((self.m + 1) * (self.m + 1)) as u32, contacts: 0 }
    }
    fn step_index(&self) -> u32 {
        self.step_idx
    }
    fn phases(&self) -> Vec<Phase> {
        vec![Phase { name: "sea", start: 60, end: 600 }]
    }
    fn total_steps(&self) -> u32 {
        600
    }
}
