//! Combat quadcopters that escort the player, and their missile. Nose +Z, origin at the hull
//! center. `MUZZLE` and `TUBE` are shared with `game::drones`.

use glam::{Quat, Vec3};

use toaster_engine::mesh::builder::*;
use toaster_engine::types::*;

fn airframe(b: &mut MeshBuilder, hull: Rgb, eye: Rgb) {
    let dark = srgb(0.16, 0.17, 0.18);
    b.mat(MAT_PAINT);
    b.loft(
        &[rz(0.0, 0.0, -0.34, 0.10, 0.06, hull).p(3.2), rz(0.0, 0.01, -0.22, 0.17, 0.095, hull).p(3.2), rz(0.0, 0.01, 0.14, 0.17, 0.095, hull).p(3.2), rz(0.0, -0.01, 0.30, 0.10, 0.07, hull).p(3.0), rz(0.0, -0.01, 0.34, 0.05, 0.04, hull)],
        20,
        true,
        true,
    );
    b.mat(MAT_MOLDED);
    b.rbox(Vec3::new(0.0, 0.11, -0.06), Vec3::new(0.16, 0.035, 0.26), 0.012, dark);
    b.cyl(Vec3::new(0.05, 0.12, -0.18), Vec3::new(0.05, 0.27, -0.22), 0.005, 0.003, 6, dark);
    for (sx, sz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let hub = Vec3::new(sx * 0.43, 0.075, sz * 0.36);
        b.mat(MAT_GUNMETAL);
        b.cyl(Vec3::new(sx * 0.13, 0.02, sz * 0.13), hub - Vec3::Y * 0.02, 0.026, 0.020, 10, dark);
        b.cyl(hub - Vec3::Y * 0.06, hub + Vec3::Y * 0.035, 0.036, 0.030, 14, dark);
        // Ducted fan: guard ring and blades
        b.mat(MAT_MOLDED);
        let ring = |y: f32, r: f32| ry(hub.x, hub.y + y, hub.z, r, r, hull);
        b.loft(&[ring(-0.025, 0.232), ring(-0.025, 0.246), ring(0.030, 0.246), ring(0.030, 0.232), ring(-0.025, 0.232)], 24, false, false);
        for k in 0..3 {
            let q = Quat::from_rotation_y(k as f32 * 2.094 + sx * 0.4 + sz) * Quat::from_rotation_x(0.22);
            b.bx_rot(hub + Vec3::Y * 0.028 + q * Vec3::X * 0.115, Vec3::new(0.20, 0.006, 0.034), q, dark);
        }
        b.mat(MAT_GLOW);
        b.blob(hub + Vec3::new(0.0, -0.066, 0.0), Vec3::splat(0.014), 2.0, Quat::IDENTITY, 8, if sx > 0.0 { [1.0, 0.12, 0.08] } else { [0.15, 1.0, 0.30] });
    }
    // Sensor ball
    b.mat(MAT_ANODIZED);
    b.blob(Vec3::new(0.0, -0.085, 0.22), Vec3::splat(0.068), 2.0, Quat::IDENTITY, 16, dark);
    b.mat(MAT_GLOW);
    b.blob(Vec3::new(0.0, -0.085, 0.278), Vec3::new(0.026, 0.026, 0.016), 2.0, Quat::IDENTITY, 10, eye);
}

pub const MUZZLE: Vec3 = Vec3::new(0.0, -0.19, 0.56);
/// Mouth of the right missile tube; the left one mirrors it.
pub const TUBE: Vec3 = Vec3::new(-0.25, -0.10, 0.32);

pub fn gun() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    airframe(&mut b, srgb(0.36, 0.40, 0.33), [0.35, 0.85, 1.0]);
    let steel = srgb(0.20, 0.20, 0.21);
    b.mat(MAT_ANODIZED);
    b.rbox(Vec3::new(0.0, -0.15, 0.02), Vec3::new(0.09, 0.10, 0.26), 0.014, steel);
    b.rbox(Vec3::new(0.09, -0.16, -0.02), Vec3::new(0.09, 0.12, 0.13), 0.014, srgb(0.34, 0.36, 0.26));
    for k in 0..3 {
        let a = k as f32 * 2.094 + 0.52;
        let o = Vec3::new(a.cos() * 0.022, MUZZLE.y + a.sin() * 0.022, 0.0);
        b.cyl(o + Vec3::Z * 0.10, o + Vec3::Z * (MUZZLE.z - 0.01), 0.012, 0.012, 8, steel);
    }
    for z in [0.24f32, 0.50] {
        b.cyl(Vec3::new(0.0, MUZZLE.y, z), Vec3::new(0.0, MUZZLE.y, z + 0.03), 0.042, 0.042, 14, steel);
    }
    b.finish_raw()
}

pub fn missile_carrier() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    airframe(&mut b, srgb(0.45, 0.38, 0.27), [1.0, 0.42, 0.12]);
    let pod = srgb(0.30, 0.31, 0.27);
    for s in [-1.0f32, 1.0] {
        let c = Vec3::new(s * -TUBE.x, TUBE.y, 0.0);
        b.mat(MAT_PAINT);
        b.rbox(c + Vec3::new(-s * 0.07, 0.04, 0.0), Vec3::new(0.12, 0.03, 0.16), 0.008, pod);
        b.rbox(c, Vec3::new(0.13, 0.13, 0.62), 0.02, pod);
        b.mat(MAT_PLAIN);
        for (dx, dy) in [(-0.03f32, -0.03f32), (0.03, -0.03), (-0.03, 0.03), (0.03, 0.03)] {
            let p = c + Vec3::new(dx, dy, 0.31);
            b.cyl(p, p + Vec3::Z * 0.004, 0.025, 0.025, 12, srgb(0.06, 0.06, 0.06));
            b.cyl(p, p + Vec3::Z * 0.030, 0.017, 0.003, 10, srgb(0.75, 0.18, 0.12));
        }
    }
    b.finish_raw()
}

/// Guided missile, 50 cm.
pub fn missile() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let white = srgb(0.80, 0.80, 0.76);
    b.loft(&[rz(0.0, 0.0, -0.25, 0.022, 0.022, white), rz(0.0, 0.0, 0.16, 0.028, 0.028, white), rz(0.0, 0.0, 0.22, 0.020, 0.020, srgb(0.75, 0.18, 0.12)), rz(0.0, 0.0, 0.27, 0.003, 0.003, srgb(0.75, 0.18, 0.12))], 14, true, true);
    for k in 0..4 {
        let q = Quat::from_rotation_z(k as f32 * std::f32::consts::FRAC_PI_2 + 0.785);
        b.bx_rot(q * Vec3::Y * 0.05 - Vec3::Z * 0.20, Vec3::new(0.005, 0.07, 0.08), q, srgb(0.25, 0.26, 0.24));
    }
    b.mat(MAT_GLOW);
    b.cyl(Vec3::new(0.0, 0.0, -0.33), Vec3::new(0.0, 0.0, -0.25), 0.006, 0.020, 10, [1.0, 0.62, 0.22]);
    b.finish_raw()
}
