//! Black carbine carried by the police officer: an exterior render mesh with invented, unmarked
//! details. Same grip, muzzle and support-hand anchors as `weapons::rifle`, so poses, tracers
//! and flashes are shared. Grip at the origin, barrel along +Z, right side = -X.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

use glam::{Mat4, Quat};

use super::builder::*;
use super::officer::{curve, disc, rect, round_poly, slab, strap, torus};
use super::weapons::{bore, curved_mag, guard_loop};
use crate::engine::types::*;

/// Barrel axis height.
const AXIS: f32 = 0.065;
const GUARD: [f32; 2] = [0.160, 0.394];
/// Trigger centerline (y, z), top to tip: concave toward the muzzle, tip swept forward.
const TRIGGER: [[f32; 2]; 4] = [[0.002, 0.0420], [-0.008, 0.0385], [-0.016, 0.0395], [-0.024, 0.0455]];

fn metal() -> Rgb {
    srgb(0.180, 0.182, 0.192)
}
fn worn() -> Rgb {
    srgb(0.300, 0.303, 0.314)
}
fn poly() -> Rgb {
    srgb(0.150, 0.150, 0.158)
}
fn void() -> Rgb {
    [0.002, 0.002, 0.002]
}

/// Side-view profile (z, y) extruded symmetrically to `half` meters on each side.
fn plate(b: &mut MeshBuilder, profile: &[[f32; 2]], half: f32, bevel: f32, col: Rgb) {
    for s in [-1.0f32, 1.0] {
        slab(b, &|z, y, h| v3(s * h, y, z), profile, 0.0, half, bevel, 2, false, col);
    }
}

/// Raised or dark detail on one side (`s` = -1 right, +1 left), from `h0` to `h1`.
fn detail(b: &mut MeshBuilder, s: f32, outline: &[[f32; 2]], h0: f32, h1: f32, col: Rgb) {
    slab(b, &|z, y, h| v3(s * h, y, z), outline, h0, h1, 0.0008, 1, false, col);
}

/// Accessory rail whose base sits at `y`; the caller orients it with `set_xf`.
fn rail(b: &mut MeshBuilder, y: f32, z0: f32, z1: f32) {
    b.rbox(v3(0.0, y, (z0 + z1) * 0.5), v3(0.0150, 0.0050, z1 - z0), 0.0010, metal());
    let n = ((z1 - z0) / 0.0100) as usize;
    let pitch = (z1 - z0) / n as f32;
    for k in 0..n {
        b.bx(v3(0.0, y + 0.0040, z0 + pitch * (k as f32 + 0.5)), v3(0.0205, 0.0040, 0.0054), worn());
    }
}

/// 55: carbine with quad-rail handguard, triangular front sight and collapsible stock.
pub fn build() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    receiver(&mut b);
    handguard(&mut b);
    front_end(&mut b);
    rear_sight(&mut b);
    grip(&mut b);
    b.mat(MAT_GUNMETAL);
    curved_mag(&mut b, v3(0.0, -0.020, 0.118), 0.150, 0.0120, 0.031, 0.34, metal());
    stock(&mut b);
    b.finish()
}

fn receiver(b: &mut MeshBuilder) {
    let (m, w) = (metal(), worn());
    // Lower housing, flared magazine well, stock tower
    plate(b, &round_poly(&[[-0.046, 0.004], [0.084, -0.004], [0.150, 0.010], [0.156, 0.046], [-0.046, 0.046]], 0.006, 2), 0.0150, 0.0030, m);
    plate(b, &round_poly(&[[0.080, -0.030], [0.154, -0.030], [0.156, 0.040], [0.080, 0.040]], 0.005, 2), 0.0180, 0.0030, m);
    plate(b, &rect(0.117, -0.028, 0.082, 0.010, 0.003), 0.0200, 0.0022, w);
    plate(b, &round_poly(&[[-0.060, 0.034], [-0.030, 0.006], [-0.030, 0.082], [-0.060, 0.082]], 0.006, 2), 0.0165, 0.0030, m);
    // Upper housing under a flat-top rail
    b.loft(
        &[rz(0.0, 0.066, -0.044, 0.0165, 0.020, m).p(3.2), rz(0.0, 0.066, -0.040, 0.0185, 0.022, m).p(3.2), rz(0.0, 0.066, 0.152, 0.0185, 0.022, m).p(3.2), rz(0.0, 0.066, 0.157, 0.0170, 0.020, m).p(3.2)],
        20,
        true,
        true,
    );
    rail(b, 0.0890, -0.038, 0.156);
    // Right: port with a closed cover on a hinge rod, deflector, round knob
    detail(b, -1.0, &rect(0.080, 0.063, 0.070, 0.025, 0.004), 0.015, 0.0193, void());
    detail(b, -1.0, &rect(0.080, 0.064, 0.064, 0.019, 0.003), 0.016, 0.0208, w);
    b.cyl(v3(-0.0195, 0.0505, 0.044), v3(-0.0195, 0.0505, 0.116), 0.0020, 0.0020, 8, w);
    plate(b, &rect(0.030, 0.071, 0.014, 0.020, 0.004), 0.0215, 0.0030, m);
    b.cyl(v3(-0.016, 0.071, 0.012), v3(-0.030, 0.074, -0.004), 0.0072, 0.0072, 14, m);
    b.cyl(v3(-0.030, 0.074, -0.004), v3(-0.033, 0.0746, -0.0074), 0.0086, 0.0080, 14, w);
    // Pins on both sides, selector levers, release button with fence, left paddle
    for s in [-1.0f32, 1.0] {
        for (z, y, r) in [(0.146f32, 0.034f32, 0.0046f32), (-0.034, 0.034, 0.0046), (0.052, 0.014, 0.0028), (0.022, 0.020, 0.0028)] {
            detail(b, s, &disc(z, y, r), 0.012, if z > 0.1 { 0.0192 } else { 0.0172 }, w);
        }
        detail(b, s, &disc(-0.008, 0.021, 0.0062), 0.012, 0.0178, w);
        detail(b, s, &round_poly(&[[-0.010, 0.017], [0.016, 0.022], [0.016, 0.027], [-0.010, 0.026]], 0.002, 1), 0.012, 0.0200, w);
        // Seam between the two housings
        detail(b, s, &rect(0.055, 0.0445, 0.196, 0.0014, 0.0005), 0.012, 0.0188, void());
    }
    detail(b, -1.0, &rect(0.070, 0.022, 0.022, 0.018, 0.004), 0.012, 0.0172, m);
    detail(b, -1.0, &disc(0.070, 0.022, 0.0050), 0.012, 0.0195, w);
    detail(b, 1.0, &round_poly(&[[0.066, 0.014], [0.078, 0.014], [0.080, 0.036], [0.064, 0.036]], 0.003, 2), 0.012, 0.0205, w);
    // T-shaped rear handle
    b.rbox(v3(0.0, 0.0835, -0.050), v3(0.046, 0.0070, 0.013), 0.0020, w);
    guard_loop(b, -0.001, 0.010, 0.082, m);
    b.tube(&TRIGGER.map(|[y, z]| v3(0.0, y, z)), 0.0035, 0.0025, 6, w);
}

fn handguard(b: &mut MeshBuilder) {
    let (m, [z0, z1]) = (metal(), GUARD);
    let tube = |z: f32, r: f32| rz(0.0, AXIS, z, r, r, m);
    b.loft(&[tube(z0, 0.0200), tube(z0 + 0.003, 0.0222), tube(z1 - 0.003, 0.0222), tube(z1, 0.0200), tube(z1, 0.0120)], 24, true, false);
    // Ribbed collar against the receiver
    b.loft(&[tube(z0 - 0.006, 0.0225), tube(z0 - 0.004, 0.0250), tube(z0 + 0.007, 0.0265), tube(z0 + 0.010, 0.0225)], 24, false, false);
    let turn = |a: f32| Mat4::from_translation(v3(0.0, AXIS, 0.0)) * Mat4::from_rotation_z(a);
    for q in 0..4 {
        b.set_xf(turn(q as f32 * FRAC_PI_2));
        rail(b, 0.0215, z0 + 0.012, z1 - 0.004);
        // Round vents on the diagonals between rails: bright lip, dark recess
        b.set_xf(turn(q as f32 * FRAC_PI_2 + FRAC_PI_4));
        for k in 0..8 {
            let z = z0 + 0.027 + k as f32 * 0.0262;
            let f = |x: f32, u: f32, h: f32| v3(x, ((0.0222f32).powi(2) - x * x).max(0.0).sqrt() + h, z + u);
            slab(b, &f, &disc(0.0, 0.0, 0.0072), -0.001, 0.0008, 0.0008, 1, false, worn());
            slab(b, &f, &disc(0.0, 0.0, 0.0058), 0.0, 0.0011, 0.0001, 1, false, void());
        }
    }
    b.set_xf(Mat4::IDENTITY);
}

fn front_end(b: &mut MeshBuilder) {
    let (m, w) = (metal(), worn());
    let ring = |z: f32, r: f32| rz(0.0, AXIS, z, r, r, m);
    b.loft(&[ring(0.390, 0.0098), ring(0.470, 0.0098), ring(0.474, 0.0082), ring(0.500, 0.0082), ring(0.504, 0.0092), ring(0.566, 0.0092)], 14, false, false);
    // Triangular sight tower: two collars, raked legs, cross brace, post between ears
    for z in [0.412f32, 0.450] {
        b.loft(&[ring(z - 0.0075, 0.0100), ring(z - 0.0060, 0.0145), ring(z + 0.0060, 0.0145), ring(z + 0.0075, 0.0100)], 14, false, false);
    }
    let mut leg = |a: [f32; 2], c: [f32; 2], wide: f32, deep: f32| {
        let (p, q) = (v3(0.0, a[1], a[0]), v3(0.0, c[1], c[0]));
        b.rbox_rot((p + q) * 0.5, v3(wide, deep, p.distance(q)), Quat::from_rotation_arc(glam::Vec3::Z, (q - p).normalize()), 0.0015, m);
    };
    leg([0.404, 0.076], [0.434, 0.121], 0.0110, 0.0070);
    leg([0.452, 0.076], [0.441, 0.121], 0.0110, 0.0070);
    leg([0.415, 0.090], [0.450, 0.090], 0.0090, 0.0050);
    b.rbox(v3(0.0, 0.1210, 0.4375), v3(0.0200, 0.0060, 0.0170), 0.0015, m);
    for s in [-1.0f32, 1.0] {
        b.rbox_rot(v3(s * 0.0090, 0.1290, 0.4375), v3(0.0028, 0.0180, 0.0130), Quat::from_rotation_z(-s * 0.16), 0.0010, m);
    }
    b.cyl(v3(0.0, 0.121, 0.4375), v3(0.0, 0.1345, 0.4375), 0.0016, 0.0011, 8, w);
    // Sling swivel under the tower
    b.rbox(v3(0.0, 0.0490, 0.431), v3(0.0080, 0.0080, 0.0140), 0.0015, m);
    torus(b, v3(0.0, 0.0375, 0.431), glam::Vec3::X, glam::Vec3::Y, 0.0095, 0.0016, 20, w);
    // Slotted flash hider
    b.loft(&[ring(0.558, 0.0092), ring(0.560, 0.0112), ring(0.568, 0.0112), ring(0.570, 0.0098), ring(0.573, 0.0098), ring(0.576, 0.0112), ring(0.617, 0.0112)], 14, false, false);
    for k in 0..6 {
        b.set_xf(Mat4::from_translation(v3(0.0, AXIS, 0.0)) * Mat4::from_rotation_z(k as f32 * FRAC_PI_4 * 4.0 / 3.0));
        slab(b, &|x, z, h| v3(x, 0.0108 + h, z), &rect(0.0, 0.595, 0.0036, 0.030, 0.0017), 0.0, 0.0008, 0.0001, 1, false, void());
    }
    b.set_xf(Mat4::IDENTITY);
    // `bore` orients itself by swept volume: a wider hole would turn this thin crown inside out.
    bore(b, AXIS, 0.620, 0.0112, 0.0050, m);
}

fn rear_sight(b: &mut MeshBuilder) {
    let (m, w) = (metal(), worn());
    b.rbox(v3(0.0, 0.0985, -0.018), v3(0.0250, 0.0090, 0.0300), 0.0020, m);
    b.cyl(v3(-0.0150, 0.1020, -0.012), v3(0.0150, 0.1020, -0.012), 0.0036, 0.0036, 10, w);
    // Raised leaf: two uprights around an aperture ring, windage drum
    for s in [-1.0f32, 1.0] {
        b.rbox_rot(v3(s * 0.0088, 0.1170, -0.013), v3(0.0040, 0.0280, 0.0060), Quat::from_rotation_z(s * 0.10), 0.0012, m);
    }
    b.rbox(v3(0.0, 0.1080, -0.013), v3(0.0170, 0.0070, 0.0050), 0.0012, m);
    torus(b, v3(0.0, 0.1240, -0.013), glam::Vec3::X, glam::Vec3::Y, 0.0052, 0.0018, 16, w);
    b.cyl(v3(-0.0120, 0.1110, -0.013), v3(-0.0175, 0.1110, -0.013), 0.0050, 0.0046, 12, w);
}

fn grip(b: &mut MeshBuilder) {
    b.mat(MAT_PLAIN);
    let (p, top, len) = (poly(), 0.006, 0.104);
    let tilt = Quat::from_rotation_x(0.22);
    // (fraction of length, half width, half depth)
    let keys = [(0.0f32, 0.0150f32, 0.0265f32), (0.14, 0.0138, 0.0215), (0.30, 0.0146, 0.0225), (0.42, 0.0150, 0.0245), (0.55, 0.0148, 0.0228), (0.78, 0.0148, 0.0232), (0.94, 0.0156, 0.0255), (1.0, 0.0142, 0.0235)];
    let mid = |t: f32| v3(0.0, top - len * t, -0.012 - 0.036 * t);
    let rings: Vec<Ring> = keys.iter().map(|&(t, w, d)| ry(0.0, mid(t).y, mid(t).z, w, d, p).p(3.0).tilt(tilt)).collect();
    b.loft(&rings, 20, true, true);
    // Checkering: rows of small pyramids that follow the side curvature
    let size = |t: f32| {
        let i = keys.iter().rposition(|k| k.0 <= t).unwrap_or(0).min(keys.len() - 2);
        let k = (t - keys[i].0) / (keys[i + 1].0 - keys[i].0);
        (keys[i].1 + (keys[i + 1].1 - keys[i].1) * k, keys[i].2 + (keys[i + 1].2 - keys[i].2) * k)
    };
    for s in [-1.0f32, 1.0] {
        let at = |u: f32, t: f32, h: f32| {
            let (w, d) = size(t);
            let x = w * (1.0 - (u.abs() / d).powi(3)).max(0.0).cbrt();
            mid(t) + tilt * v3(s * (x + h), 0.0, u)
        };
        for r in 0..13 {
            for c in 0..7 {
                let (u, t) = (-0.0135 + c as f32 * 0.0045, 0.27 + r as f32 * 0.047);
                let (du, dt) = (0.00215, 0.0215);
                let ring = [at(u - du, t, 0.0), at(u, t - dt, 0.0), at(u + du, t, 0.0), at(u, t + dt, 0.0)];
                let tip = at(u, t, 0.0015);
                for k in 0..4 {
                    let (e, f) = (ring[k], ring[(k + 1) % 4]);
                    b.tri(e, f, tip, mul_rgb(p, 1.35), (e + f) * 0.5 - at(u, t, -0.004));
                }
            }
        }
    }
    b.mat(MAT_GUNMETAL);
}

fn stock(b: &mut MeshBuilder) {
    let (m, w, p) = (metal(), worn(), poly());
    // Guide tube with six position notches along its underside spine
    b.cyl(v3(0.0, 0.0600, -0.050), v3(0.0, 0.0600, -0.240), 0.0145, 0.0145, 20, m);
    b.loft(&[rz(0.0, 0.0600, -0.074, 0.0150, 0.0150, w), rz(0.0, 0.0600, -0.071, 0.0190, 0.0190, w), rz(0.0, 0.0600, -0.062, 0.0190, 0.0190, w), rz(0.0, 0.0600, -0.059, 0.0150, 0.0150, w)], 20, false, false);
    b.rbox(v3(0.0, 0.0450, -0.150), v3(0.0090, 0.0090, 0.1500), 0.0015, m);
    for k in 0..6 {
        slab(b, &|x, z, h| v3(x, 0.0405 - h, z), &disc(0.0, -0.090 - k as f32 * 0.018, 0.0032), -0.001, 0.0005, 0.0001, 1, false, void());
    }
    // Sleeve, raked body, rubber butt pad
    b.mat(MAT_PLAIN);
    b.loft(&[rz(0.0, 0.0590, -0.128, 0.0180, 0.0180, p).p(2.6), rz(0.0, 0.0590, -0.132, 0.0205, 0.0205, p).p(2.6), rz(0.0, 0.0590, -0.280, 0.0205, 0.0215, p).p(2.6), rz(0.0, 0.0590, -0.284, 0.0190, 0.0200, p).p(2.6)], 20, true, true);
    let body = round_poly(&[[-0.284, -0.046], [-0.262, -0.048], [-0.134, 0.026], [-0.134, 0.058], [-0.284, 0.058]], 0.007, 3);
    plate(b, &body, 0.0165, 0.0040, p);
    plate(b, &round_poly(&[[-0.297, -0.052], [-0.281, -0.052], [-0.281, 0.079], [-0.292, 0.083], [-0.299, 0.070]], 0.004, 2), 0.0190, 0.0040, srgb(0.105, 0.105, 0.108));
    for k in 0..11 {
        b.bx(v3(0.0, -0.040 + k as f32 * 0.011, -0.2985), v3(0.0320, 0.0040, 0.0030), srgb(0.13, 0.13, 0.135));
    }
    for s in [-1.0f32, 1.0] {
        // Vent slots parallel to the lower edge, each with a raised frame
        for (z, y, len) in [(-0.178f32, 0.0226f32, 0.027f32), (-0.211, 0.0035, 0.027), (-0.244, -0.0156, 0.027)] {
            let (sn, cs) = 0.52f32.sin_cos();
            let slot = |l: f32, h: f32| rect(0.0, 0.0, l, h, h * 0.45).into_iter().map(|[a, c]| [z + a * cs - c * sn, y + a * sn + c * cs]).collect::<Vec<_>>();
            detail(b, s, &slot(len + 0.005, 0.0140), 0.012, 0.0176, mul_rgb(p, 1.35));
            detail(b, s, &slot(len, 0.0095), 0.012, 0.0180, void());
        }
        detail(b, s, &rect(-0.206, 0.0590, 0.110, 0.0080, 0.003), 0.012, 0.0222, mul_rgb(p, 1.3));
    }
    // Adjustment lever under the sleeve
    let lever = curve(&[v3(0.0, 0.0330, -0.128), v3(0.0, 0.0200, -0.146), v3(0.0, 0.0060, -0.172), v3(0.0, 0.0000, -0.186)], 3);
    let n = v3(0.0, -0.86, 0.50);
    strap(b, &lever.into_iter().map(|q| (q, n)).collect::<Vec<_>>(), 0.0170, 0.0045, mul_rgb(p, 1.4));
    // Rear sling loop at the toe
    b.mat(MAT_GUNMETAL);
    b.rbox(v3(0.0, -0.0480, -0.268), v3(0.0100, 0.0090, 0.0140), 0.0020, m);
    torus(b, v3(0.0, -0.0600, -0.268), glam::Vec3::Z, glam::Vec3::Y, 0.0100, 0.0017, 20, w);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::weapons::WeaponKind;

    #[test]
    fn trigger_is_concave_toward_the_muzzle() {
        let [top, .., tip] = TRIGGER;
        assert!(tip[1] > top[1]);
        for p in &TRIGGER[1..3] {
            let t = (p[0] - top[0]) / (tip[0] - top[0]);
            assert!(p[1] < top[1] + (tip[1] - top[1]) * t);
        }
    }

    /// The mesh must agree with the anchors shared with the marine rifle.
    #[test]
    fn carbine_matches_the_rifle_anchors() {
        let m = build();
        let k = WeaponKind::AssaultRifle;
        let front = m.vertices.iter().map(|v| v.position).max_by(|a, b| a[2].total_cmp(&b[2])).unwrap();
        let [y, z] = k.muzzle_local();
        assert!((front[2] - z).abs() < 0.002 && (front[1] - y).abs() < 0.015, "{front:?}");
        // The support palm presses the lower rail from below.
        let [_, py, pz] = k.support_local();
        let low = m.vertices.iter().map(|v| v.position).filter(|p| (p[2] - pz).abs() < 0.02).fold(f32::MAX, |a, p| a.min(p[1]));
        assert!((low - py).abs() < 0.006, "underside at {low}, palm at {py}");
        let tris = m.indices.len() / 3;
        println!("carbine: {tris} tris");
        assert!(tris <= 16_000, "{tris}");
    }
}
