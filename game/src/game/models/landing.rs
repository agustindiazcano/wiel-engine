//! Landing force: air-cushion craft and the eight-wheeled armored vehicle that it carries.
//! The front is +Z.

use glam::{Quat, Vec3};

use toaster_engine::mesh::builder::*;
use toaster_engine::types::*;

/// Height of the cargo deck over the water, and the front edge where the ramp hinges.
pub const DECK_Y: f32 = 1.55;
pub const BOW: f32 = 11.6;
/// Hubs of the two propellers.
pub const FANS: [Vec3; 2] = [Vec3::new(4.3, 4.5, -10.9), Vec3::new(-4.3, 4.5, -10.9)];
/// Turret ring of the vehicle, and the mouth of its gun from there.
pub const TURRET: Vec3 = Vec3::new(0.0, 2.12, -0.55);
pub const GUN: Vec3 = Vec3::new(0.0, 0.38, 3.35);

pub fn hovercraft() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let (hull, light, dark) = (srgb(0.36, 0.40, 0.42), srgb(0.46, 0.50, 0.52), srgb(0.08, 0.085, 0.09));
    let glass = srgb(0.08, 0.12, 0.15);
    // Inflated skirt: a bulging ring with vertical folds
    let ring = |y: f32, grow: f32| -> Vec<Vec3> {
        const N: usize = 72;
        (0..N)
            .map(|k| {
                let a = k as f32 / N as f32 * std::f32::consts::TAU;
                let (c, s) = (a.cos(), a.sin());
                // Rounded rectangle
                let p = |v: f32| v.signum() * v.abs().powf(0.38);
                let fold = if k % 2 == 0 { 0.10 } else { -0.06 };
                v3(p(c) * (6.7 + grow + fold), y, p(s) * (11.8 + grow + fold))
            })
            .collect()
    };
    b.skin(&[ring(-0.35, -0.5), ring(0.05, 0.15), ring(0.65, 0.42), ring(1.15, 0.25), ring(1.5, -0.15)], true, true, dark);
    b.rbox(v3(0.0, 1.35, 0.0), v3(13.2, 0.40, 23.2), 0.10, hull);
    // Walls with machinery on both sides of the cargo deck
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 5.35, 2.75, -1.2), v3(2.3, 2.5, 19.0), 0.16, light);
        b.rbox(v3(s * 5.35, 4.15, -4.2), v3(1.7, 0.5, 9.0), 0.10, hull);
        for k in 0..6 {
            b.bx(v3(s * 6.52, 2.9, -8.6 + k as f32 * 2.7), v3(0.06, 0.9, 1.3), dark);
            b.bx(v3(s * 4.18, 2.6, -8.6 + k as f32 * 2.7), v3(0.05, 1.3, 0.10), hull);
        }
        // Thruster on the bow, pylon and duct of the propeller
        b.cyl(v3(s * 5.35, 4.0, 5.3), v3(s * 5.35, 4.7, 5.3), 0.55, 0.50, 14, hull);
        b.cyl(v3(s * 5.35, 4.75, 5.1), v3(s * 5.35, 4.75, 6.4), 0.42, 0.50, 14, dark);
        b.rbox(v3(s * 4.3, 2.4, -10.9), v3(0.7, 2.0, 1.6), 0.10, hull);
        const N: usize = 28;
        let at = |k: usize, r: f32, z: f32| {
            let a = k as f32 / N as f32 * std::f32::consts::TAU;
            v3(s * 4.3 + a.cos() * r, 4.5 + a.sin() * r, z)
        };
        for k in 0..N {
            let mid = at(k, 1.0, 0.0) - v3(s * 4.3, 4.5, 0.0);
            b.quad([at(k, 2.25, -11.7), at(k + 1, 2.25, -11.7), at(k + 1, 2.35, -10.2), at(k, 2.35, -10.2)], light, mid);
            b.quad([at(k, 2.08, -11.7), at(k + 1, 2.08, -11.7), at(k + 1, 2.12, -10.2), at(k, 2.12, -10.2)], dark, -mid);
            b.quad([at(k, 2.12, -10.2), at(k + 1, 2.12, -10.2), at(k + 1, 2.35, -10.2), at(k, 2.35, -10.2)], srgb(0.72, 0.55, 0.12), Vec3::Z);
            b.quad([at(k, 2.08, -11.7), at(k + 1, 2.08, -11.7), at(k + 1, 2.25, -11.7), at(k, 2.25, -11.7)], hull, Vec3::NEG_Z);
        }
        for x in [-0.8f32, 0.8] {
            b.rbox(v3(s * 4.3 + x, 4.5, -12.2), v3(0.08, 3.6, 0.9), 0.02, hull);
        }
    }
    // Cabin on the right side
    b.rbox(v3(-5.35, 4.9, 7.2), v3(2.3, 1.7, 2.6), 0.16, light);
    b.bx(v3(-5.35, 5.15, 8.52), v3(1.9, 0.75, 0.05), glass);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(-5.35 + s * 1.16, 5.15, 7.3), v3(0.04, 0.70, 2.0), glass);
    }
    b.cyl(v3(-5.35, 5.7, 6.6), v3(-5.35, 7.6, 6.6), 0.07, 0.04, 6, dark);
    b.bx(v3(-5.35, 7.0, 6.6), v3(1.3, 0.16, 0.12), light);
    // Machine gun posts
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(5.35, 4.0, 8.0), v3(5.35, 4.9, 8.0), 0.35, 0.10, 10, dark);
    b.cyl(v3(5.35, 4.95, 7.6), v3(5.35, 5.05, 9.4), 0.05, 0.03, 8, dark);
    // Lashing points on the deck
    b.mat(MAT_PLAIN);
    for k in 0..5 {
        for x in [-2.6f32, 0.0, 2.6] {
            b.bx(v3(x, DECK_Y + 0.012, -8.0 + k as f32 * 4.0), v3(0.22, 0.02, 0.22), dark);
        }
    }
    b.mat(MAT_GLOW);
    b.bx(v3(-5.35, 7.66, 6.6), v3(0.14, 0.14, 0.14), [1.0, 0.45, 0.06]);
    b.finish()
}

/// Bow ramp around its hinge, lying flat to +Z.
pub fn ramp() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let (hull, dark) = (srgb(0.40, 0.44, 0.46), srgb(0.12, 0.13, 0.13));
    b.rbox(v3(0.0, -0.06, 2.6), v3(7.6, 0.18, 5.2), 0.04, hull);
    for k in 0..9 {
        b.bx(v3(0.0, 0.05, 0.4 + k as f32 * 0.55), v3(7.0, 0.05, 0.10), dark);
    }
    b.finish()
}

fn green(k: f32) -> Rgb {
    mul_rgb(srgb(0.30, 0.34, 0.26), k)
}

pub fn armor() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CAMO);
    let (rubber, dark) = (srgb(0.055, 0.055, 0.055), srgb(0.06, 0.07, 0.07));
    // Hull: sections from the rear to the wedge of the nose
    let sections: [(f32, f32, f32, f32); 5] = [(-3.45, 0.75, 2.00, 1.22), (-3.30, 0.62, 2.12, 1.30), (1.55, 0.62, 2.12, 1.30), (2.60, 0.68, 1.75, 1.18), (3.55, 1.02, 1.28, 0.98)];
    for w in sections.windows(2) {
        let ring = |(z, low, top, half): (f32, f32, f32, f32)| [v3(half * 0.72, low, z), v3(half, low + (top - low) * 0.45, z), v3(half * 0.80, top, z)];
        let (p, q) = (ring(w[0]), ring(w[1]));
        for s in [-1.0f32, 1.0] {
            let m = |v: Vec3| v3(v.x * s, v.y, v.z);
            b.quad([m(p[0]), m(q[0]), m(q[1]), m(p[1])], green(0.85), v3(s, -0.5, 0.0));
            b.quad([m(p[1]), m(q[1]), m(q[2]), m(p[2])], green(1.0), v3(s, 0.4, 0.0));
        }
        let flip = |v: Vec3| v3(-v.x, v.y, v.z);
        b.quad([p[2], q[2], flip(q[2]), flip(p[2])], green(1.08), v3(0.0, 1.0, 0.3));
        b.quad([p[0], q[0], flip(q[0]), flip(p[0])], green(0.6), Vec3::NEG_Y);
    }
    b.quad([v3(-0.98, 2.0, -3.45), v3(0.98, 2.0, -3.45), v3(0.88, 0.75, -3.45), v3(-0.88, 0.75, -3.45)], green(0.9), Vec3::NEG_Z);
    b.quad([v3(-0.78, 1.28, 3.55), v3(0.78, 1.28, 3.55), v3(0.71, 1.02, 3.55), v3(-0.71, 1.02, 3.55)], green(0.9), Vec3::Z);
    b.mat(MAT_PLAIN);
    for s in [-1.0f32, 1.0] {
        for z in [2.25f32, 0.95, -0.95, -2.25] {
            let c = v3(s * 1.18, 0.55, z);
            b.cyl(c - Vec3::X * 0.17, c + Vec3::X * 0.17, 0.55, 0.55, 18, rubber);
            b.cyl(c + Vec3::X * s * 0.165, c + Vec3::X * s * 0.185, 0.30, 0.27, 12, green(0.8));
            b.bx(v3(s * 1.0, 1.16, z), v3(0.62, 0.05, 1.18), green(0.75));
        }
        b.rbox(v3(s * 1.18, 1.62, -1.6), v3(0.22, 0.34, 1.5), 0.04, green(0.92));
        b.cyl(v3(s * 0.78, 1.42, 3.12), v3(s * 0.78, 1.40, 3.24), 0.10, 0.10, 10, srgb(0.85, 0.84, 0.76));
    }
    // Hatches, periscopes, exhaust and the rear doors
    b.cyl(v3(0.62, 2.10, 1.05), v3(0.62, 2.20, 1.05), 0.36, 0.34, 14, green(0.9));
    b.bx(v3(0.62, 2.20, 1.42), v3(0.40, 0.12, 0.12), dark);
    b.rbox(v3(-0.70, 2.16, 1.0), v3(0.8, 0.10, 1.0), 0.03, green(0.8));
    b.cyl(v3(-1.05, 1.95, 0.2), v3(-1.05, 1.95, -1.0), 0.13, 0.13, 10, srgb(0.16, 0.13, 0.11));
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 0.42, 1.42, -3.47), v3(0.76, 1.0, 0.06), 0.02, green(0.8));
    }
    b.finish()
}

/// Turret around its ring.
pub fn armor_turret() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CAMO);
    let dark = srgb(0.06, 0.065, 0.065);
    b.loft(&[ry(0.0, 0.0, 0.0, 0.85, 1.05, green(0.9)).p(3.0), ry(0.0, 0.42, 0.0, 0.80, 1.00, green(1.0)).p(3.0), ry(0.0, 0.74, -0.10, 0.58, 0.74, green(1.08)).p(3.0)], 18, true, true);
    b.rbox(v3(0.0, 0.38, 1.05), v3(0.46, 0.40, 0.55), 0.06, green(0.9));
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 0.38, 1.2), v3(0.0, 0.38, 3.05), 0.060, 0.045, 12, dark);
    b.cyl(v3(0.0, 0.38, 3.02), v3(0.0, 0.38, 3.32), 0.075, 0.075, 10, dark);
    b.cyl(v3(0.18, 0.36, 1.2), v3(0.18, 0.36, 1.85), 0.025, 0.02, 8, dark);
    b.mat(MAT_PLAIN);
    b.cyl(v3(-0.30, 0.72, -0.15), v3(-0.30, 0.84, -0.15), 0.27, 0.25, 12, green(0.85));
    b.rbox(v3(0.34, 0.86, 0.25), v3(0.26, 0.26, 0.30), 0.04, green(0.8));
    b.bx(v3(0.34, 0.88, 0.41), v3(0.18, 0.14, 0.02), dark);
    for s in [-1.0f32, 1.0] {
        for k in 0..3 {
            let c = v3(s * (0.80 + k as f32 * 0.02), 0.48, 0.42 - k as f32 * 0.17);
            b.cyl(c, c + v3(s * 0.16, 0.12, 0.10), 0.05, 0.05, 8, dark);
        }
    }
    b.cyl(v3(0.45, 0.7, -0.75), v3(0.50, 2.3, -0.95), 0.015, 0.006, 5, dark);
    b.finish()
}

/// Round canopy with its lines. The harness is at the origin.
pub fn parachute() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    const N: usize = 20;
    let at = |k: usize, r: f32, y: f32| {
        let a = k as f32 / N as f32 * std::f32::consts::TAU;
        // Scalloped between the lines
        let r = r * if k % 2 == 0 { 1.0 } else { 0.955 };
        v3(a.cos() * r, y, a.sin() * r)
    };
    let rows = [(3.55f32, 5.6f32), (3.75, 6.3), (3.35, 7.2), (2.35, 8.0), (1.1, 8.45), (0.22, 8.55)];
    for w in rows.windows(2) {
        for k in 0..N {
            let q = [at(k, w[0].0, w[0].1), at(k + 1, w[0].0, w[0].1), at(k + 1, w[1].0, w[1].1), at(k, w[1].0, w[1].1)];
            let out = (q[0] + q[2]) * 0.5 - v3(0.0, 5.6, 0.0);
            let shade = if k / 2 % 2 == 0 { 1.0 } else { 0.86 };
            b.quad(q, mul_rgb(srgb(0.66, 0.68, 0.56), shade), out);
            b.quad(q, mul_rgb(srgb(0.44, 0.46, 0.38), shade), -out);
        }
    }
    b.mat(MAT_PLAIN);
    for k in (0..N).step_by(2) {
        let top = at(k, 3.55, 5.6);
        b.cyl(v3(top.x.signum() * 0.18, 1.75, 0.0), top, 0.012, 0.010, 4, srgb(0.70, 0.70, 0.62));
    }
    b.finish_raw()
}

/// Inside of a tiltrotor seen on its own: floor at `OSPREY_SEATS` height, open to -Z over the ramp.
pub fn cabin() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let (wall, rib, floor, web) = (srgb(0.34, 0.37, 0.35), srgb(0.24, 0.26, 0.25), srgb(0.20, 0.21, 0.21), srgb(0.24, 0.13, 0.10));
    let (w, y0, y1, back, front) = (1.18f32, 0.95f32, 2.95f32, -6.3f32, 5.0f32);
    b.quad([v3(-w, y0, back), v3(w, y0, back), v3(w, y0, front), v3(-w, y0, front)], floor, Vec3::Y);
    b.quad([v3(-w * 0.8, y1, back), v3(w * 0.8, y1, back), v3(w * 0.8, y1, front), v3(-w * 0.8, y1, front)], wall, Vec3::NEG_Y);
    b.quad([v3(-w, y0, front), v3(w, y0, front), v3(w, y1, front), v3(-w, y1, front)], wall, Vec3::NEG_Z);
    for s in [-1.0f32, 1.0] {
        b.quad([v3(s * w, y0, back), v3(s * w, y0, front), v3(s * w, 2.4, front), v3(s * w, 2.4, back)], wall, v3(-s, 0.0, 0.0));
        b.quad([v3(s * w, 2.4, back), v3(s * w, 2.4, front), v3(s * w * 0.8, y1, front), v3(s * w * 0.8, y1, back)], wall, v3(-s, -0.7, 0.0));
        // Folded benches of red webbing, cable for the static lines
        b.bx(v3(s * (w - 0.06), 1.75, -0.6), v3(0.05, 0.55, 9.6), web);
        b.cyl(v3(s * 0.55, 2.72, back), v3(s * 0.55, 2.72, front), 0.012, 0.012, 5, srgb(0.75, 0.75, 0.70));
        b.cyl(v3(s * (w - 0.10), 2.35, back), v3(s * (w - 0.10), 2.35, front), 0.035, 0.035, 6, rib);
    }
    for k in 0..12 {
        let z = back + 0.1 + k as f32 * 1.0;
        for s in [-1.0f32, 1.0] {
            b.bx(v3(s * (w - 0.03), 1.68, z), v3(0.07, 1.46, 0.09), rib);
        }
        b.bx(v3(0.0, y1 - 0.03, z), v3(w * 1.6, 0.07, 0.09), rib);
        b.bx(v3(0.0, y0 + 0.006, z), v3(w * 1.9, 0.012, 0.03), rib);
    }
    // Ramp level with the floor and the frame of the opening
    b.bx_rot(v3(0.0, y0 - 0.12, back - 1.05), v3(w * 1.9, 0.10, 2.2), Quat::from_rotation_x(-0.08), floor);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * (w + 0.02), 1.7, back), v3(0.16, 1.6, 0.16), rib);
        b.bx(v3(s * w * 0.95, y0 + 0.02, back - 1.0), v3(0.05, 0.04, 2.0), srgb(0.80, 0.62, 0.12));
    }
    b.bx(v3(0.0, y1 - 0.05, back), v3(w * 1.9, 0.18, 0.16), rib);
    b.finish_raw()
}
