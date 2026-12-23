//! Marine body parts. Skeleton dimensions are shared with `game::soldier` (two-bone IK).
//! Facing +Z, +Y up, so the anatomical right side is -X.

use glam::Quat;

use toaster_engine::mesh::builder::*;
use toaster_engine::types::*;

/// Upper arm: shoulder -> elbow. Forearm: elbow -> wrist, plus the palm offset.
pub const UPPER_ARM: f32 = 0.29;
pub const FOREARM: f32 = 0.26;
pub const PALM: f32 = 0.07;
/// Thigh: hip -> knee. Shin: knee -> ankle, plus boot height.
pub const THIGH: f32 = 0.42;
pub const SHIN: f32 = 0.41;
pub const BOOT: f32 = 0.09;

fn cloth() -> Rgb {
    srgb(0.46, 0.47, 0.36)
}
fn vest() -> Rgb {
    srgb(0.41, 0.38, 0.28)
}
fn webbing() -> Rgb {
    srgb(0.32, 0.30, 0.22)
}
fn black() -> Rgb {
    srgb(0.15, 0.15, 0.16)
}
fn leather() -> Rgb {
    srgb(0.38, 0.30, 0.21)
}

/// Torso, plate carrier, pouches, pack and belt. Origin at the hip center (y = 0.92 standing).
pub fn body() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CAMO);
    let c = cloth();
    // Pelvis + combat shirt
    b.loft(
        &[
            ry(0.0, -0.13, -0.005, 0.110, 0.095, c),
            ry(0.0, -0.06, -0.005, 0.162, 0.118, c),
            ry(0.0, 0.03, 0.0, 0.156, 0.112, c),
            ry(0.0, 0.14, 0.004, 0.146, 0.104, c),
            ry(0.0, 0.26, 0.008, 0.166, 0.116, c),
            ry(0.0, 0.38, 0.004, 0.186, 0.118, c),
            ry(0.0, 0.46, -0.004, 0.172, 0.102, c),
            ry(0.0, 0.515, -0.010, 0.112, 0.080, c),
            ry(0.0, 0.545, -0.010, 0.070, 0.068, c),
        ],
        18,
        true,
        false,
    );
    // Collar
    b.loft(&[ry(0.0, 0.52, -0.008, 0.078, 0.076, c), ry(0.0, 0.565, 0.0, 0.070, 0.072, c), ry(0.0, 0.560, 0.0, 0.058, 0.060, mul_rgb(c, 0.4))], 14, false, false);

    b.mat(MAT_CLOTH);
    let v = vest();
    let w = webbing();
    // Cummerbund wrapping the ribs
    b.loft(
        &[
            ry(0.0, 0.125, 0.004, 0.158, 0.120, w),
            ry(0.0, 0.135, 0.004, 0.168, 0.130, v).p(2.4),
            ry(0.0, 0.275, 0.006, 0.182, 0.136, v).p(2.4),
            ry(0.0, 0.290, 0.006, 0.172, 0.124, w),
        ],
        18,
        false,
        false,
    );
    // Front / back plates: curved cushions with a chamfered shooter cut
    let m = b.mark();
    b.blob(v3(0.0, 0.295, 0.128), v3(0.142, 0.172, 0.040), 4.2, Quat::IDENTITY, 20, v);
    b.blob(v3(0.0, 0.295, -0.120), v3(0.142, 0.178, 0.036), 4.2, Quat::IDENTITY, 20, v);
    b.sculpt(m, |p, _| {
        let up = smooth(0.36, 0.47, p.y);
        v3(p.x * (1.0 - 0.30 * up), p.y, p.z * (1.0 - 0.10 * up) - p.z.signum() * p.x * p.x * 1.1)
    });
    // Shoulder straps with quick-release buckles
    for s in [-1.0f32, 1.0] {
        let path = [v3(s * 0.088, 0.43, 0.142), v3(s * 0.098, 0.505, 0.090), v3(s * 0.104, 0.525, 0.010), v3(s * 0.100, 0.505, -0.075), v3(s * 0.090, 0.43, -0.140)];
        for k in 0..path.len() - 1 {
            let (a, e) = (path[k], path[k + 1]);
            let d = e - a;
            let q = Quat::from_rotation_arc(glam::Vec3::Z, d.normalize());
            b.rbox_rot((a + e) * 0.5, v3(0.058, 0.020, d.length() + 0.014), q, 0.007, v);
        }
        b.mat(MAT_PLAIN);
        b.rbox(v3(s * 0.089, 0.440, 0.158), v3(0.050, 0.030, 0.014), 0.004, black());
        b.mat(MAT_CLOTH);
    }
    // MOLLE webbing rows
    for row in 0..3 {
        let y = 0.392 - row as f32 * 0.034;
        b.rbox(v3(0.0, y, 0.166 - row as f32 * 0.0005), v3(0.170, 0.017, 0.007), 0.003, w);
        b.rbox(v3(0.0, y - 0.02, -0.156), v3(0.190, 0.017, 0.007), 0.003, w);
    }
    // Unit patch
    b.rbox(v3(0.0, 0.418, 0.160), v3(0.085, 0.024, 0.008), 0.002, srgb(0.20, 0.20, 0.17));
    // Triple magazine pouches: open tops, visible magazines, bungee retention
    for k in -1..=1 {
        let x = k as f32 * 0.082;
        let z = 0.182 - x * x * 1.3;
        let q = Quat::from_rotation_y(x * 1.9);
        b.rbox_rot(v3(x, 0.205, z), v3(0.072, 0.130, 0.040), q, 0.009, v);
        b.rbox_rot(v3(x, 0.232, z + 0.021), v3(0.074, 0.014, 0.005), q, 0.002, w);
        b.mat(MAT_PLAIN);
        b.rbox_rot(v3(x, 0.284, z - 0.002), v3(0.058, 0.050, 0.024), q, 0.005, black());
        b.mat(MAT_CLOTH);
    }
    // Left: radio pouch, push-to-talk and coiled cable. Right: IFAK and tourniquet.
    b.rbox_rot(v3(0.170, 0.235, 0.078), v3(0.055, 0.130, 0.075), Quat::from_rotation_y(0.9), 0.012, v);
    b.rbox_rot(v3(-0.172, 0.225, 0.076), v3(0.055, 0.110, 0.095), Quat::from_rotation_y(-0.9), 0.014, v);
    b.mat(MAT_PLAIN);
    b.rbox(v3(0.168, 0.315, 0.075), v3(0.040, 0.050, 0.030), 0.006, black());
    b.tube(&[v3(0.160, 0.34, 0.070), v3(0.164, 0.46, 0.030), v3(0.172, 0.62, -0.010), v3(0.182, 0.76, -0.040)], 0.0045, 0.0025, 6, black());
    b.tube(&[v3(0.150, 0.33, 0.090), v3(0.120, 0.39, 0.155), v3(0.090, 0.47, 0.130), v3(0.082, 0.54, 0.060)], 0.004, 0.004, 5, black());
    b.rbox(v3(0.112, 0.375, 0.168), v3(0.028, 0.040, 0.016), 0.005, black());
    b.cyl(v3(-0.120, 0.340, 0.172), v3(-0.070, 0.340, 0.176), 0.010, 0.010, 8, srgb(0.62, 0.30, 0.12));
    // Two fragmentation grenades with spoon levers
    for x in [-0.122f32, -0.158] {
        let z = 0.158 + x * 0.32 + 0.05;
        b.mat(MAT_PAINT);
        b.blob(v3(x, 0.135, z), v3(0.024, 0.030, 0.024), 2.2, Quat::IDENTITY, 10, srgb(0.27, 0.32, 0.19));
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(x, 0.160, z), v3(x, 0.178, z), 0.009, 0.008, 8, srgb(0.42, 0.42, 0.40));
        b.rbox_rot(v3(x, 0.158, z + 0.020), v3(0.010, 0.042, 0.004), Quat::from_rotation_x(-0.35), 0.001, srgb(0.42, 0.42, 0.40));
    }

    // Assault pack: main bag, lower pocket, compression straps, bedroll
    b.mat(MAT_CLOTH);
    b.blob(v3(0.0, 0.310, -0.215), v3(0.128, 0.175, 0.078), 3.4, Quat::IDENTITY, 18, v);
    b.blob(v3(0.0, 0.245, -0.292), v3(0.092, 0.085, 0.030), 3.4, Quat::IDENTITY, 14, mul_rgb(v, 0.92));
    for x in [-0.070f32, 0.070] {
        b.rbox(v3(x, 0.320, -0.298), v3(0.018, 0.290, 0.007), 0.002, w);
    }
    b.mat(MAT_CAMO);
    b.cyl(v3(-0.145, 0.108, -0.205), v3(0.145, 0.108, -0.205), 0.050, 0.050, 14, c);
    b.mat(MAT_CLOTH);
    for x in [-0.085f32, 0.085] {
        b.cyl(v3(x - 0.010, 0.108, -0.205), v3(x + 0.010, 0.108, -0.205), 0.053, 0.053, 14, w);
    }

    // War belt with dump pouch, canteen and holster
    b.loft(&[ry(0.0, -0.045, -0.004, 0.166, 0.122, w), ry(0.0, -0.040, -0.004, 0.176, 0.132, w), ry(0.0, 0.008, -0.002, 0.172, 0.128, w), ry(0.0, 0.013, -0.002, 0.160, 0.116, w)], 18, false, false);
    b.blob(v3(0.150, -0.075, -0.075), v3(0.045, 0.062, 0.050), 3.0, Quat::IDENTITY, 12, v);
    b.blob(v3(-0.085, -0.065, -0.130), v3(0.050, 0.060, 0.034), 3.0, Quat::IDENTITY, 12, v);
    b.mat(MAT_PLAIN);
    b.rbox(v3(0.0, -0.017, 0.130), v3(0.055, 0.036, 0.012), 0.004, black());
    b.rbox_rot(v3(-0.185, -0.085, 0.015), v3(0.034, 0.135, 0.060), Quat::from_rotation_x(0.12), 0.010, black());
    b.rbox_rot(v3(-0.190, -0.005, 0.000), v3(0.026, 0.060, 0.034), Quat::from_rotation_x(0.30), 0.007, mul_rgb(black(), 1.6));
    b.finish()
}

/// Skin head with neck gaiter and ballistic glasses. Origin at the neck base, skull center y = 0.13.
pub fn face() -> MeshData {
    let mut b = MeshBuilder::new(MAT_SKIN);
    let skin = srgb(0.74, 0.61, 0.53);
    let m = b.mark();
    b.loft(
        &[
            ry(0.0, -0.020, -0.014, 0.056, 0.060, skin),
            ry(0.0, 0.030, -0.008, 0.054, 0.058, skin),
            ry(0.0, 0.040, 0.012, 0.050, 0.064, skin),
            ry(0.0, 0.050, 0.020, 0.052, 0.072, skin),
            ry(0.0, 0.072, 0.014, 0.063, 0.082, skin),
            ry(0.0, 0.100, 0.008, 0.069, 0.089, skin),
            ry(0.0, 0.128, 0.004, 0.073, 0.092, skin),
            ry(0.0, 0.158, 0.000, 0.075, 0.095, skin),
            ry(0.0, 0.190, -0.004, 0.072, 0.092, skin),
            ry(0.0, 0.225, -0.008, 0.052, 0.068, skin),
            ry(0.0, 0.240, -0.008, 0.010, 0.014, skin),
        ],
        22,
        false,
        true,
    );
    // Eye sockets, cheekbones, chin and mouth pressed into the skull
    b.sculpt(m, |p, _| {
        let front = smooth(0.045, 0.085, p.z);
        let eye = (-((p.x.abs() - 0.032) / 0.020).powi(2) - ((p.y - 0.138) / 0.014).powi(2)).exp();
        let cheek = (-((p.x.abs() - 0.045) / 0.020).powi(2) - ((p.y - 0.108) / 0.018).powi(2)).exp();
        let mouth = (-(p.x / 0.030).powi(2) - ((p.y - 0.076) / 0.006).powi(2)).exp();
        let chin = (-(p.x / 0.024).powi(2) - ((p.y - 0.050) / 0.014).powi(2)).exp();
        p + v3(0.0, 0.0, front * (-0.012 * eye + 0.005 * cheek - 0.004 * mouth + 0.007 * chin))
    });
    b.paint(m, |p, _, c| {
        let beard = smooth(0.105, 0.070, p.y) * smooth(-0.02, 0.05, p.z) * smooth(0.028, 0.045, p.y);
        let lips = (-(p.x / 0.024).powi(2) - ((p.y - 0.077) / 0.006).powi(2)).exp() * smooth(0.05, 0.08, p.z);
        lerp_rgb(lerp_rgb(c, srgb(0.42, 0.33, 0.28), beard * 0.55), srgb(0.55, 0.32, 0.28), lips * 0.7)
    });
    // Nose
    b.loft(
        &[
            ry(0.0, 0.098, 0.090, 0.010, 0.008, skin),
            ry(0.0, 0.103, 0.096, 0.015, 0.016, skin),
            ry(0.0, 0.112, 0.097, 0.011, 0.014, skin),
            ry(0.0, 0.135, 0.090, 0.008, 0.010, skin),
            ry(0.0, 0.150, 0.088, 0.008, 0.006, skin),
        ],
        10,
        true,
        true,
    );
    for s in [-1.0f32, 1.0] {
        b.blob(v3(s * 0.076, 0.122, -0.006), v3(0.009, 0.027, 0.017), 2.2, Quat::from_rotation_y(s * 0.3), 10, mul_rgb(skin, 0.92));
    }
    // Neck gaiter
    b.mat(MAT_CLOTH);
    let g = srgb(0.33, 0.32, 0.25);
    b.loft(&[ry(0.0, -0.035, -0.010, 0.078, 0.082, g), ry(0.0, -0.005, -0.008, 0.066, 0.070, g), ry(0.0, 0.018, -0.006, 0.068, 0.070, g), ry(0.0, 0.034, -0.002, 0.060, 0.064, g)], 16, false, false);
    // Wraparound ballistic glasses
    b.mat(MAT_GUNMETAL);
    let lens = srgb(0.16, 0.18, 0.20);
    for s in [-1.0f32, 1.0] {
        b.blob(v3(s * 0.034, 0.137, 0.088), v3(0.031, 0.017, 0.012), 2.8, Quat::from_rotation_y(s * 0.38), 14, lens);
        b.mat(MAT_PLAIN);
        b.rbox_rot(v3(s * 0.071, 0.143, 0.040), v3(0.005, 0.009, 0.090), Quat::from_rotation_y(-s * 0.06), 0.002, black());
        b.mat(MAT_GUNMETAL);
    }
    b.mat(MAT_PLAIN);
    b.rbox(v3(0.0, 0.153, 0.094), v3(0.084, 0.007, 0.012), 0.002, black());
    b.finish()
}

/// High-cut combat helmet, headset, NVG mount and chin strap. Same origin as `face`.
pub fn helmet() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CAMO);
    let c = srgb(0.45, 0.45, 0.35);
    let k = black();
    let center = v3(0.0, 0.150, -0.008);
    // Dome: outer shell rolls into the rim; the rim is lower at the nape than at the brow.
    let prof = [(0.000f32, 0.955f32), (0.000, 1.030), (0.014, 1.030), (0.040, 1.0), (0.072, 0.93), (0.100, 0.80), (0.122, 0.58), (0.134, 0.32), (0.139, 0.04)];
    let m = b.mark();
    let rings: Vec<Ring> = prof.iter().map(|&(y, s)| ry(center.x, center.y + y, center.z, 0.107 * s, 0.128 * s, c)).collect();
    b.loft(&rings, 26, false, true);
    b.sculpt(m, |p, _| {
        let low = smooth(0.225, 0.150, p.y);
        let back = smooth(0.02, -0.09, p.z);
        let brow = smooth(0.08, 0.115, p.z);
        v3(p.x, p.y - low * back * 0.052 + low * brow * 0.006, p.z + low * brow * 0.006)
    });
    // Rails, NVG shroud, counterweight pouch, strobe
    b.mat(MAT_PLAIN);
    for s in [-1.0f32, 1.0] {
        b.rbox_rot(v3(s * 0.107, 0.185, -0.006), v3(0.010, 0.024, 0.100), Quat::from_rotation_z(s * 0.16), 0.004, k);
        // Headset cup, headband arm
        b.blob(v3(s * 0.094, 0.120, -0.006), v3(0.022, 0.040, 0.032), 3.0, Quat::IDENTITY, 14, srgb(0.27, 0.28, 0.22));
        b.blob(v3(s * 0.110, 0.120, -0.006), v3(0.010, 0.026, 0.020), 3.0, Quat::IDENTITY, 12, k);
        b.rbox_rot(v3(s * 0.108, 0.156, -0.006), v3(0.006, 0.050, 0.014), Quat::from_rotation_z(-s * 0.05), 0.002, k);
        // Chin strap
        b.mat(MAT_CLOTH);
        b.tube(&[v3(s * 0.090, 0.160, 0.050), v3(s * 0.074, 0.095, 0.052), v3(s * 0.045, 0.040, 0.060), v3(0.0, 0.032, 0.078)], 0.0055, 0.0055, 6, webbing());
        b.mat(MAT_PLAIN);
    }
    b.tube(&[v3(0.100, 0.100, 0.018), v3(0.082, 0.078, 0.070), v3(0.045, 0.070, 0.100)], 0.0035, 0.003, 6, k);
    b.blob(v3(0.036, 0.070, 0.102), v3(0.012, 0.007, 0.007), 2.0, Quat::IDENTITY, 8, k);
    b.rbox_rot(v3(0.0, 0.205, 0.119), v3(0.040, 0.042, 0.014), Quat::from_rotation_x(-0.32), 0.004, k);
    // Flipped-up dual-tube night vision
    b.rbox_rot(v3(0.0, 0.246, 0.124), v3(0.022, 0.050, 0.020), Quat::from_rotation_x(-0.30), 0.004, k);
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(s * 0.026, 0.262, 0.098), v3(s * 0.026, 0.288, 0.176), 0.018, 0.021, 12, k);
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(s * 0.026, 0.288, 0.176), v3(s * 0.026, 0.2885, 0.1775), 0.016, 0.015, 12, srgb(0.16, 0.34, 0.26));
        b.mat(MAT_PLAIN);
    }
    b.mat(MAT_CLOTH);
    b.rbox_rot(v3(0.0, 0.165, -0.142), v3(0.078, 0.046, 0.022), Quat::from_rotation_x(0.25), 0.007, vest());
    b.rbox_rot(v3(0.0, 0.286, -0.020), v3(0.050, 0.006, 0.070), Quat::from_rotation_x(-0.05), 0.002, webbing());
    b.finish()
}

/// Shoulder -> elbow along -Y.
pub fn upper_arm() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CAMO);
    let c = cloth();
    let m = b.mark();
    b.loft(
        &[
            ry(0.0, 0.062, 0.0, 0.020, 0.022, c),
            ry(0.0, 0.050, 0.0, 0.052, 0.056, c),
            ry(0.0, 0.010, 0.0, 0.068, 0.072, c),
            ry(0.0, -0.050, 0.0, 0.066, 0.070, c),
            ry(0.0, -0.110, 0.002, 0.060, 0.064, c),
            ry(0.0, -0.140, 0.003, 0.063, 0.066, c),
            ry(0.0, -0.190, 0.003, 0.055, 0.058, c),
            ry(0.0, -0.225, 0.002, 0.058, 0.059, c),
            ry(0.0, -0.265, 0.0, 0.051, 0.053, c),
            ry(0.0, -0.300, 0.0, 0.050, 0.051, c),
            ry(0.0, -0.330, 0.0, 0.026, 0.028, c),
        ],
        14,
        true,
        true,
    );
    wrinkle(&mut b, m, 0.006);
    b.mat(MAT_CLOTH);
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 0.066, -0.070, 0.0), v3(0.006, 0.060, 0.056), 0.002, srgb(0.30, 0.31, 0.24));
        b.rbox(v3(s * 0.0695, -0.062, 0.0), v3(0.003, 0.026, 0.040), 0.001, srgb(0.52, 0.47, 0.32));
    }
    b.finish()
}

/// Elbow -> wrist along -Y with a gloved, gripping hand (palm faces +Z).
pub fn forearm(right: bool) -> MeshData {
    let mut b = MeshBuilder::new(MAT_CAMO);
    if right {
        b.set_xf(mirror_x());
    }
    let c = cloth();
    let m = b.mark();
    b.loft(
        &[
            ry(0.0, 0.030, 0.0, 0.030, 0.032, c),
            ry(0.0, 0.010, 0.0, 0.050, 0.052, c),
            ry(0.0, -0.050, 0.002, 0.053, 0.055, c),
            ry(0.0, -0.090, 0.002, 0.049, 0.052, c),
            ry(0.0, -0.130, 0.002, 0.047, 0.048, c),
            ry(0.0, -0.180, 0.0, 0.041, 0.041, c),
            ry(0.0, -0.215, 0.0, 0.038, 0.038, c),
        ],
        14,
        true,
        true,
    );
    wrinkle(&mut b, m, 0.005);
    // Elbow pad
    b.mat(MAT_PLAIN);
    b.blob(v3(0.0, 0.002, -0.036), v3(0.044, 0.058, 0.026), 2.8, Quat::IDENTITY, 14, black());
    b.mat(MAT_CLOTH);
    for y in [0.034f32, -0.040] {
        b.loft(&[ry(0.0, y - 0.009, 0.0, 0.0545, 0.0565, webbing()), ry(0.0, y + 0.009, 0.0, 0.0545, 0.0565, webbing())], 14, false, false);
    }
    // Glove: cuff, palm, knuckle guard, four curled fingers, thumb
    let g = srgb(0.29, 0.27, 0.22);
    b.loft(&[ry(0.0, -0.200, 0.0, 0.041, 0.041, g), ry(0.0, -0.228, 0.0, 0.037, 0.034, g), ry(0.0, -0.262, 0.0, 0.034, 0.027, g)], 12, true, true);
    b.blob(v3(0.0, -0.300, -0.004), v3(0.045, 0.052, 0.022), 2.8, Quat::IDENTITY, 14, g);
    b.mat(MAT_PLAIN);
    b.blob(v3(0.0, -0.328, -0.020), v3(0.043, 0.017, 0.012), 3.0, Quat::IDENTITY, 12, black());
    b.mat(MAT_CLOTH);
    for k in 0..4 {
        let x = -0.033 + k as f32 * 0.022;
        let l = [0.90f32, 1.0, 0.98, 0.85][k];
        b.tube(&[v3(x, -0.335, -0.010), v3(x, -0.335 - 0.036 * l, 0.010), v3(x, -0.335 - 0.030 * l, 0.040), v3(x, -0.318, 0.052)], 0.0115, 0.0095, 8, g);
    }
    b.tube(&[v3(0.036, -0.282, 0.002), v3(0.050, -0.308, 0.026), v3(0.036, -0.330, 0.048)], 0.0135, 0.0105, 8, g);
    b.finish()
}

/// Hip -> knee along -Y.
pub fn thigh() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CAMO);
    let c = mul_rgb(cloth(), 0.94);
    let m = b.mark();
    b.loft(
        &[
            ry(0.0, 0.085, 0.0, 0.040, 0.045, c),
            ry(0.0, 0.060, 0.0, 0.082, 0.095, c),
            ry(0.0, 0.000, 0.0, 0.094, 0.106, c),
            ry(0.0, -0.090, 0.002, 0.090, 0.099, c),
            ry(0.0, -0.170, 0.004, 0.083, 0.090, c),
            ry(0.0, -0.240, 0.005, 0.077, 0.082, c),
            ry(0.0, -0.300, 0.006, 0.075, 0.079, c),
            ry(0.0, -0.360, 0.006, 0.066, 0.070, c),
            ry(0.0, -0.420, 0.004, 0.064, 0.067, c),
            ry(0.0, -0.455, 0.002, 0.040, 0.042, c),
        ],
        16,
        true,
        true,
    );
    wrinkle(&mut b, m, 0.007);
    // Cargo pockets on both sides so the mesh serves either leg
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 0.086, -0.200, 0.0), v3(0.026, 0.140, 0.112), 0.010, c);
        b.rbox(v3(s * 0.092, -0.142, 0.0), v3(0.022, 0.036, 0.118), 0.007, mul_rgb(c, 0.88));
    }
    b.finish()
}

/// Knee -> ankle along -Y, knee pad (+Z) and laced boot (sole at y = -(SHIN + BOOT)).
pub fn shin() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CAMO);
    let c = mul_rgb(cloth(), 0.92);
    let m = b.mark();
    b.loft(
        &[
            ry(0.0, 0.035, 0.0, 0.040, 0.042, c),
            ry(0.0, 0.010, 0.0, 0.064, 0.067, c),
            ry(0.0, -0.060, -0.006, 0.066, 0.072, c),
            ry(0.0, -0.120, -0.010, 0.065, 0.074, c),
            ry(0.0, -0.180, -0.008, 0.059, 0.066, c),
            ry(0.0, -0.225, -0.004, 0.060, 0.064, c),
            ry(0.0, -0.262, -0.002, 0.063, 0.066, c),
            ry(0.0, -0.285, 0.0, 0.054, 0.058, c),
        ],
        16,
        true,
        true,
    );
    wrinkle(&mut b, m, 0.006);
    // Hard-shell knee pad and straps
    b.mat(MAT_PLAIN);
    b.blob(v3(0.0, 0.000, 0.058), v3(0.058, 0.078, 0.030), 2.9, Quat::IDENTITY, 16, srgb(0.27, 0.27, 0.23));
    b.blob(v3(0.0, 0.004, 0.080), v3(0.036, 0.046, 0.014), 2.9, Quat::IDENTITY, 12, black());
    b.mat(MAT_CLOTH);
    for y in [0.028f32, -0.052] {
        b.loft(&[ry(0.0, y - 0.011, -0.003, 0.070, 0.075, webbing()), ry(0.0, y + 0.011, -0.003, 0.070, 0.075, webbing())], 16, false, false);
    }
    // Boot: shaft + vamp sculpted as one smooth loft, padded collar, sole with heel, laces
    b.mat(MAT_PLAIN);
    let l = leather();
    let g = -(SHIN + BOOT);
    b.loft(
        &[
            ry(0.0, -0.255, 0.0, 0.056, 0.060, l),
            ry(0.0, -0.275, 0.0, 0.060, 0.064, l),
            ry(0.0, -0.330, 0.0, 0.053, 0.059, l),
            ry(0.0, -0.385, 0.006, 0.049, 0.064, l),
            ry(0.0, -0.420, 0.024, 0.049, 0.086, l),
            ry(0.0, -0.445, 0.042, 0.051, 0.110, l).p(2.3),
            ry(0.0, -0.470, 0.052, 0.053, 0.124, l).p(2.5),
            ry(0.0, g + 0.022, 0.054, 0.053, 0.127, l).p(2.5),
        ],
        18,
        true,
        false,
    );
    let s = srgb(0.17, 0.16, 0.15);
    b.loft(&[ry(0.0, g + 0.026, 0.054, 0.056, 0.131, s).p(2.6), ry(0.0, g + 0.012, 0.054, 0.057, 0.132, s).p(2.6), ry(0.0, g, 0.054, 0.054, 0.128, s).p(2.6)], 18, false, true);
    for k in 0..6 {
        let y = -0.300 - k as f32 * 0.023;
        let z = 0.060 + smooth(-0.355, -0.430, y) * 0.040;
        b.rbox_rot(v3(0.0, y, z), v3(0.044, 0.006, 0.008), Quat::from_rotation_z(if k % 2 == 0 { 0.22 } else { -0.22 }), 0.002, s);
    }
    b.finish()
}

/// Fabric folds: low-frequency radial noise compressed along the limb axis.
fn wrinkle(b: &mut MeshBuilder, m: Mark, amp: f32) {
    b.sculpt(m, |p, n| p + n * ((fbm3(v3(p.x * 14.0, p.y * 34.0, p.z * 14.0), 2) - 0.5) * 2.0 * amp));
}

/// Kept next to the skeleton constants so mesh and IK never drift apart.
#[cfg(test)]
mod tests {
    use super::*;

    fn y_range(m: &MeshData) -> (f32, f32) {
        m.vertices.iter().fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v.position[1]), hi.max(v.position[1])))
    }

    #[test]
    fn limb_meshes_match_skeleton() {
        assert!((y_range(&shin()).0 + SHIN + BOOT).abs() < 0.005);
        assert!(y_range(&thigh()).0 < -THIGH);
        assert!(y_range(&upper_arm()).0 < -UPPER_ARM);
        assert!(y_range(&forearm(true)).0 < -(FOREARM + PALM));
    }
}

