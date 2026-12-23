//! Fighter that takes off and lands vertically, with its moving parts apart. Nose to +Z, wheels
//! on y = 0.

use glam::{Quat, Vec3};

use toaster_engine::mesh::builder::*;
use toaster_engine::types::*;

/// Hinge of the exhaust nozzle, which points to -Z in flight and down to hover.
pub const NOZZLE: Vec3 = Vec3::new(0.0, 2.05, -5.75);
/// Hinge of the door over the lift fan, behind the cockpit.
pub const FAN_DOOR: Vec3 = Vec3::new(0.0, 3.02, 0.35);
/// Missile rails under the wings.
pub const RAILS: [Vec3; 4] = [Vec3::new(2.5, 1.62, -1.6), Vec3::new(-2.5, 1.62, -1.6), Vec3::new(3.7, 1.72, -2.0), Vec3::new(-3.7, 1.72, -2.0)];

/// Flat panel between a root and a tip edge, both given front to back.
fn panel(b: &mut MeshBuilder, root: [Vec3; 2], tip: [Vec3; 2], thick: Vec3, col: Rgb) {
    let (t, h) = (thick * 0.5, thick.normalize());
    let up = [root[0] + t, tip[0] + t * 0.5, tip[1] + t * 0.5, root[1] + t];
    let low = [root[0] - t, tip[0] - t * 0.5, tip[1] - t * 0.5, root[1] - t];
    b.quad(up, col, h);
    b.quad(low, mul_rgb(col, 0.86), -h);
    let middle = (root[0] + root[1] + tip[0] + tip[1]) * 0.25;
    for k in 0..4 {
        let m = (k + 1) % 4;
        let q = [up[k], up[m], low[m], low[k]];
        b.quad(q, mul_rgb(col, 0.92), (q[0] + q[1] + q[2] + q[3]) * 0.25 - middle);
    }
}

pub fn body() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let (grey, light, dark) = (srgb(0.40, 0.43, 0.46), srgb(0.50, 0.53, 0.56), srgb(0.25, 0.27, 0.29));
    b.loft(
        &[
            rz(0.0, 2.05, -5.7, 0.95, 0.86, dark).p(2.6),
            rz(0.0, 2.08, -4.2, 1.45, 0.95, grey).p(3.0),
            rz(0.0, 2.05, -1.0, 1.75, 0.98, grey).p(3.4),
            rz(0.0, 2.05, 1.8, 1.62, 0.96, grey).p(3.2),
            rz(0.0, 2.05, 4.0, 1.02, 0.84, grey).p(2.6),
            rz(0.0, 1.98, 6.0, 0.62, 0.56, grey).p(2.3),
            rz(0.0, 1.92, 7.4, 0.28, 0.27, light),
            rz(0.0, 1.90, 8.1, 0.03, 0.03, light),
        ],
        26,
        true,
        true,
    );
    // Spine behind the cockpit and the canopy
    b.loft(&[rz(0.0, 2.85, -3.6, 0.35, 0.15, grey), rz(0.0, 2.92, -1.6, 0.72, 0.34, grey).p(2.6), rz(0.0, 2.92, 1.2, 0.74, 0.36, grey).p(2.6), rz(0.0, 2.86, 2.2, 0.56, 0.34, grey)], 16, true, true);
    b.mat(MAT_GUNMETAL);
    b.blob(v3(0.0, 2.72, 3.55), v3(0.50, 0.58, 1.65), 2.0, Quat::from_rotation_x(0.09), 18, srgb(0.16, 0.15, 0.10));
    b.mat(MAT_PLAIN);
    // Hole of the lift fan, seen when its door opens
    b.cyl(v3(0.0, 3.24, 1.0), v3(0.0, 3.29, 1.0), 0.60, 0.60, 18, srgb(0.03, 0.03, 0.03));
    for s in [-1.0f32, 1.0] {
        // Diverterless intakes
        b.rbox_rot(v3(s * 1.42, 2.10, 2.35), v3(0.78, 1.25, 1.9), Quat::from_rotation_y(-s * 0.10), 0.16, grey);
        b.bx_rot(v3(s * 1.50, 2.12, 3.32), v3(0.58, 1.02, 0.06), Quat::from_rotation_y(-s * 0.30), srgb(0.03, 0.03, 0.03));
        // Wing, tailplane and canted fin
        panel(&mut b, [v3(s * 1.4, 2.15, 1.5), v3(s * 1.4, 2.15, -3.7)], [v3(s * 5.35, 2.05, -1.35), v3(s * 5.35, 2.05, -2.75)], v3(0.0, 0.20, 0.0), light);
        panel(&mut b, [v3(s * 1.1, 2.10, -4.3), v3(s * 1.1, 2.10, -6.6)], [v3(s * 3.35, 2.05, -5.9), v3(s * 3.35, 2.05, -7.2)], v3(0.0, 0.12, 0.0), light);
        panel(&mut b, [v3(s * 1.15, 2.75, -3.6), v3(s * 1.15, 2.75, -6.0)], [v3(s * 2.05, 4.75, -5.3), v3(s * 2.05, 4.75, -6.5)], v3(s * 0.11, -0.05, 0.0), grey);
        b.rbox(v3(s * 1.05, 2.35, -5.1), v3(0.5, 0.7, 2.0), 0.10, grey);
        // Dull star on the wing and a stripe on the fin
        b.bx(v3(s * 3.4, 2.225, -1.6), v3(0.9, 0.02, 0.24), dark);
        b.bx(v3(s * 3.4, 2.225, -1.6), v3(0.24, 0.022, 0.9), dark);
        // Rails with their missiles are drawn apart; these are the pylons
        for x in [2.5f32, 3.7] {
            b.rbox(v3(s * x, 1.90, -1.5 - (x - 2.5) * 0.35), v3(0.10, 0.36, 1.3), 0.03, dark);
        }
    }
    b.mat(MAT_GLOW);
    b.bx(v3(5.40, 2.05, -1.7), v3(0.06, 0.08, 0.25), [1.0, 0.06, 0.04]);
    b.bx(v3(-5.40, 2.05, -1.7), v3(0.06, 0.08, 0.25), [0.10, 1.0, 0.25]);
    b.finish()
}

/// Round exhaust around its hinge.
pub fn nozzle() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (metal, soot) = (srgb(0.30, 0.29, 0.28), srgb(0.04, 0.04, 0.04));
    b.blob(Vec3::ZERO, v3(0.78, 0.78, 0.78), 2.0, Quat::IDENTITY, 16, metal);
    b.loft(&[rz(0.0, 0.0, 0.1, 0.76, 0.76, metal), rz(0.0, 0.0, -0.9, 0.70, 0.70, metal), rz(0.0, 0.0, -1.55, 0.54, 0.54, mul_rgb(metal, 0.7))], 20, true, true);
    b.cyl(v3(0.0, 0.0, -1.54), v3(0.0, 0.0, -1.58), 0.46, 0.46, 18, soot);
    for k in 0..12 {
        let q = Quat::from_rotation_z(k as f32 * 0.5236);
        b.bx_rot(q * v3(0.0, 0.63, -1.2), v3(0.05, 0.05, 0.7), q * Quat::from_rotation_x(0.22), mul_rgb(metal, 0.6));
    }
    b.finish()
}

/// The three wheels and their legs.
pub fn gear() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (leg, tire) = (srgb(0.62, 0.63, 0.62), srgb(0.05, 0.05, 0.05));
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(s * 1.25, 1.5, -1.9), v3(s * 1.75, 0.38, -2.0), 0.09, 0.08, 8, leg);
        b.cyl(v3(s * 1.68, 0.38, -2.0), v3(s * 1.98, 0.38, -2.0), 0.38, 0.38, 16, tire);
        b.bx_rot(v3(s * 1.55, 1.05, -1.4), v3(0.05, 0.75, 1.0), Quat::from_rotation_z(s * 0.35), srgb(0.50, 0.53, 0.56));
        b.cyl(v3(s * 0.06, 0.28, 4.6), v3(s * 0.20, 0.28, 4.6), 0.28, 0.28, 14, tire);
    }
    b.cyl(v3(0.0, 1.4, 4.4), v3(0.0, 0.28, 4.6), 0.08, 0.06, 8, leg);
    b.finish()
}
