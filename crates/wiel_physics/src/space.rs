//! 6-DoF Zero-G / Tunable-Gravity Spacecraft & Flying Unit Physics (C17 AVX2/SSE2/Scalar + Rust
//! fallback). Supports continuous gravity vectors, Technique 8 radial wells (infinite reach &
//! repulsors), physically-clamped Flight Assist (RCS), gyroscopic Euler rotation, ballistic recoil,
//! and 3D CSR spatial collisions (Linear or Inverse-Archimedes volumetric pressure).

use glam::{Quat, Vec3};

#[cfg(all(feature = "c-kernels", not(target_arch = "wasm32")))]
use crate::ffi::{self, Isa};

const SPACE_GRID: usize = 16;
const SPACE_CELLS: usize = SPACE_GRID * SPACE_GRID * SPACE_GRID;

/// Radial gravity well (Technique 8): `strength * fade / (d + 0.25)`.
/// `reach <= 0.0` gives infinite range (`fade = 1.0`); `strength < 0.0` acts as a repulsor.
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct SpaceWell {
    pub at: Vec3,
    pub strength: f32,
    pub reach: f32,
}

/// 3D collision law between zero-G units.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum SpaceCollision {
    None = 0,
    Linear3D = 1,
    /// Inverse-Archimedes 3D spherical-cap overlap pressure: `V_cap = h^2 * (3*r - h) / (4*r^3)`.
    #[default]
    InverseArchimedes3D = 2,
}

/// Tunable parameters for a zero-G / variable-gravity arena.
#[derive(Copy, Clone, Debug)]
pub struct SpaceParams {
    pub dt: f32,
    /// Continuous 3D gravity vector (`Vec3::ZERO` = 0-G, `-1.62 Y` = Moon, `-9.81 Y` = Earth).
    pub gravity: Vec3,
    /// Atmospheric drag (`0.0` in vacuum).
    pub air_drag: f32,
    /// Flight Assist / RCS strength in `[0.0, 1.0]`. `0.0` = pure Newtonian (FA-Off).
    pub assist: f32,
    pub lin_damp: f32,
    pub ang_damp: f32,
    /// Speed cap in m/s (`<= 0.0` means unlimited).
    pub max_speed: f32,
    /// Half-size of cubic arena bounds (`<= 0.0` means unbounded).
    pub bounds_half: f32,
    pub bounce: f32,
    pub collision_mode: SpaceCollision,
    pub repel_stiffness: f32,
}

impl Default for SpaceParams {
    fn default() -> Self {
        Self {
            dt: 1.0 / 60.0,
            gravity: Vec3::ZERO,
            air_drag: 0.0,
            assist: 0.65,
            lin_damp: 1.8,
            ang_damp: 3.5,
            max_speed: 0.0,
            bounds_half: 120.0,
            bounce: 0.35,
            collision_mode: SpaceCollision::InverseArchimedes3D,
            repel_stiffness: 60.0,
        }
    }
}

/// Pre-allocated scratch buffers for 3D CSR collisions (zero heap allocations per tick).
pub struct SpaceScratch {
    pub(crate) cell_of: Vec<u32>,
    pub(crate) cells: Vec<u32>,
    pub(crate) sorted_id: Vec<u32>,
    pub(crate) sx: Vec<f32>,
    pub(crate) sy: Vec<f32>,
    pub(crate) sz: Vec<f32>,
    pub(crate) sr: Vec<f32>,
}

impl SpaceScratch {
    pub fn with_capacity(capacity: usize) -> Self {
        let cap = capacity + 8;
        Self {
            cell_of: vec![0; cap],
            cells: vec![0; SPACE_CELLS + 1],
            sorted_id: vec![0; cap],
            sx: vec![0.0; cap],
            sy: vec![0.0; cap],
            sz: vec![0.0; cap],
            sr: vec![0.0; cap],
        }
    }

    pub fn ensure(&mut self, n: usize) {
        let need = n + 8;
        if self.sx.len() < need {
            self.cell_of.resize(need, 0);
            self.sorted_id.resize(need, 0);
            self.sx.resize(need, 0.0);
            self.sy.resize(need, 0.0);
            self.sz.resize(need, 0.0);
            self.sr.resize(need, 0.0);
        }
    }
}

/// Structure-of-Arrays fleet of 6-DoF spacecraft / EVA units.
pub struct SpaceFleet {
    pub px: Vec<f32>,
    pub py: Vec<f32>,
    pub pz: Vec<f32>,
    pub vx: Vec<f32>,
    pub vy: Vec<f32>,
    pub vz: Vec<f32>,
    pub qx: Vec<f32>,
    pub qy: Vec<f32>,
    pub qz: Vec<f32>,
    pub qw: Vec<f32>,
    pub wx: Vec<f32>,
    pub wy: Vec<f32>,
    pub wz: Vec<f32>,
    pub inv_mass: Vec<f32>,
    pub inv_ix: Vec<f32>,
    pub inv_iy: Vec<f32>,
    pub inv_iz: Vec<f32>,
    pub thrust_x: Vec<f32>,
    pub thrust_y: Vec<f32>,
    pub thrust_z: Vec<f32>,
    pub torque_x: Vec<f32>,
    pub torque_y: Vec<f32>,
    pub torque_z: Vec<f32>,
    pub cmd_x: Vec<f32>,
    pub cmd_y: Vec<f32>,
    pub cmd_z: Vec<f32>,
    pub cmd_rx: Vec<f32>,
    pub cmd_ry: Vec<f32>,
    pub cmd_rz: Vec<f32>,
    pub radius: Vec<f32>,
    pub scratch: SpaceScratch,
}

impl SpaceFleet {
    pub fn with_capacity(cap: usize) -> Self {
        Self {
            px: Vec::with_capacity(cap),
            py: Vec::with_capacity(cap),
            pz: Vec::with_capacity(cap),
            vx: Vec::with_capacity(cap),
            vy: Vec::with_capacity(cap),
            vz: Vec::with_capacity(cap),
            qx: Vec::with_capacity(cap),
            qy: Vec::with_capacity(cap),
            qz: Vec::with_capacity(cap),
            qw: Vec::with_capacity(cap),
            wx: Vec::with_capacity(cap),
            wy: Vec::with_capacity(cap),
            wz: Vec::with_capacity(cap),
            inv_mass: Vec::with_capacity(cap),
            inv_ix: Vec::with_capacity(cap),
            inv_iy: Vec::with_capacity(cap),
            inv_iz: Vec::with_capacity(cap),
            thrust_x: Vec::with_capacity(cap),
            thrust_y: Vec::with_capacity(cap),
            thrust_z: Vec::with_capacity(cap),
            torque_x: Vec::with_capacity(cap),
            torque_y: Vec::with_capacity(cap),
            torque_z: Vec::with_capacity(cap),
            cmd_x: Vec::with_capacity(cap),
            cmd_y: Vec::with_capacity(cap),
            cmd_z: Vec::with_capacity(cap),
            cmd_rx: Vec::with_capacity(cap),
            cmd_ry: Vec::with_capacity(cap),
            cmd_rz: Vec::with_capacity(cap),
            radius: Vec::with_capacity(cap),
            scratch: SpaceScratch::with_capacity(cap),
        }
    }

    pub fn len(&self) -> usize {
        self.px.len()
    }

    pub fn is_empty(&self) -> bool {
        self.px.is_empty()
    }

    pub fn clear(&mut self) {
        self.px.clear(); self.py.clear(); self.pz.clear();
        self.vx.clear(); self.vy.clear(); self.vz.clear();
        self.qx.clear(); self.qy.clear(); self.qz.clear(); self.qw.clear();
        self.wx.clear(); self.wy.clear(); self.wz.clear();
        self.inv_mass.clear(); self.inv_ix.clear(); self.inv_iy.clear(); self.inv_iz.clear();
        self.thrust_x.clear(); self.thrust_y.clear(); self.thrust_z.clear();
        self.torque_x.clear(); self.torque_y.clear(); self.torque_z.clear();
        self.cmd_x.clear(); self.cmd_y.clear(); self.cmd_z.clear();
        self.cmd_rx.clear(); self.cmd_ry.clear(); self.cmd_rz.clear();
        self.radius.clear();
    }

    /// Spawns a 6-DoF craft/unit with box-like principal inertia from `half_extents` and `mass`.
    #[allow(clippy::too_many_arguments)]
    pub fn push(
        &mut self,
        pos: Vec3,
        vel: Vec3,
        rot: Quat,
        mass: f32,
        half_extents: Vec3,
        max_thrust: Vec3,
        max_torque: Vec3,
        radius: f32,
    ) -> usize {
        let idx = self.px.len();
        let m = mass.max(1e-3);
        let q = rot.normalize();
        // Solid box principal moments of inertia: I_x = m/3 * (hy^2 + hz^2)
        let ix = (m / 3.0) * (half_extents.y * half_extents.y + half_extents.z * half_extents.z).max(1e-4);
        let iy = (m / 3.0) * (half_extents.x * half_extents.x + half_extents.z * half_extents.z).max(1e-4);
        let iz = (m / 3.0) * (half_extents.x * half_extents.x + half_extents.y * half_extents.y).max(1e-4);
        self.px.push(pos.x); self.py.push(pos.y); self.pz.push(pos.z);
        self.vx.push(vel.x); self.vy.push(vel.y); self.vz.push(vel.z);
        self.qx.push(q.x); self.qy.push(q.y); self.qz.push(q.z); self.qw.push(q.w);
        self.wx.push(0.0); self.wy.push(0.0); self.wz.push(0.0);
        self.inv_mass.push(1.0 / m);
        self.inv_ix.push(1.0 / ix);
        self.inv_iy.push(1.0 / iy);
        self.inv_iz.push(1.0 / iz);
        self.thrust_x.push(max_thrust.x); self.thrust_y.push(max_thrust.y); self.thrust_z.push(max_thrust.z);
        self.torque_x.push(max_torque.x); self.torque_y.push(max_torque.y); self.torque_z.push(max_torque.z);
        self.cmd_x.push(0.0); self.cmd_y.push(0.0); self.cmd_z.push(0.0);
        self.cmd_rx.push(0.0); self.cmd_ry.push(0.0); self.cmd_rz.push(0.0);
        self.radius.push(radius);
        idx
    }

    pub fn pos(&self, i: usize) -> Vec3 {
        Vec3::new(self.px[i], self.py[i], self.pz[i])
    }

    pub fn vel(&self, i: usize) -> Vec3 {
        Vec3::new(self.vx[i], self.vy[i], self.vz[i])
    }

    pub fn rot(&self, i: usize) -> Quat {
        Quat::from_xyzw(self.qx[i], self.qy[i], self.qz[i], self.qw[i])
    }

    pub fn omega(&self, i: usize) -> Vec3 {
        Vec3::new(self.wx[i], self.wy[i], self.wz[i])
    }

    pub fn set_controls(&mut self, i: usize, linear: Vec3, angular: Vec3) {
        self.cmd_x[i] = linear.x.clamp(-1.0, 1.0);
        self.cmd_y[i] = linear.y.clamp(-1.0, 1.0);
        self.cmd_z[i] = linear.z.clamp(-1.0, 1.0);
        self.cmd_rx[i] = angular.x.clamp(-1.0, 1.0);
        self.cmd_ry[i] = angular.y.clamp(-1.0, 1.0);
        self.cmd_rz[i] = angular.z.clamp(-1.0, 1.0);
    }

    /// Applies an off-center ballistic recoil or impact impulse in world space (`local_arm` is
    /// the weapon/hit offset in body-local coordinates).
    pub fn apply_impulse(&mut self, i: usize, local_arm: Vec3, world_impulse: Vec3) {
        let im = self.inv_mass[i];
        self.vx[i] += world_impulse.x * im;
        self.vy[i] += world_impulse.y * im;
        self.vz[i] += world_impulse.z * im;
        let q = self.rot(i);
        let j_loc = q.conjugate() * world_impulse;
        let tau_loc = local_arm.cross(j_loc);
        let dw_loc = Vec3::new(tau_loc.x * self.inv_ix[i], tau_loc.y * self.inv_iy[i], tau_loc.z * self.inv_iz[i]);
        let dw = q * dw_loc;
        self.wx[i] += dw.x;
        self.wy[i] += dw.y;
        self.wz[i] += dw.z;
    }

    /// Pure-Rust reference step (also used on `wasm32` / `--no-default-features`).
    pub fn step_rust(&mut self, params: &SpaceParams, wells: &[SpaceWell]) {
        let n = self.len();
        if n == 0 {
            return;
        }
        let dt = params.dt;
        let air = (1.0 - params.air_drag * dt).max(0.0);
        let assist = params.assist.clamp(0.0, 1.0);

        for i in 0..n {
            let mut pos = self.pos(i);
            let mut vel = self.vel(i);
            let mut q = self.rot(i);
            let omega = self.omega(i);
            let im = self.inv_mass[i];
            let mass = 1.0 / im.max(1e-6);
            let inv_i = Vec3::new(self.inv_ix[i], self.inv_iy[i], self.inv_iz[i]);
            let i_loc = Vec3::new(1.0 / inv_i.x.max(1e-6), 1.0 / inv_i.y.max(1e-6), 1.0 / inv_i.z.max(1e-6));
            let max_t = Vec3::new(self.thrust_x[i], self.thrust_y[i], self.thrust_z[i]);
            let max_q = Vec3::new(self.torque_x[i], self.torque_y[i], self.torque_z[i]);
            let cmd_l = Vec3::new(self.cmd_x[i], self.cmd_y[i], self.cmd_z[i]);
            let cmd_r = Vec3::new(self.cmd_rx[i], self.cmd_ry[i], self.cmd_rz[i]);

            let v_loc = q.conjugate() * vel;
            let mut w_loc = q.conjugate() * omega;

            let f_loc = (cmd_l * max_t - v_loc * (assist * params.lin_damp * mass)).clamp(-max_t, max_t);
            let mut acc = (q * f_loc) * im + params.gravity;
            for w in wells {
                let to = w.at - pos;
                let d = to.length().max(1e-4);
                let fade = if w.reach > 0.0 { (1.0 - d / w.reach).max(0.0) } else { 1.0 };
                acc += to * (w.strength * fade / ((d + 0.25) * d));
            }
            vel = (vel + acc * dt) * air;
            if params.max_speed > 0.0 {
                let spd = vel.length();
                if spd > params.max_speed {
                    vel *= params.max_speed / spd;
                }
            }
            pos += vel * dt;

            let tau_loc = (cmd_r * max_q - (w_loc * i_loc) * (assist * params.ang_damp)).clamp(-max_q, max_q);
            let gyro = w_loc.cross(i_loc * w_loc);
            w_loc = (w_loc + (tau_loc - gyro) * inv_i * dt) * air;
            let new_omega = q * w_loc;
            let dq = Quat::from_xyzw(new_omega.x, new_omega.y, new_omega.z, 0.0) * q;
            q = Quat::from_xyzw(
                q.x + 0.5 * dt * dq.x,
                q.y + 0.5 * dt * dq.y,
                q.z + 0.5 * dt * dq.z,
                q.w + 0.5 * dt * dq.w,
            )
            .normalize();

            if params.bounds_half > 0.0 {
                let lim = (params.bounds_half - self.radius[i]).max(0.0);
                if pos.x > lim { pos.x = lim; vel.x = -vel.x.abs() * params.bounce; }
                else if pos.x < -lim { pos.x = -lim; vel.x = vel.x.abs() * params.bounce; }
                if pos.y > lim { pos.y = lim; vel.y = -vel.y.abs() * params.bounce; }
                else if pos.y < -lim { pos.y = -lim; vel.y = vel.y.abs() * params.bounce; }
                if pos.z > lim { pos.z = lim; vel.z = -vel.z.abs() * params.bounce; }
                else if pos.z < -lim { pos.z = -lim; vel.z = vel.z.abs() * params.bounce; }
            }

            self.px[i] = pos.x; self.py[i] = pos.y; self.pz[i] = pos.z;
            self.vx[i] = vel.x; self.vy[i] = vel.y; self.vz[i] = vel.z;
            self.qx[i] = q.x; self.qy[i] = q.y; self.qz[i] = q.z; self.qw[i] = q.w;
            self.wx[i] = new_omega.x; self.wy[i] = new_omega.y; self.wz[i] = new_omega.z;
        }

        if params.collision_mode != SpaceCollision::None && n >= 2 {
            self.collide_3d_rust(params);
        }
    }

    fn collide_3d_rust(&mut self, params: &SpaceParams) {
        let n = self.len();
        self.scratch.ensure(n);
        let mut max_r = 0.5_f32;
        for &r in &self.radius {
            max_r = max_r.max(r);
        }
        let inv_cell = 1.0 / (2.2 * max_r).max(1.0);
        self.scratch.cells.fill(0);
        for i in 0..n {
            let cx = (self.px[i] * inv_cell).floor() as i32 as usize & (SPACE_GRID - 1);
            let cy = (self.py[i] * inv_cell).floor() as i32 as usize & (SPACE_GRID - 1);
            let cz = (self.pz[i] * inv_cell).floor() as i32 as usize & (SPACE_GRID - 1);
            let cell = (cz * SPACE_GRID + cy) * SPACE_GRID + cx;
            self.scratch.cell_of[i] = cell as u32;
            self.scratch.cells[cell] += 1;
        }
        let mut sum = 0u32;
        for c in &mut self.scratch.cells {
            sum += *c;
            *c = sum;
        }
        for i in (0..n).rev() {
            let cell = self.scratch.cell_of[i] as usize;
            self.scratch.cells[cell] -= 1;
            let k = self.scratch.cells[cell] as usize;
            self.scratch.sx[k] = self.px[i];
            self.scratch.sy[k] = self.py[i];
            self.scratch.sz[k] = self.pz[i];
            self.scratch.sr[k] = self.radius[i];
            self.scratch.sorted_id[k] = i as u32;
        }

        let stiff = if params.repel_stiffness > 0.0 { params.repel_stiffness } else { 40.0 };
        let dt = params.dt;
        for i in 0..n {
            let (px, py, pz, ri) = (self.px[i], self.py[i], self.pz[i], self.radius[i]);
            let gx = (px * inv_cell).floor() as i32;
            let gy = (py * inv_cell).floor() as i32;
            let gz = (pz * inv_cell).floor() as i32;
            let (mut dvx, mut dvy, mut dvz) = (0.0_f32, 0.0_f32, 0.0_f32);
            for dz in -1..=1 {
                let zoff = ((gz + dz) as usize & (SPACE_GRID - 1)) * SPACE_GRID;
                for dy in -1..=1 {
                    let row = (zoff + ((gy + dy) as usize & (SPACE_GRID - 1))) * SPACE_GRID;
                    for dx_c in -1..=1 {
                        let col = (gx + dx_c) as usize & (SPACE_GRID - 1);
                        let from = self.scratch.cells[row + col] as usize;
                        let to = self.scratch.cells[row + col + 1] as usize;
                        for k in from..to {
                            let dx = px - self.scratch.sx[k];
                            let dyv = py - self.scratch.sy[k];
                            let dzv = pz - self.scratch.sz[k];
                            let d2 = dx * dx + dyv * dyv + dzv * dzv;
                            let min_d = ri + self.scratch.sr[k];
                            if d2 <= 1e-6 || d2 >= min_d * min_d {
                                continue;
                            }
                            let d = d2.sqrt();
                            let inv_d = 1.0 / d;
                            let h = (min_d - d).max(0.0);
                            let push = match params.collision_mode {
                                SpaceCollision::InverseArchimedes3D => {
                                    let re = 0.5 * min_d;
                                    let re3 = (4.0 * re * re * re).max(1e-6);
                                    let v_cap = h * h * (3.0 * re - h).max(0.0) / re3;
                                    stiff * v_cap * dt * inv_d
                                }
                                _ => stiff * h * dt * inv_d,
                            };
                            dvx += dx * push;
                            dvy += dyv * push;
                            dvz += dzv * push;
                        }
                    }
                }
            }
            let im = self.inv_mass[i];
            self.vx[i] += dvx * im;
            self.vy[i] += dvy * im;
            self.vz[i] += dvz * im;
        }
    }

    /// Steps the fleet in parallel across `threads` (bit-for-bit identical to 1 thread).
    pub fn step_parallel(&mut self, threads: usize, params: &SpaceParams, wells: &[SpaceWell]) {
        #[cfg(all(feature = "c-kernels", not(target_arch = "wasm32")))]
        {
            if self.is_empty() {
                return;
            }
            self.scratch.ensure(self.len());
            ffi::space_step_parallel_raw(ffi::best_isa(), threads, params, wells, self);
            return;
        }
        #[cfg(not(all(feature = "c-kernels", not(target_arch = "wasm32"))))]
        {
            let _ = threads;
            self.step_rust(params, wells);
        }
    }

    /// Steps the fleet using C17 SIMD when available, or pure Rust otherwise.
    pub fn step(&mut self, params: &SpaceParams, wells: &[SpaceWell]) {
        #[cfg(all(feature = "c-kernels", not(target_arch = "wasm32")))]
        {
            self.step_isa(ffi::best_isa(), params, wells);
            return;
        }
        #[cfg(not(all(feature = "c-kernels", not(target_arch = "wasm32"))))]
        self.step_rust(params, wells);
    }

    #[cfg(all(feature = "c-kernels", not(target_arch = "wasm32")))]
    pub fn step_isa(&mut self, isa: Isa, params: &SpaceParams, wells: &[SpaceWell]) {
        if self.is_empty() {
            return;
        }
        self.scratch.ensure(self.len());
        ffi::space_step_raw(isa, params, wells, self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_fleet(n: usize) -> SpaceFleet {
        let mut f = SpaceFleet::with_capacity(n);
        for k in 0..n {
            let a = k as f32 * 2.399_963_2;
            let r = (k as f32).cbrt() * 1.4;
            let y = ((k % 17) as f32 - 8.0) * 1.2;
            let pos = Vec3::new(a.cos() * r, y, a.sin() * r);
            let vel = Vec3::new(-a.sin() * 2.0, 0.5 * ((k % 3) as f32 - 1.0), a.cos() * 2.0);
            let idx = f.push(
                pos,
                vel,
                Quat::from_rotation_y(a * 0.25),
                120.0,
                Vec3::new(1.5, 0.8, 3.0),
                Vec3::new(600.0, 600.0, 1400.0),
                Vec3::new(180.0, 180.0, 120.0),
                1.2,
            );
            f.set_controls(idx, Vec3::new(0.0, 0.0, 0.35), Vec3::new(0.1, -0.05, 0.0));
        }
        f
    }

    #[test]
    fn zero_g_newtonian_drift_and_rcs_assist() {
        // Pure Newtonian (assist = 0.0): thrust stops -> craft keeps drifting forever.
        let mut f = SpaceFleet::with_capacity(1);
        f.push(Vec3::ZERO, Vec3::new(10.0, 0.0, 0.0), Quat::IDENTITY, 100.0, Vec3::ONE, Vec3::splat(500.0), Vec3::splat(100.0), 1.0);
        let p_off = SpaceParams { assist: 0.0, bounds_half: 0.0, collision_mode: SpaceCollision::None, ..SpaceParams::default() };
        for _ in 0..60 {
            f.step(&p_off, &[]);
        }
        assert!((f.vel(0).x - 10.0).abs() < 1e-3, "FA-Off should conserve velocity: {:?}", f.vel(0));
        assert!((f.pos(0).x - 10.0).abs() < 0.05);

        // Full Flight Assist (assist = 1.0): RCS brakes drift smoothly using real thrust limits.
        let p_on = SpaceParams { assist: 1.0, bounds_half: 0.0, collision_mode: SpaceCollision::None, ..SpaceParams::default() };
        for _ in 0..240 {
            f.step(&p_on, &[]);
        }
        assert!(f.vel(0).length() < 0.1, "FA-On should damp drift: {:?}", f.vel(0));
    }

    #[test]
    fn zero_g_recoil_spins_off_center_weapon() {
        let mut f = SpaceFleet::with_capacity(1);
        f.push(Vec3::ZERO, Vec3::ZERO, Quat::IDENTITY, 100.0, Vec3::ONE, Vec3::splat(500.0), Vec3::splat(100.0), 1.0);
        // Weapon mounted 2m to the right (+X), fires forward (+Z) -> recoil impulse -Z produces +Y yaw spin!
        f.apply_impulse(0, Vec3::new(2.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -50.0));
        assert!(f.vel(0).z < -0.49);
        assert!(f.omega(0).y > 0.5, "expected yaw torque from off-center recoil: {:?}", f.omega(0));
    }

    #[test]
    fn zero_g_c17_matches_rust_all_isas() {
        let wells = [
            SpaceWell { at: Vec3::new(15.0, 0.0, 0.0), strength: 80.0, reach: 0.0 },   // infinite reach
            SpaceWell { at: Vec3::new(-15.0, 0.0, 0.0), strength: -40.0, reach: 25.0 }, // antigravity repulsor
        ];
        for mode in [SpaceCollision::Linear3D, SpaceCollision::InverseArchimedes3D] {
            let params = SpaceParams { collision_mode: mode, ..SpaceParams::default() };
            let mut fr = make_fleet(48);
            for _ in 0..10 {
                fr.step_rust(&params, &wells);
            }
            #[cfg(all(feature = "c-kernels", not(target_arch = "wasm32")))]
            for isa in [Isa::Scalar, Isa::Sse2, Isa::Avx2] {
                let mut fc = make_fleet(48);
                for _ in 0..10 {
                    fc.step_isa(isa, &params, &wells);
                }
                for i in 0..48 {
                    assert!((fr.pos(i) - fc.pos(i)).length() < 1e-3, "{mode:?} {isa:?} pos[{i}]");
                    assert!((fr.vel(i) - fc.vel(i)).length() < 1e-3, "{mode:?} {isa:?} vel[{i}]");
                }
            }
        }
    }

    #[test]
    fn zero_g_parallel_matches_single_thread_bit_for_bit() {
        let wells = [SpaceWell { at: Vec3::ZERO, strength: 60.0, reach: 0.0 }];
        let params = SpaceParams { collision_mode: SpaceCollision::InverseArchimedes3D, ..SpaceParams::default() };
        let mut f1 = make_fleet(512);
        let mut f4 = make_fleet(512);
        for _ in 0..5 {
            f1.step(&params, &wells);
            f4.step_parallel(4, &params, &wells);
        }
        assert_eq!(f1.px, f4.px);
        assert_eq!(f1.py, f4.py);
        assert_eq!(f1.pz, f4.pz);
        assert_eq!(f1.vx, f4.vx);
        assert_eq!(f1.vy, f4.vy);
        assert_eq!(f1.vz, f4.vz);
    }

    /// Benchmark 6-DoF Zero-G spacecraft/units at 100 / 500 / 1000 / 5000 / 10000 (1T vs MT):
    /// `cargo test -p wiel_physics --release zero_g_bench -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn zero_g_bench() {
        let threads = crate::default_threads();
        let wells = [SpaceWell { at: Vec3::ZERO, strength: 60.0, reach: 0.0 }];
        for mode in [SpaceCollision::Linear3D, SpaceCollision::InverseArchimedes3D] {
            println!("=== ZERO-G 6-DoF FLEET ({mode:?}, threads={threads}) ===");
            let params = SpaceParams { collision_mode: mode, ..SpaceParams::default() };
            for n in [100usize, 500, 1000, 5000, 10_000] {
                let mut fr = make_fleet(n);
                let mut fc = make_fleet(n);
                let mut fm = make_fleet(n);
                let iters = if n >= 5000 { 30 } else { 100 };
                let (mut ms_r, mut ms_c, mut ms_m) = (Vec::with_capacity(iters), Vec::with_capacity(iters), Vec::with_capacity(iters));
                for _ in 0..iters {
                    let t = std::time::Instant::now();
                    fr.step_rust(&params, &wells);
                    ms_r.push(t.elapsed().as_secs_f64() * 1e3);

                    let t = std::time::Instant::now();
                    fc.step(&params, &wells);
                    ms_c.push(t.elapsed().as_secs_f64() * 1e3);

                    let t = std::time::Instant::now();
                    fm.step_parallel(threads, &params, &wells);
                    ms_m.push(t.elapsed().as_secs_f64() * 1e3);
                }
                ms_r.sort_by(f64::total_cmp);
                ms_c.sort_by(f64::total_cmp);
                ms_m.sort_by(f64::total_cmp);
                let (r50, c50, m50) = (ms_r[iters / 2], ms_c[iters / 2], ms_m[iters / 2]);
                println!(
                    "{n:>5} ships: Rust 1T {r50:.3} ms | C17 1T {c50:.3} ms ({:.2}x) | C17 {threads}T {m50:.3} ms ({:.2}x vs Rust)",
                    r50 / c50, r50 / m50
                );
            }
        }
    }
}
