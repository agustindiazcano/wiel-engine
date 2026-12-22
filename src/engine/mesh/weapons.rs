//! Weapon models. Grip at the origin, barrel along +Z, right side = -X (ejection port side).
//! Muzzle positions must match `WeaponKind::muzzle_local`.

use glam::Quat;

use super::builder::*;
use crate::engine::types::*;

fn steel() -> Rgb {
    srgb(0.33, 0.34, 0.36)
}
fn steel_dark() -> Rgb {
    srgb(0.23, 0.235, 0.25)
}
fn steel_bright() -> Rgb {
    srgb(0.55, 0.55, 0.56)
}
fn poly() -> Rgb {
    srgb(0.19, 0.19, 0.20)
}
fn tan() -> Rgb {
    srgb(0.56, 0.47, 0.34)
}
fn void() -> Rgb {
    [0.002, 0.002, 0.002]
}

/// Ergonomic pistol grip swept down and back from the receiver.
fn grip(b: &mut MeshBuilder, top: f32, len: f32, half_w: f32, half_d: f32, col: Rgb) {
    b.mat(MAT_PLAIN);
    let rings: Vec<Ring> = [(0.0f32, 1.0f32, 1.05f32), (0.22, 0.92, 0.86), (0.45, 1.06, 1.0), (0.75, 1.0, 0.98), (0.95, 1.06, 1.10), (1.0, 0.95, 1.0)]
        .iter()
        .map(|&(t, w, d)| ry(0.0, top - len * t, -0.012 - 0.036 * t, half_w * w, half_d * d, col).p(3.0).tilt(Quat::from_rotation_x(0.22)))
        .collect();
    b.loft(&rings, 14, true, true);
    for k in 0..5 {
        let t = 0.30 + k as f32 * 0.11;
        b.rbox_rot(v3(0.0, top - len * t, -0.012 - 0.036 * t), v3(half_w * 2.16, 0.0035, half_d * 1.3), Quat::from_rotation_x(0.22), 0.001, mul_rgb(col, 0.6));
    }
}

/// Trigger guard bow alone, without the trigger.
pub(super) fn guard_loop(b: &mut MeshBuilder, y: f32, z0: f32, z1: f32, col: Rgb) {
    b.mat(MAT_GUNMETAL);
    let d = 0.030;
    b.tube(&[v3(0.0, y, z0), v3(0.0, y - d, z0 + 0.008), v3(0.0, y - d, z1 - 0.012), v3(0.0, y, z1)], 0.0032, 0.0032, 6, col);
}

fn trigger_guard(b: &mut MeshBuilder, y: f32, z0: f32, z1: f32, col: Rgb) {
    guard_loop(b, y, z0, z1, col);
    let m = (z0 + z1) * 0.5 - 0.004;
    b.tube(&[v3(0.0, y + 0.002, m), v3(0.0, y - 0.012, m + 0.005), v3(0.0, y - 0.022, m + 0.001)], 0.0035, 0.0025, 6, steel_bright());
}

/// Picatinny rail: base plus recoil teeth.
fn rail(b: &mut MeshBuilder, y: f32, z0: f32, z1: f32, col: Rgb) {
    b.mat(MAT_GUNMETAL);
    b.rbox(v3(0.0, y, (z0 + z1) * 0.5), v3(0.016, 0.006, z1 - z0), 0.0015, col);
    let n = ((z1 - z0) / 0.011) as i32;
    for k in 0..n {
        b.bx(v3(0.0, y + 0.0048, z0 + 0.0055 + k as f32 * 0.011), v3(0.021, 0.0042, 0.0058), col);
    }
}

/// Barrel end: crown ring with a dark bore.
pub(super) fn bore(b: &mut MeshBuilder, y: f32, z: f32, r_out: f32, r_in: f32, col: Rgb) {
    b.mat(MAT_GUNMETAL);
    b.loft(&[rz(0.0, y, z - 0.004, r_out, r_out, col), rz(0.0, y, z, r_out * 0.9, r_out * 0.9, col), rz(0.0, y, z, r_in, r_in, col), rz(0.0, y, z - 0.012, r_in, r_in, void())], 14, false, true);
}

/// Curved box magazine following an arc from the well.
pub(super) fn curved_mag(b: &mut MeshBuilder, top: glam::Vec3, len: f32, w: f32, d: f32, sweep: f32, col: Rgb) {
    let n = 6;
    let rings: Vec<Ring> = (0..=n)
        .map(|k| {
            let t = k as f32 / n as f32;
            let a = sweep * t;
            ry(top.x, top.y - len * t, top.z + len * sweep * 0.5 * t * t, w, d, col).p(5.0).tilt(Quat::from_rotation_x(-a))
        })
        .collect();
    b.loft(&rings, 12, false, true);
    for k in 1..n {
        let t = k as f32 / n as f32;
        b.rbox_rot(v3(top.x, top.y - len * t, top.z + len * sweep * 0.5 * t * t), v3(w * 2.08, 0.005, d * 1.5), Quat::from_rotation_x(-sweep * t), 0.0015, mul_rgb(col, 0.75));
    }
    let q = Quat::from_rotation_x(-sweep);
    b.rbox_rot(v3(top.x, top.y - len, top.z + len * sweep * 0.5), v3(w * 2.3, 0.014, d * 2.3), q, 0.004, mul_rgb(col, 0.8));
}

/// Enclosed red-dot sight with a tinted lens.
fn red_dot(b: &mut MeshBuilder, y: f32, z: f32) {
    b.mat(MAT_GUNMETAL);
    let c = steel_dark();
    b.rbox(v3(0.0, y + 0.008, z), v3(0.030, 0.016, 0.046), 0.003, c);
    b.loft(
        &[rz(0.0, y + 0.036, z - 0.030, 0.0165, 0.0165, c), rz(0.0, y + 0.036, z - 0.027, 0.020, 0.020, c), rz(0.0, y + 0.036, z + 0.030, 0.020, 0.020, c), rz(0.0, y + 0.036, z + 0.034, 0.0165, 0.0165, c)],
        16,
        false,
        false,
    );
    b.cyl(v3(0.0, y + 0.036, z + 0.024), v3(0.0, y + 0.036, z + 0.026), 0.0165, 0.0165, 16, srgb(0.42, 0.24, 0.16));
    b.cyl(v3(0.0, y + 0.036, z - 0.025), v3(0.0, y + 0.036, z - 0.023), 0.0165, 0.0165, 16, srgb(0.16, 0.22, 0.28));
    b.cyl(v3(0.0, y + 0.056, z), v3(0.0, y + 0.063, z), 0.008, 0.008, 10, c);
    b.cyl(v3(-0.020, y + 0.036, z), v3(-0.027, y + 0.036, z), 0.008, 0.008, 10, c);
}

/// 10: M4-pattern carbine: free-float handguard, red dot, vertical grip, laser box (muzzle z = 0.62).
pub fn rifle() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (s, sd, sb) = (steel(), steel_dark(), steel_bright());
    // Lower receiver, flared magwell
    b.rbox(v3(0.0, 0.022, 0.030), v3(0.030, 0.052, 0.150), 0.005, s);
    b.loft(&[ry(0.0, 0.040, 0.115, 0.0165, 0.036, s).p(5.0), ry(0.0, -0.014, 0.117, 0.0165, 0.036, s).p(5.0), ry(0.0, -0.030, 0.118, 0.019, 0.039, s).p(5.0)], 12, false, true);
    // Upper receiver with forward assist, port, deflector
    b.loft(&[rz(0.0, 0.064, -0.045, 0.0175, 0.021, s).p(3.2), rz(0.0, 0.064, -0.040, 0.0195, 0.023, s).p(3.2), rz(0.0, 0.064, 0.150, 0.0195, 0.023, s).p(3.2), rz(0.0, 0.064, 0.158, 0.0175, 0.021, s).p(3.2)], 14, true, true);
    b.rbox(v3(-0.0185, 0.062, 0.078), v3(0.005, 0.018, 0.062), 0.0015, void());
    b.rbox(v3(-0.0200, 0.063, 0.076), v3(0.004, 0.012, 0.050), 0.0015, sb);
    b.rbox_rot(v3(-0.0225, 0.066, 0.036), v3(0.010, 0.018, 0.016), Quat::from_rotation_y(0.6), 0.003, s);
    b.cyl(v3(-0.018, 0.070, 0.004), v3(-0.032, 0.074, -0.012), 0.0075, 0.0075, 10, sd);
    b.rbox(v3(0.0, 0.084, -0.052), v3(0.044, 0.008, 0.014), 0.002, sd); // charging handle
    for (y, z, r) in [(0.010f32, 0.092f32, 0.0042f32), (0.030, -0.028, 0.0042), (0.012, 0.020, 0.0058)] {
        b.cyl(v3(-0.0165, y, z), v3(0.0165, y, z), r, r, 8, sd); // pins + selector
    }
    b.rbox(v3(0.0175, 0.024, 0.076), v3(0.005, 0.022, 0.012), 0.002, sd); // bolt catch
    rail(&mut b, 0.090, -0.036, 0.158, sd);
    trigger_guard(&mut b, -0.002, 0.010, 0.080, sd);
    grip(&mut b, 0.004, 0.100, 0.0150, 0.0235, poly());
    // Magazine
    b.mat(MAT_PLAIN);
    curved_mag(&mut b, v3(0.0, -0.020, 0.118), 0.150, 0.0125, 0.031, 0.34, poly());
    // Free-float handguard (FDE), M-LOK slots, rails
    let t = tan();
    b.loft(
        &[rz(0.0, 0.062, 0.158, 0.0225, 0.0265, t).p(3.0), rz(0.0, 0.062, 0.162, 0.0240, 0.0280, t).p(3.0), rz(0.0, 0.062, 0.432, 0.0230, 0.0270, t).p(3.0), rz(0.0, 0.062, 0.438, 0.0205, 0.0245, t).p(3.0)],
        16,
        true,
        true,
    );
    for k in 0..5 {
        let z = 0.196 + k as f32 * 0.050;
        for x in [-0.0236f32, 0.0236] {
            b.rbox(v3(x, 0.062, z), v3(0.003, 0.010, 0.034), 0.001, void());
        }
        b.rbox(v3(0.0, 0.0345, z), v3(0.010, 0.003, 0.034), 0.001, void());
    }
    rail(&mut b, 0.090, 0.160, 0.436, sd);
    // Barrel, gas block, muzzle brake
    b.cyl(v3(0.0, 0.065, 0.430), v3(0.0, 0.065, 0.560), 0.0095, 0.0088, 12, sd);
    b.rbox(v3(0.0, 0.070, 0.455), v3(0.022, 0.032, 0.026), 0.004, sd);
    b.loft(&[rz(0.0, 0.065, 0.552, 0.0100, 0.0100, sd), rz(0.0, 0.065, 0.556, 0.0140, 0.0140, sd), rz(0.0, 0.065, 0.616, 0.0135, 0.0135, sd)], 14, true, false);
    for k in 0..3 {
        b.rbox(v3(0.0, 0.065, 0.572 + k as f32 * 0.014), v3(0.0286, 0.010, 0.006), 0.001, void());
    }
    bore(&mut b, 0.065, 0.620, 0.0135, 0.0060, sd);
    // Buffer tube + collapsible stock
    b.cyl(v3(0.0, 0.060, -0.040), v3(0.0, 0.060, -0.215), 0.0155, 0.0155, 14, sd);
    b.cyl(v3(0.0, 0.060, -0.044), v3(0.0, 0.060, -0.052), 0.0195, 0.0195, 14, s);
    b.mat(MAT_PLAIN);
    let p = poly();
    b.loft(
        &[rz(0.0, 0.050, -0.118, 0.017, 0.024, p).p(3.4), rz(0.0, 0.044, -0.170, 0.021, 0.034, p).p(3.4), rz(0.0, 0.026, -0.255, 0.020, 0.054, p).p(3.4), rz(0.0, 0.018, -0.285, 0.019, 0.064, p).p(3.4)],
        14,
        true,
        true,
    );
    b.rbox(v3(0.0, 0.018, -0.292), v3(0.036, 0.130, 0.018), 0.006, srgb(0.10, 0.10, 0.10));
    b.rbox(v3(0.0, 0.050, -0.200), v3(0.0445, 0.010, 0.060), 0.003, mul_rgb(p, 0.6));
    // Vertical foregrip, laser/illuminator, flip-up front sight
    b.loft(&[ry(0.0, 0.034, 0.300, 0.0125, 0.017, p).p(2.6), ry(0.0, 0.010, 0.300, 0.0140, 0.016, p).p(2.6), ry(0.0, -0.036, 0.294, 0.0135, 0.0155, p).p(2.6), ry(0.0, -0.044, 0.294, 0.0110, 0.013, p).p(2.6)], 12, false, true);
    b.rbox(v3(0.0, 0.112, 0.352), v3(0.042, 0.026, 0.062), 0.005, t);
    b.mat(MAT_GUNMETAL);
    for x in [-0.011f32, 0.011] {
        b.cyl(v3(x, 0.114, 0.382), v3(x, 0.114, 0.386), 0.0075, 0.0075, 10, srgb(0.30, 0.14, 0.12));
    }
    b.rbox(v3(0.0, 0.110, 0.418), v3(0.014, 0.030, 0.007), 0.002, sd);
    red_dot(&mut b, 0.095, 0.070);
    b.finish()
}

/// 19: striker-fired service pistol (muzzle z = 0.17).
pub fn pistol() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (s, sd) = (steel(), steel_dark());
    // Slide with rounded top
    b.loft(&[rz(0.0, 0.034, -0.030, 0.0120, 0.0140, s).p(4.0), rz(0.0, 0.034, -0.027, 0.0135, 0.0160, s).p(4.0), rz(0.0, 0.034, 0.158, 0.0135, 0.0160, s).p(4.0), rz(0.0, 0.034, 0.166, 0.0115, 0.0135, s).p(4.0)], 14, true, true);
    for k in 0..6 {
        for z in [-0.022f32, 0.118] {
            b.bx(v3(0.0, 0.034, z + k as f32 * 0.0058), v3(0.0278, 0.024, 0.0022), sd);
        }
    }
    b.rbox(v3(-0.0085, 0.042, 0.066), v3(0.0125, 0.0165, 0.040), 0.002, void());
    b.cyl(v3(-0.004, 0.040, 0.048), v3(-0.004, 0.040, 0.085), 0.0085, 0.0085, 12, steel_bright());
    bore(&mut b, 0.035, 0.170, 0.0085, 0.0048, sd);
    // Sights with luminous dots
    b.rbox(v3(0.0, 0.053, 0.152), v3(0.005, 0.008, 0.010), 0.001, sd);
    for x in [-0.007f32, 0.007] {
        b.rbox(v3(x, 0.053, -0.018), v3(0.007, 0.009, 0.010), 0.001, sd);
        b.bx(v3(x, 0.054, -0.0234), v3(0.0022, 0.0022, 0.001), srgb(0.55, 0.85, 0.45));
    }
    // Polymer frame, accessory rail, controls
    b.mat(MAT_PLAIN);
    let p = poly();
    b.rbox(v3(0.0, 0.010, 0.056), v3(0.0245, 0.022, 0.172), 0.004, p);
    for k in 0..3 {
        b.bx(v3(0.0, -0.002, 0.100 + k as f32 * 0.012), v3(0.0252, 0.003, 0.005), mul_rgb(p, 0.5));
    }
    grip(&mut b, 0.010, 0.108, 0.0140, 0.0250, p);
    b.rbox_rot(v3(0.0, -0.101, -0.050), v3(0.031, 0.010, 0.058), Quat::from_rotation_x(0.22), 0.003, mul_rgb(p, 0.8));
    trigger_guard(&mut b, 0.000, 0.012, 0.070, p);
    b.rbox(v3(0.0135, 0.014, 0.034), v3(0.004, 0.006, 0.028), 0.001, sd);
    b.finish()
}

/// 20: compact 9 mm submachine gun with integral-looking suppressor (muzzle z = 0.46).
pub fn smg() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (s, sd) = (steel(), steel_dark());
    let p = poly();
    b.loft(&[rz(0.0, 0.050, -0.085, 0.017, 0.022, s).p(2.8), rz(0.0, 0.050, -0.080, 0.020, 0.025, s).p(2.8), rz(0.0, 0.050, 0.180, 0.020, 0.025, s).p(2.8), rz(0.0, 0.050, 0.186, 0.018, 0.022, s).p(2.8)], 16, true, true);
    b.rbox(v3(-0.0195, 0.054, 0.050), v3(0.005, 0.016, 0.050), 0.0015, void());
    b.rbox(v3(-0.0210, 0.054, 0.048), v3(0.004, 0.011, 0.040), 0.0015, steel_bright());
    b.mat(MAT_PLAIN);
    b.rbox(v3(0.0, 0.016, 0.020), v3(0.034, 0.044, 0.170), 0.007, p);
    b.loft(&[ry(0.0, 0.020, 0.090, 0.016, 0.026, p).p(4.0), ry(0.0, -0.030, 0.092, 0.018, 0.029, p).p(4.0)], 12, false, true);
    b.mat(MAT_GUNMETAL);
    curved_mag(&mut b, v3(0.0, -0.020, 0.092), 0.165, 0.0110, 0.0190, 0.30, sd);
    trigger_guard(&mut b, 0.000, 0.010, 0.068, p);
    grip(&mut b, 0.004, 0.100, 0.0155, 0.0240, p);
    // Ribbed handguard
    b.mat(MAT_PLAIN);
    b.loft(&[rz(0.0, 0.040, 0.184, 0.0230, 0.0300, p).p(2.8), rz(0.0, 0.038, 0.215, 0.0265, 0.0340, p).p(2.8), rz(0.0, 0.038, 0.290, 0.0265, 0.0340, p).p(2.8), rz(0.0, 0.040, 0.310, 0.0225, 0.0290, p).p(2.8)], 16, true, true);
    for k in 0..6 {
        b.rbox(v3(0.0, 0.026, 0.214 + k as f32 * 0.014), v3(0.0545, 0.034, 0.005), 0.0015, mul_rgb(p, 0.65));
    }
    // Suppressor with knurled collar
    b.mat(MAT_GUNMETAL);
    b.loft(&[rz(0.0, 0.050, 0.308, 0.0150, 0.0150, sd), rz(0.0, 0.050, 0.313, 0.0205, 0.0205, sd), rz(0.0, 0.050, 0.452, 0.0205, 0.0205, sd), rz(0.0, 0.050, 0.456, 0.0190, 0.0190, sd)], 18, true, false);
    for z in [0.326f32, 0.334, 0.342] {
        b.cyl(v3(0.0, 0.050, z), v3(0.0, 0.050, z + 0.004), 0.0215, 0.0215, 18, s);
    }
    bore(&mut b, 0.050, 0.460, 0.0195, 0.0060, sd);
    // Charging tube + knob, rail, optic
    b.cyl(v3(0.0, 0.082, 0.140), v3(0.0, 0.082, 0.300), 0.0085, 0.0085, 10, sd);
    b.cyl(v3(0.006, 0.082, 0.236), v3(0.034, 0.086, 0.236), 0.0055, 0.0065, 8, sd);
    rail(&mut b, 0.078, -0.070, 0.130, sd);
    red_dot(&mut b, 0.083, 0.030);
    // Collapsed wire stock
    for x in [-0.017f32, 0.017] {
        b.tube(&[v3(x, 0.040, -0.060), v3(x, 0.040, -0.170), v3(x, 0.036, -0.235)], 0.0045, 0.0045, 8, sd);
    }
    b.mat(MAT_PLAIN);
    b.rbox(v3(0.0, 0.020, -0.240), v3(0.046, 0.108, 0.018), 0.006, p);
    b.finish()
}

/// 21: flamethrower: twin tanks, valves, hose, vented heat shroud, pilot igniter (muzzle z = 0.80).
pub fn flamer() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (s, sd) = (steel(), steel_dark());
    let brass = srgb(0.68, 0.52, 0.26);
    let p = poly();
    b.rbox(v3(0.0, 0.028, 0.050), v3(0.042, 0.058, 0.230), 0.008, s);
    grip(&mut b, 0.004, 0.105, 0.0165, 0.0250, p);
    trigger_guard(&mut b, 0.000, 0.012, 0.075, sd);
    // Fuel tank (red, hazard band) and pressurant bottle
    b.mat(MAT_PAINT);
    let red = srgb(0.62, 0.20, 0.14);
    b.loft(
        &[rz(0.0, -0.072, 0.080, 0.018, 0.018, red), rz(0.0, -0.072, 0.090, 0.046, 0.046, red), rz(0.0, -0.072, 0.108, 0.057, 0.057, red), rz(0.0, -0.072, 0.290, 0.057, 0.057, red), rz(0.0, -0.072, 0.308, 0.046, 0.046, red), rz(0.0, -0.072, 0.318, 0.018, 0.018, red)],
        20,
        true,
        true,
    );
    b.cyl(v3(0.0, -0.072, 0.180), v3(0.0, -0.072, 0.212), 0.0582, 0.0582, 20, srgb(0.80, 0.66, 0.18));
    let olive = srgb(0.40, 0.42, 0.28);
    b.loft(
        &[rz(0.0, 0.050, -0.290, 0.012, 0.012, olive), rz(0.0, 0.050, -0.282, 0.032, 0.032, olive), rz(0.0, 0.050, -0.265, 0.040, 0.040, olive), rz(0.0, 0.050, -0.100, 0.040, 0.040, olive), rz(0.0, 0.050, -0.080, 0.028, 0.028, olive), rz(0.0, 0.050, -0.066, 0.014, 0.014, olive)],
        18,
        true,
        true,
    );
    b.mat(MAT_GUNMETAL);
    for z in [-0.245f32, -0.125] {
        b.cyl(v3(0.0, 0.050, z), v3(0.0, 0.050, z + 0.014), 0.0418, 0.0418, 18, sd);
    }
    // Gauge, valve wheel, brass fittings
    b.cyl(v3(0.020, 0.060, 0.010), v3(0.030, 0.062, 0.010), 0.016, 0.016, 14, brass);
    b.cyl(v3(0.030, 0.062, 0.010), v3(0.031, 0.062, 0.010), 0.013, 0.013, 14, srgb(0.86, 0.86, 0.80));
    b.cyl(v3(0.0, 0.050, -0.070), v3(0.0, 0.050, -0.045), 0.010, 0.010, 10, brass);
    b.cyl(v3(0.0, 0.056, 0.080), v3(0.0, 0.074, 0.080), 0.006, 0.006, 8, brass);
    b.cyl(v3(0.0, 0.074, 0.080), v3(0.0, 0.080, 0.080), 0.018, 0.018, 12, red);
    // Wand and perforated heat shroud
    b.cyl(v3(0.0, 0.030, 0.160), v3(0.0, 0.030, 0.720), 0.014, 0.012, 14, s);
    b.loft(&[rz(0.0, 0.030, 0.440, 0.024, 0.024, sd), rz(0.0, 0.030, 0.448, 0.030, 0.030, sd), rz(0.0, 0.030, 0.722, 0.028, 0.028, sd), rz(0.0, 0.030, 0.730, 0.022, 0.022, sd)], 18, true, true);
    for k in 0..6 {
        for q in 0..6 {
            let a = q as f32 / 6.0 * std::f32::consts::TAU + (k % 2) as f32 * 0.52;
            let d = v3(a.cos(), a.sin(), 0.0);
            let z = 0.470 + k as f32 * 0.044;
            b.cyl(v3(0.0, 0.030, z) + d * 0.026, v3(0.0, 0.030, z) + d * 0.0304, 0.0065, 0.0065, 6, void());
        }
    }
    b.loft(&[rz(0.0, 0.030, 0.728, 0.017, 0.017, brass), rz(0.0, 0.030, 0.760, 0.015, 0.015, brass), rz(0.0, 0.030, 0.800, 0.024, 0.024, brass), rz(0.0, 0.030, 0.800, 0.019, 0.019, brass), rz(0.0, 0.030, 0.770, 0.009, 0.009, void())], 16, true, true);
    b.tube(&[v3(0.0, -0.008, 0.540), v3(0.0, -0.012, 0.700), v3(0.0, -0.008, 0.775), v3(0.0, 0.004, 0.800)], 0.0045, 0.0055, 8, brass);
    // Fuel hose
    b.mat(MAT_PLAIN);
    b.tube(&[v3(0.0, -0.072, 0.318), v3(0.016, -0.066, 0.350), v3(0.024, -0.020, 0.362), v3(0.014, 0.020, 0.340), v3(0.0, 0.028, 0.310)], 0.0085, 0.0085, 10, p);
    b.tube(&[v3(0.030, 0.052, -0.080), v3(0.050, 0.030, -0.010), v3(0.054, -0.030, 0.050), v3(0.030, -0.060, 0.100)], 0.0065, 0.0065, 8, p);
    // Front handle and shoulder pad
    b.loft(&[ry(0.0, 0.020, 0.400, 0.013, 0.016, p).p(2.6), ry(0.0, -0.030, 0.396, 0.016, 0.017, p).p(2.6), ry(0.0, -0.080, 0.388, 0.015, 0.016, p).p(2.6)], 12, false, true);
    b.rbox(v3(0.0, 0.030, -0.300), v3(0.044, 0.120, 0.024), 0.008, p);
    b.finish()
}

/// 22: M249-pattern light machine gun (muzzle z = 0.78).
pub fn m249() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (s, sd) = (steel(), steel_dark());
    let p = poly();
    let brass = srgb(0.72, 0.56, 0.28);
    b.rbox(v3(0.0, 0.034, 0.080), v3(0.058, 0.078, 0.330), 0.007, s);
    b.loft(&[rz(0.0, 0.088, -0.020, 0.024, 0.012, sd).p(4.0), rz(0.0, 0.092, 0.040, 0.030, 0.018, sd).p(4.0), rz(0.0, 0.092, 0.180, 0.030, 0.018, sd).p(4.0), rz(0.0, 0.086, 0.215, 0.026, 0.010, sd).p(4.0)], 14, true, true);
    rail(&mut b, 0.112, 0.020, 0.180, sd);
    b.rbox(v3(-0.030, 0.026, 0.060), v3(0.006, 0.026, 0.070), 0.002, void());
    b.cyl(v3(-0.030, 0.050, 0.015), v3(-0.062, 0.050, 0.010), 0.006, 0.007, 8, sd);
    for z in [-0.060f32, 0.000, 0.200] {
        b.cyl(v3(-0.0305, 0.012, z), v3(0.0305, 0.012, z), 0.005, 0.005, 8, sd);
    }
    grip(&mut b, 0.000, 0.105, 0.0165, 0.0250, p);
    trigger_guard(&mut b, -0.004, 0.012, 0.078, sd);
    // Ammo: 200-round soft pack and linked belt climbing into the feed tray
    b.mat(MAT_CLOTH);
    let pouch = srgb(0.42, 0.40, 0.29);
    b.blob(v3(0.012, -0.075, 0.130), v3(0.070, 0.068, 0.062), 4.0, Quat::IDENTITY, 18, pouch);
    b.rbox(v3(0.012, -0.030, 0.130), v3(0.128, 0.020, 0.114), 0.008, mul_rgb(pouch, 0.8));
    b.mat(MAT_GUNMETAL);
    for k in 0..9 {
        let t = k as f32 / 8.0;
        let q = v3(0.070 - 0.012 * (t * 3.1).sin() - 0.034 * t * t, -0.020 + 0.092 * t, 0.098);
        b.cyl(q, q + v3(0.0, 0.0, 0.046), 0.0052, 0.0052, 7, brass);
        b.cyl(q + v3(0.0, 0.0, 0.046), q + v3(0.0, 0.0, 0.062), 0.0036, 0.0010, 7, srgb(0.62, 0.36, 0.22));
        b.bx(q + v3(0.0, 0.0, 0.018), v3(0.012, 0.004, 0.010), sd);
    }
    // Heat shield, handguard, quick-change barrel with carry handle
    b.mat(MAT_PLAIN);
    b.loft(&[rz(0.0, 0.022, 0.240, 0.027, 0.028, p).p(3.0), rz(0.0, 0.020, 0.270, 0.030, 0.030, p).p(3.0), rz(0.0, 0.022, 0.420, 0.028, 0.026, p).p(3.0), rz(0.0, 0.026, 0.440, 0.022, 0.020, p).p(3.0)], 16, true, true);
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 0.050, 0.240), v3(0.0, 0.050, 0.715), 0.0145, 0.0125, 16, sd);
    b.cyl(v3(0.0, 0.018, 0.430), v3(0.0, 0.018, 0.580), 0.0085, 0.0085, 10, sd);
    b.rbox(v3(0.0, 0.036, 0.565), v3(0.026, 0.056, 0.030), 0.005, s);
    for k in 0..7 {
        b.rbox(v3(0.0, 0.070, 0.262 + k as f32 * 0.026), v3(0.036, 0.008, 0.014), 0.003, s);
    }
    b.loft(&[rz(0.0, 0.050, 0.708, 0.012, 0.012, sd), rz(0.0, 0.050, 0.714, 0.0175, 0.0175, sd), rz(0.0, 0.050, 0.776, 0.0155, 0.0155, sd)], 14, true, false);
    for k in 0..5 {
        let a = k as f32 / 5.0 * std::f32::consts::TAU;
        b.bx_rot(v3(a.cos() * 0.0162, 0.050 + a.sin() * 0.0162, 0.746), v3(0.004, 0.004, 0.036), Quat::from_rotation_z(a), void());
    }
    bore(&mut b, 0.050, 0.780, 0.0155, 0.0062, sd);
    b.rbox(v3(0.0, 0.092, 0.560), v3(0.008, 0.048, 0.012), 0.002, sd); // front sight
    b.tube(&[v3(0.0, 0.070, 0.300), v3(-0.012, 0.112, 0.306), v3(-0.014, 0.122, 0.330), v3(-0.014, 0.122, 0.400)], 0.006, 0.006, 8, sd);
    b.mat(MAT_PLAIN);
    b.cyl(v3(-0.014, 0.122, 0.324), v3(-0.014, 0.122, 0.420), 0.0110, 0.0110, 12, p);
    // Folded bipod
    b.mat(MAT_GUNMETAL);
    b.rbox(v3(0.0, 0.014, 0.590), v3(0.052, 0.018, 0.022), 0.004, sd);
    for x in [-0.024f32, 0.024] {
        b.tube(&[v3(x, 0.010, 0.590), v3(x * 1.25, -0.010, 0.420), v3(x * 1.35, -0.014, 0.330)], 0.0065, 0.0050, 8, s);
        b.rbox(v3(x * 1.36, -0.016, 0.318), v3(0.018, 0.010, 0.030), 0.003, sd);
    }
    // Fixed skeleton stock
    b.mat(MAT_PLAIN);
    b.loft(&[rz(0.0, 0.040, -0.082, 0.022, 0.032, p).p(3.4), rz(0.0, 0.040, -0.130, 0.018, 0.026, p).p(3.4), rz(0.0, 0.026, -0.260, 0.019, 0.050, p).p(3.4), rz(0.0, 0.018, -0.310, 0.020, 0.064, p).p(3.4)], 14, true, true);
    b.rbox(v3(0.0, 0.018, -0.316), v3(0.040, 0.132, 0.018), 0.006, srgb(0.10, 0.10, 0.10));
    b.rbox(v3(0.0, 0.026, -0.215), v3(0.0405, 0.026, 0.070), 0.008, void());
    red_dot(&mut b, 0.117, 0.090);
    b.finish()
}
