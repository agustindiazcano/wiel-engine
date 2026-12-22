//! Vehicles that carry soldiers: transport helicopter, its rotor and the assault boat.
//! Noses point to +Z. The helicopter stands on y = 0; y = 0 is the waterline of the boat.

use glam::{Quat, Vec3};

use super::builder::*;
use crate::engine::types::*;

/// Where the feet of each passenger go, the first ones next to the doors.
pub const HELI_SEATS: [Vec3; 10] = [
    Vec3::new(-0.80, 0.98, 0.75), Vec3::new(0.80, 0.98, 0.75), Vec3::new(-0.80, 0.98, -0.30), Vec3::new(0.80, 0.98, -0.30),
    Vec3::new(-0.80, 0.98, -1.35), Vec3::new(0.80, 0.98, -1.35), Vec3::new(-0.80, 0.98, 1.80), Vec3::new(0.80, 0.98, 1.80),
    Vec3::new(-0.80, 0.98, -2.40), Vec3::new(0.80, 0.98, -2.40),
];
pub const HELI_MAST: Vec3 = Vec3::new(0.0, 4.35, -0.2);
pub const HELI_TAIL_ROTOR: Vec3 = Vec3::new(0.34, 5.0, -11.55);
/// Eye of the pilot, just ahead of the glass.
pub const HELI_EYE: Vec3 = Vec3::new(0.0, 2.2, 6.7);
pub const ROTOR_RADIUS: f32 = 8.2;

pub const BOAT_SEATS: [Vec3; 8] = [
    Vec3::new(-0.95, 0.60, 1.5), Vec3::new(0.95, 0.60, 1.5), Vec3::new(-0.95, 0.60, 2.7), Vec3::new(0.95, 0.60, 2.7),
    Vec3::new(-0.95, 0.60, -1.7), Vec3::new(0.95, 0.60, -1.7), Vec3::new(-0.95, 0.60, -2.9), Vec3::new(0.95, 0.60, -2.9),
];
pub const BOAT_HELM: Vec3 = Vec3::new(0.0, 0.60, -0.75);

/// Medium transport helicopter, 18 m long, with both side doors open.
pub fn helicopter() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let hull = srgb(0.40, 0.44, 0.42);
    let dark = srgb(0.25, 0.27, 0.27);
    let inside = srgb(0.20, 0.21, 0.20);
    let soot = srgb(0.10, 0.10, 0.10);
    let glass = srgb(0.12, 0.18, 0.22);
    let yellow = srgb(0.85, 0.66, 0.15);

    // Cabin: belly, floor, roof and the posts between the open doors
    b.loft(&[rz(0.0, 0.76, -3.3, 1.30, 0.28, hull).p(4.0), rz(0.0, 0.72, -2.6, 1.52, 0.34, hull).p(4.5), rz(0.0, 0.72, 2.5, 1.52, 0.34, hull).p(4.5)], 24, true, true);
    b.bx(v3(0.0, 0.95, -0.35), v3(2.94, 0.06, 5.7), dark);
    b.loft(&[rz(0.0, 3.36, -3.3, 1.40, 0.30, hull).p(4.0), rz(0.0, 3.40, -2.6, 1.54, 0.40, hull).p(4.0), rz(0.0, 3.40, 2.4, 1.54, 0.40, hull).p(4.0)], 24, true, true);
    b.bx(v3(0.0, 3.04, -0.35), v3(2.8, 0.05, 5.5), inside);
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 1.44, 2.0, 2.30), v3(0.16, 2.3, 0.45), 0.04, hull);
        b.rbox(v3(s * 1.44, 2.0, -2.75), v3(0.16, 2.3, 1.10), 0.04, hull);
        // Sliding door parked behind the opening, with its window
        b.rbox(v3(s * 1.60, 2.05, -3.05), v3(0.09, 1.95, 1.75), 0.03, mul_rgb(hull, 0.94));
        b.bx(v3(s * 1.65, 2.42, -3.05), v3(0.02, 0.62, 0.95), glass);
        b.bx(v3(s * 1.60, 3.10, -1.1), v3(0.10, 0.08, 5.4), dark);
        b.bx(v3(s * 1.55, 0.98, -0.2), v3(0.10, 0.06, 4.4), yellow);
        // Step under the door
        b.rbox(v3(s * 1.78, 0.52, -0.1), v3(0.36, 0.06, 2.6), 0.02, dark);
    }
    b.bx(v3(0.0, 2.0, -3.2), v3(2.8, 2.2, 0.08), inside);

    // Cockpit: hull below, glass above, framed
    b.loft(
        &[
            rz(0.0, 1.95, 2.35, 1.52, 1.52, hull).p(4.0),
            rz(0.0, 1.88, 3.20, 1.50, 1.44, hull).p(3.6),
            rz(0.0, 1.62, 4.60, 1.26, 1.10, hull).p(3.0),
            rz(0.0, 1.40, 5.70, 0.86, 0.74, hull).p(2.6),
            rz(0.0, 1.28, 6.30, 0.42, 0.38, hull).p(2.2),
            rz(0.0, 1.25, 6.48, 0.10, 0.10, hull),
        ],
        28,
        true,
        true,
    );
    b.mat(MAT_GUNMETAL);
    b.loft(&[rz(0.0, 2.42, 3.02, 1.36, 0.90, glass).p(3.4), rz(0.0, 2.36, 3.70, 1.34, 0.86, glass).p(3.2), rz(0.0, 2.02, 4.75, 1.10, 0.72, glass).p(2.8), rz(0.0, 1.70, 5.55, 0.74, 0.46, glass).p(2.4)], 24, true, true);
    b.mat(MAT_PAINT);
    for (z, y, rx, ry) in [(3.35f32, 2.39f32, 1.37f32, 0.90f32), (4.40, 2.14, 1.20, 0.78)] {
        b.loft(&[rz(0.0, y, z - 0.04, rx, ry, dark).p(3.2), rz(0.0, y - 0.02, z + 0.04, rx, ry, dark).p(3.2)], 24, true, true);
    }
    b.bx_rot(v3(0.0, 2.62, 4.45), v3(0.09, 0.10, 2.5), Quat::from_rotation_x(0.44), dark);

    // Aft body, tail boom, fin and stabilizer
    b.loft(
        &[
            rz(0.0, 1.98, -3.15, 1.50, 1.50, hull).p(4.0),
            rz(0.0, 2.22, -4.40, 1.18, 1.16, hull).p(3.2),
            rz(0.0, 2.62, -5.80, 0.66, 0.70, hull).p(2.6),
            rz(0.0, 2.88, -7.60, 0.42, 0.48, hull),
            rz(0.0, 3.10, -10.6, 0.27, 0.34, hull),
            rz(0.0, 3.20, -11.5, 0.10, 0.16, hull),
        ],
        22,
        true,
        true,
    );
    b.rbox_rot(v3(0.0, 4.10, -11.25), v3(0.20, 2.5, 1.05), Quat::from_rotation_x(-0.42), 0.06, hull);
    b.rbox(v3(0.0, 3.18, -10.75), v3(4.6, 0.11, 0.95), 0.04, hull);
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 2.28, 3.18, -10.75), v3(0.08, 0.60, 1.05), 0.03, dark);
    }
    b.bx(v3(0.0, 2.93, -8.6), v3(0.96, 0.98, 0.42), yellow);

    // Engines, intakes, exhausts and rotor mast
    for s in [-1.0f32, 1.0] {
        b.loft(&[rz(s * 0.78, 3.78, -3.0, 0.34, 0.34, dark), rz(s * 0.78, 3.88, -1.6, 0.54, 0.50, hull).p(2.8), rz(s * 0.78, 3.88, 0.9, 0.54, 0.50, hull).p(2.8), rz(s * 0.78, 3.86, 1.5, 0.44, 0.42, dark)], 16, true, true);
        b.cyl(v3(s * 0.78, 3.86, 1.44), v3(s * 0.78, 3.86, 1.54), 0.36, 0.36, 14, soot);
        b.cyl(v3(s * 0.84, 3.78, -2.8), v3(s * 1.20, 3.92, -3.6), 0.30, 0.34, 12, soot);
    }
    b.loft(&[ry(0.0, 3.70, -0.2, 0.55, 1.30, hull), ry(0.0, 4.05, -0.2, 0.34, 0.60, dark), ry(0.0, 4.18, -0.2, 0.16, 0.16, dark)], 14, false, true);
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 4.0, -0.2), v3(0.0, 4.42, -0.2), 0.12, 0.10, 10, soot);
    b.cyl(v3(0.05, 5.0, -11.55), v3(0.40, 5.0, -11.55), 0.09, 0.07, 8, soot);

    // Landing gear
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(s * 1.30, 1.0, 2.35), v3(s * 1.88, 0.44, 2.35), 0.09, 0.07, 8, dark);
        b.mat(MAT_PLAIN);
        b.cyl(v3(s * 1.74, 0.42, 2.35), v3(s * 2.02, 0.42, 2.35), 0.42, 0.42, 16, soot);
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(s * 1.72, 0.42, 2.35), v3(s * 2.04, 0.42, 2.35), 0.18, 0.18, 10, dark);
    }
    b.cyl(v3(0.0, 2.55, -7.4), v3(0.0, 0.34, -7.9), 0.08, 0.06, 8, dark);
    b.mat(MAT_PLAIN);
    b.cyl(v3(-0.11, 0.32, -7.9), v3(0.11, 0.32, -7.9), 0.32, 0.32, 14, soot);

    // Lights: position lamps, cabin strips and a landing light
    b.mat(MAT_GLOW);
    b.bx(v3(-2.34, 3.18, -10.4), v3(0.10, 0.10, 0.16), [0.10, 1.0, 0.25]);
    b.bx(v3(2.34, 3.18, -10.4), v3(0.10, 0.10, 0.16), [1.0, 0.06, 0.04]);
    b.bx(v3(0.0, 3.00, -0.3), v3(0.16, 0.03, 3.6), [0.9, 0.35, 0.25]);
    b.cyl(v3(0.0, 0.70, 5.30), v3(0.0, 0.76, 5.44), 0.14, 0.14, 10, [1.0, 0.95, 0.80]);
    b.finish()
}

/// Four blades around the origin, turning about +Y. The tail rotor is the same mesh, scaled.
pub fn rotor() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let blade = srgb(0.15, 0.15, 0.16);
    b.cyl(v3(0.0, -0.12, 0.0), v3(0.0, 0.16, 0.0), 0.36, 0.26, 12, srgb(0.28, 0.28, 0.28));
    b.mat(MAT_PLAIN);
    for k in 0..4 {
        let q = Quat::from_rotation_y(k as f32 * std::f32::consts::FRAC_PI_2);
        b.bx_rot(q * v3(0.0, 0.05, 0.9), v3(0.16, 0.10, 1.3), q, srgb(0.30, 0.30, 0.30));
        b.bx_rot(q * v3(0.05, 0.06, 4.5), v3(0.52, 0.045, 6.2), q * Quat::from_rotation_z(0.07), blade);
        b.bx_rot(q * v3(0.05, 0.06, 7.9), v3(0.52, 0.045, 0.6), q * Quat::from_rotation_z(0.07), srgb(0.80, 0.62, 0.12));
    }
    b.finish_raw()
}

/// Rigid assault boat, 10 m long: inflatable collar, console, radar arch and two outboards.
pub fn boat() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let hull = srgb(0.30, 0.34, 0.36);
    let deck = srgb(0.36, 0.37, 0.36);
    let collar = srgb(0.17, 0.19, 0.20);
    let dark = srgb(0.12, 0.13, 0.14);
    b.loft(
        &[
            rz(0.0, 0.02, -4.7, 1.35, 0.52, hull).p(3.4),
            rz(0.0, 0.00, -2.0, 1.45, 0.55, hull).p(3.0),
            rz(0.0, 0.04, 1.5, 1.40, 0.55, hull).p(2.6),
            rz(0.0, 0.22, 3.6, 0.98, 0.48, hull).p(2.2),
            rz(0.0, 0.50, 4.9, 0.42, 0.34, hull),
            rz(0.0, 0.66, 5.4, 0.10, 0.12, hull),
        ],
        22,
        true,
        true,
    );
    b.mat(MAT_PLAIN);
    b.bx(v3(0.0, 0.55, -1.2), v3(2.7, 0.08, 6.9), deck);
    b.bx(v3(0.0, 0.56, 2.9), v3(2.0, 0.08, 1.6), deck);
    b.mat(MAT_CLOTH);
    // Collar: one tube around the bow, open at the stern
    let side = |s: f32| [v3(s * 1.55, 0.62, -4.9), v3(s * 1.58, 0.62, -1.0), v3(s * 1.52, 0.66, 2.0), v3(s * 1.10, 0.76, 3.9), v3(s * 0.45, 0.90, 5.2)];
    let mut path: Vec<Vec3> = side(-1.0).to_vec();
    path.push(v3(0.0, 0.95, 5.5));
    path.extend(side(1.0).iter().rev());
    b.tube(&path, 0.33, 0.33, 14, collar);
    // Console with wheel and windscreen
    b.mat(MAT_PAINT);
    b.rbox(v3(0.0, 1.10, 0.05), v3(0.95, 1.05, 0.70), 0.08, hull);
    b.bx_rot(v3(0.0, 1.86, 0.22), v3(0.98, 0.55, 0.04), Quat::from_rotation_x(-0.35), srgb(0.15, 0.22, 0.26));
    b.cyl(v3(0.0, 1.42, -0.34), v3(0.0, 1.46, -0.42), 0.22, 0.22, 14, dark);
    // Arch with radar and lights
    b.mat(MAT_GUNMETAL);
    for s in [-1.0f32, 1.0] {
        b.tube(&[v3(s * 1.25, 0.70, -4.1), v3(s * 1.20, 2.50, -4.4), v3(s * 0.70, 2.85, -4.45)], 0.055, 0.055, 8, dark);
        for z in [-3.3f32, -2.2, 1.0, 2.2] {
            b.cyl(v3(s * 1.38, 0.75, z), v3(s * 1.38, 1.35, z), 0.028, 0.028, 6, dark);
        }
        b.cyl(v3(s * 1.38, 1.35, -3.3), v3(s * 1.38, 1.35, 2.2), 0.028, 0.028, 6, dark);
        // Outboards
        b.mat(MAT_PAINT);
        b.rbox(v3(s * 0.55, 1.02, -5.10), v3(0.52, 0.80, 0.75), 0.12, dark);
        b.rbox(v3(s * 0.55, 0.20, -5.05), v3(0.18, 1.10, 0.30), 0.05, dark);
        b.mat(MAT_GUNMETAL);
    }
    b.cyl(v3(-0.72, 2.85, -4.45), v3(0.72, 2.85, -4.45), 0.055, 0.055, 8, dark);
    b.mat(MAT_PAINT);
    b.cyl(v3(0.0, 2.92, -4.45), v3(0.0, 3.16, -4.45), 0.34, 0.30, 16, srgb(0.75, 0.76, 0.74));
    // Bow gun
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 0.62, 3.7), v3(0.0, 1.35, 3.7), 0.06, 0.05, 8, dark);
    b.rbox(v3(0.0, 1.42, 3.75), v3(0.14, 0.18, 0.75), 0.03, dark);
    b.cyl(v3(0.0, 1.45, 4.1), v3(0.0, 1.45, 5.1), 0.035, 0.03, 8, dark);
    b.mat(MAT_GLOW);
    b.bx(v3(0.62, 2.93, -4.40), v3(0.10, 0.08, 0.10), [1.0, 0.06, 0.04]);
    b.bx(v3(-0.62, 2.93, -4.40), v3(0.10, 0.08, 0.10), [0.10, 1.0, 0.25]);
    b.finish()
}
