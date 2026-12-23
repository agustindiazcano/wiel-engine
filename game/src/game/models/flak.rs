//! Old anti-aircraft guns: a twin 23 mm mount, a heavy cannon and a rocket truck. Bases stand on
//! y = 0 facing +Z; the part that aims turns around its pivot.

use glam::{Quat, Vec3};

use toaster_engine::mesh::builder::*;
use toaster_engine::types::*;

pub const TWIN_PIVOT: Vec3 = Vec3::new(0.0, 1.15, 0.0);
/// Mouths of the two barrels, from the pivot.
pub const TWIN_MUZZLES: [Vec3; 2] = [Vec3::new(0.28, 0.12, 2.75), Vec3::new(-0.28, 0.12, 2.75)];
pub const HEAVY_PIVOT: Vec3 = Vec3::new(0.0, 1.85, 0.0);
pub const HEAVY_MUZZLE: Vec3 = Vec3::new(0.0, 0.0, 5.9);
pub const TRUCK_PIVOT: Vec3 = Vec3::new(0.0, 2.25, -2.1);
/// Columns and rows of the rocket pod, the distance between tubes and their length.
pub const TUBES: (usize, usize) = (8, 5);
pub const TUBE_STEP: f32 = 0.24;
pub const TUBE_LEN: f32 = 3.1;

fn olive(k: f32) -> Rgb {
    mul_rgb(srgb(0.36, 0.39, 0.23), k)
}

const STEEL: [f32; 3] = [0.035, 0.036, 0.034];

fn wheel(b: &mut MeshBuilder, c: Vec3, r: f32, w: f32) {
    b.cyl(c - Vec3::X * w * 0.5, c + Vec3::X * w * 0.5, r, r, 16, srgb(0.07, 0.07, 0.07));
    b.cyl(c - Vec3::X * (w * 0.5 + 0.01), c + Vec3::X * (w * 0.5 + 0.01), r * 0.55, r * 0.55, 12, olive(0.9));
}

pub fn twin_base() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    b.cyl(v3(0.0, 0.16, 0.0), v3(0.0, 0.34, 0.0), 0.95, 0.85, 18, olive(0.9));
    b.cyl(v3(0.0, 0.34, 0.0), v3(0.0, 0.85, 0.0), 0.34, 0.28, 14, olive(0.8));
    for k in 0..3 {
        let q = Quat::from_rotation_y(k as f32 * 2.094);
        b.bx_rot(q * v3(0.0, 0.14, 1.15), v3(0.16, 0.12, 1.3), q, olive(0.8));
        b.cyl(q * v3(0.0, 0.0, 1.75), q * v3(0.0, 0.18, 1.75), 0.22, 0.12, 10, olive(0.7));
    }
    // Wheels folded flat beside the platform
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 0.8, 0.75, 0.0), v3(0.08, 1.1, 0.5), 0.03, olive(0.95));
        wheel(&mut b, v3(s * 1.05, 0.42, -0.75), 0.42, 0.18);
    }
    b.finish()
}

pub fn twin_cradle() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    b.rbox(v3(0.0, 0.0, -0.1), v3(0.9, 0.34, 1.1), 0.05, olive(0.85));
    for s in [-1.0f32, 1.0] {
        let x = s * 0.28;
        b.rbox(v3(x, 0.12, 0.05), v3(0.17, 0.24, 1.3), 0.03, STEEL);
        b.cyl(v3(x, 0.12, 0.6), v3(x, 0.12, 2.35), 0.050, 0.038, 10, STEEL);
        b.cyl(v3(x, 0.12, 2.30), v3(x, 0.12, 2.72), 0.040, 0.085, 10, STEEL);
        b.mat(MAT_PAINT);
        b.rbox(v3(s * 0.66, 0.12, 0.05), v3(0.34, 0.46, 0.62), 0.05, olive(1.0));
        b.mat(MAT_GUNMETAL);
    }
    // Seats, sight and hand wheels
    b.rbox(v3(0.36, -0.40, -1.05), v3(0.38, 0.07, 0.36), 0.03, STEEL);
    b.rbox(v3(-0.36, -0.40, -1.05), v3(0.38, 0.07, 0.36), 0.03, STEEL);
    b.bx(v3(0.0, -0.25, -0.85), v3(0.9, 0.06, 0.06), olive(0.7));
    b.rbox(v3(0.30, 0.50, -0.40), v3(0.20, 0.22, 0.34), 0.03, olive(0.8));
    b.bx(v3(0.30, 0.66, -0.20), v3(0.02, 0.24, 0.02), STEEL);
    b.finish()
}

pub fn heavy_base() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    for k in 0..4 {
        let q = Quat::from_rotation_y(k as f32 * std::f32::consts::FRAC_PI_2 + 0.785);
        b.rbox_rot(q * v3(0.0, 0.32, 1.7), v3(0.34, 0.28, 2.8), q, 0.05, olive(0.85));
        b.cyl(q * v3(0.0, 0.0, 3.0), q * v3(0.0, 0.45, 3.0), 0.42, 0.20, 12, olive(0.7));
    }
    b.cyl(v3(0.0, 0.3, 0.0), v3(0.0, 0.75, 0.0), 1.15, 0.95, 20, olive(0.9));
    b.cyl(v3(0.0, 0.75, 0.0), v3(0.0, 1.25, 0.0), 0.70, 0.60, 16, olive(0.8));
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 0.62, 1.45, -0.1), v3(0.14, 1.1, 0.9), 0.04, olive(0.95));
    }
    // Shells ready beside the gun
    b.mat(MAT_GUNMETAL);
    for k in 0..6 {
        let c = v3(2.0 + (k % 3) as f32 * 0.22, 0.10 + (k / 3) as f32 * 0.19, -1.6);
        b.cyl(c, c + v3(0.0, 0.0, 0.85), 0.085, 0.085, 8, srgb(0.62, 0.46, 0.18));
        b.cyl(c + v3(0.0, 0.0, 0.85), c + v3(0.0, 0.0, 1.10), 0.075, 0.01, 8, srgb(0.30, 0.32, 0.22));
    }
    b.finish()
}

pub fn heavy_cradle() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let tube = olive(0.75);
    b.rbox(v3(0.0, -0.05, -0.5), v3(0.62, 0.60, 2.0), 0.08, olive(0.9));
    b.cyl(v3(0.0, 0.0, 0.4), v3(0.0, 0.0, 2.2), 0.19, 0.16, 14, tube);
    b.cyl(v3(0.0, 0.0, 2.2), v3(0.0, 0.0, 5.4), 0.13, 0.095, 14, tube);
    b.cyl(v3(0.0, 0.0, 5.35), v3(0.0, 0.0, 5.85), 0.17, 0.17, 12, STEEL);
    b.cyl(v3(0.0, 0.30, -0.3), v3(0.0, 0.30, 1.7), 0.09, 0.09, 10, olive(1.0));
    b.rbox(v3(0.0, 0.0, -1.55), v3(0.46, 0.50, 0.42), 0.05, STEEL);
    b.mat(MAT_PAINT);
    // Shield in two leaves around the barrel
    for s in [-1.0f32, 1.0] {
        b.bx_rot(v3(s * 0.82, 0.15, 0.85), v3(1.15, 1.45, 0.05), Quat::from_rotation_y(s * 0.28), olive(1.0));
        b.rbox(v3(s * 0.75, -0.5, -0.9), v3(0.42, 0.08, 0.42), 0.03, STEEL);
    }
    b.finish()
}

/// Six-wheel truck, cab forward.
pub fn truck_base() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let glass = srgb(0.10, 0.13, 0.14);
    b.rbox(v3(0.0, 1.05, -0.4), v3(1.0, 0.30, 7.4), 0.05, olive(0.6));
    for z in [2.55f32, -1.55, -2.95] {
        for s in [-1.0f32, 1.0] {
            wheel(&mut b, v3(s * 0.98, 0.58, z), 0.58, 0.36);
        }
    }
    // Hood, cab and bumper
    b.rbox(v3(0.0, 1.60, 3.05), v3(1.35, 0.80, 1.45), 0.14, olive(1.0));
    b.rbox(v3(0.0, 1.22, 2.55), v3(2.35, 0.16, 1.5), 0.06, olive(0.9));
    b.rbox(v3(0.0, 1.70, 1.40), v3(2.25, 1.15, 1.75), 0.10, olive(1.0));
    b.rbox(v3(0.0, 2.55, 1.32), v3(2.10, 0.75, 1.50), 0.12, olive(0.95));
    b.bx(v3(0.0, 2.55, 2.08), v3(1.80, 0.50, 0.04), glass);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 1.055, 2.55, 1.35), v3(0.03, 0.46, 0.95), glass);
        b.cyl(v3(s * 0.82, 1.45, 3.78), v3(s * 0.82, 1.45, 3.84), 0.15, 0.15, 12, srgb(0.85, 0.84, 0.74));
    }
    b.rbox(v3(0.0, 0.95, 3.95), v3(2.3, 0.26, 0.16), 0.04, olive(0.7));
    for k in 0..5 {
        b.bx(v3(-0.44 + k as f32 * 0.22, 1.60, 3.79), v3(0.07, 0.50, 0.03), STEEL);
    }
    // Bed and the turntable of the launcher
    b.rbox(v3(0.0, 1.35, -2.05), v3(2.3, 0.22, 3.6), 0.05, olive(0.85));
    b.cyl(v3(0.0, 1.45, -2.1), v3(0.0, 1.80, -2.1), 0.75, 0.65, 16, olive(0.8));
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 0.45, 1.98, -2.1), v3(0.12, 0.62, 0.7), 0.03, olive(0.9));
    }
    b.finish()
}

pub fn truck_pod() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (cols, rows) = TUBES;
    let (w, h) = (cols as f32 * TUBE_STEP, rows as f32 * TUBE_STEP);
    for i in 0..cols {
        for j in 0..rows {
            let c = v3((i as f32 + 0.5) * TUBE_STEP - w * 0.5, (j as f32 + 0.5) * TUBE_STEP + 0.1, 0.0);
            b.cyl(c - Vec3::Z * TUBE_LEN * 0.5, c + Vec3::Z * TUBE_LEN * 0.5, 0.108, 0.108, 8, olive(0.95));
            for s in [-1.0f32, 1.0] {
                b.cyl(c + Vec3::Z * s * TUBE_LEN * 0.5, c + Vec3::Z * s * (TUBE_LEN * 0.5 + 0.012), 0.085, 0.085, 8, srgb(0.03, 0.03, 0.03));
            }
        }
    }
    for z in [-1.1f32, 0.0, 1.1] {
        b.rbox(v3(0.0, h * 0.5 + 0.1, z), v3(w + 0.10, h + 0.10, 0.12), 0.02, olive(0.75));
    }
    b.rbox(v3(0.0, 0.03, 0.0), v3(w * 0.7, 0.16, 2.0), 0.03, olive(0.7));
    b.finish()
}
