//! Black carbine carried by the police officer: an exterior render mesh with invented, unmarked
//! details. Same grip, muzzle and support-hand anchors as `weapons::rifle`, so poses, tracers
//! and flashes are shared. Grip at the origin, barrel along +Z, right side = -X.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

use glam::{Mat4, Quat, Vec3};

use toaster_engine::mesh::builder::*;
use super::officer::{curve, disc, rect, round_poly, slab, torus};
use toaster_engine::mesh::plate::pierced;
use super::weapons::{bore, curved_mag};
use toaster_engine::types::*;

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
    let mut b = MeshBuilder::new(MAT_ANODIZED);
    receiver(&mut b);
    handguard(&mut b);
    front_end(&mut b);
    rear_sight(&mut b);
    grip(&mut b);
    b.mat(MAT_ANODIZED);
    curved_mag(&mut b, v3(0.0, -0.020, 0.118), 0.150, 0.0120, 0.031, 0.34, metal());
    stock(&mut b);
    b.finish()
}

fn receiver(b: &mut MeshBuilder) {
    let (m, w) = (metal(), worn());
    // Lower housing, flared magazine well, stock tower
    let lower = [[-0.0470, 0.0020], [0.0840, -0.0040], [0.1500, 0.0080], [0.1560, 0.0440], [-0.0340, 0.0440], [-0.0340, 0.0800], [-0.0600, 0.0800], [-0.0600, 0.0340]];
    pierced(b, &round_poly(&lower, 0.0060, 3), &[], 0.0160, 0.0014, m, mul_rgb(m, 1.5));
    plate(b, &round_poly(&[[0.080, -0.030], [0.154, -0.030], [0.156, 0.040], [0.080, 0.040]], 0.005, 2), 0.0180, 0.0030, m);
    plate(b, &rect(0.117, -0.028, 0.082, 0.010, 0.003), 0.0200, 0.0022, w);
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
    }
    detail(b, -1.0, &rect(0.070, 0.022, 0.022, 0.018, 0.004), 0.012, 0.0172, m);
    detail(b, -1.0, &disc(0.070, 0.022, 0.0050), 0.012, 0.0195, w);
    detail(b, 1.0, &round_poly(&[[0.066, 0.014], [0.078, 0.014], [0.080, 0.036], [0.064, 0.036]], 0.003, 2), 0.012, 0.0205, w);
    // T-shaped rear handle
    b.rbox(v3(0.0, 0.0835, -0.050), v3(0.046, 0.0070, 0.013), 0.0020, w);
    trigger_group(b);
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
        b.rbox_rot((p + q) * 0.5, v3(wide, deep, p.distance(q)), Quat::from_rotation_arc(Vec3::Z, (q - p).normalize()), 0.0015, m);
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
    torus(b, v3(0.0, 0.0375, 0.431), Vec3::X, Vec3::Y, 0.0095, 0.0016, 20, w);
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
    torus(b, v3(0.0, 0.1240, -0.013), Vec3::X, Vec3::Y, 0.0052, 0.0018, 16, w);
    b.cyl(v3(-0.0120, 0.1110, -0.013), v3(-0.0175, 0.1110, -0.013), 0.0050, 0.0046, 12, w);
}

/// Flat trigger bow with a straight floor, and a curved blade that tapers to its tip.
fn trigger_group(b: &mut MeshBuilder) {
    let (m, w) = (metal(), worn());
    let bow = round_poly(&[[0.0020, -0.0100], [0.0150, -0.0320], [0.0700, -0.0320], [0.0835, -0.0240], [0.0835, 0.0060], [0.0020, 0.0060]], 0.0090, 4);
    let opening = round_poly(&[[0.0060, -0.0085], [0.0175, -0.0290], [0.0685, -0.0290], [0.0795, -0.0215], [0.0795, 0.0040], [0.0060, 0.0040]], 0.0085, 4);
    pierced(b, &bow, &[opening], 0.0058, 0.0008, m, mul_rgb(m, 1.5));
    // Hinge lug and its pin at the magazine well
    pierced(b, &round_poly(&[[0.0740, -0.0290], [0.0830, -0.0290], [0.0830, -0.0170], [0.0760, -0.0170]], 0.0025, 2), &[], 0.0080, 0.0010, m, mul_rgb(m, 1.5));
    b.cyl(v3(-0.0086, -0.0235, 0.0792), v3(0.0086, -0.0235, 0.0792), 0.0016, 0.0016, 10, w);
    let mid = curve(&TRIGGER.map(|[y, z]| v3(0.0, y, z)), 4);
    let last = mid.len() - 1;
    let edge = |k: usize, side: f32| {
        let d = (mid[(k + 1).min(last)] - mid[k.saturating_sub(1)]).normalize();
        let r = 0.0036 - 0.0016 * k as f32 / last as f32;
        [mid[k].z - d.y * r * side, mid[k].y + d.z * r * side]
    };
    // Down the rear edge, around the tip, up the front edge
    let end = mid[last] + (mid[last] - mid[last - 1]).normalize() * 0.0016;
    let blade: Vec<[f32; 2]> = (0..=last).map(|k| edge(k, -1.0)).chain([[end.z, end.y]]).chain((0..=last).rev().map(|k| edge(k, 1.0))).collect();
    pierced(b, &blade, &[], 0.0040, 0.0012, w, mul_rgb(w, 1.25));
}

/// Side view of the grip: (y, front z, back z, half width).
const GRIP: [[f32; 4]; 13] = [
    [0.0100, 0.0125, -0.0360, 0.0128],
    [0.0010, 0.0115, -0.0400, 0.0132],
    [-0.0070, 0.0070, -0.0430, 0.0130],
    [-0.0150, 0.0025, -0.0420, 0.0127],
    [-0.0240, 0.0002, -0.0408, 0.0128],
    [-0.0310, 0.0012, -0.0418, 0.0134],
    [-0.0370, 0.0014, -0.0440, 0.0139],
    [-0.0430, -0.0048, -0.0466, 0.0143],
    [-0.0540, -0.0088, -0.0512, 0.0147],
    [-0.0680, -0.0126, -0.0556, 0.0149],
    [-0.0820, -0.0158, -0.0592, 0.0149],
    [-0.0940, -0.0180, -0.0622, 0.0152],
    [-0.1010, -0.0192, -0.0640, 0.0154],
];

/// Grip surface: `t` in 0..1 from top to heel, `a` = angle from the front strap toward +X.
fn grip_point(t: f32, a: f32, h: f32) -> Vec3 {
    let at = |t: f32, a: f32| {
        let x = t.clamp(0.0, 1.0) * (GRIP.len() - 1) as f32;
        let i = (x as usize).min(GRIP.len() - 2);
        let f = x - i as f32;
        let k = |j: isize| GRIP[(i as isize + j).clamp(0, GRIP.len() as isize - 1) as usize];
        let (p, q, r, s) = (k(-1), k(0), k(1), k(2));
        let [y, zf, zb, w] = [0, 1, 2, 3].map(|c| q[c] + 0.5 * f * (r[c] - p[c] + f * (2.0 * p[c] - 5.0 * q[c] + 4.0 * r[c] - s[c] + f * (3.0 * (q[c] - r[c]) + s[c] - p[c]))));
        let (sn, cs) = a.sin_cos();
        let pw = |v: f32| v.signum() * v.abs().powf(2.0 / 2.7);
        let dz = pw(cs) * (zf - zb) * 0.5;
        // Egg section: slimmer front strap. The heel is cut square to the raked axis.
        v3(pw(sn) * w * (1.0 - 0.13 * cs), y - 0.30 * dz * smooth(0.25, 1.0, t), (zf + zb) * 0.5 + dz)
    };
    let p = at(t, a);
    if h == 0.0 {
        return p;
    }
    let (e, d) = (1e-3, if t > 0.99 { -4e-3 } else { 4e-3 });
    let n = (at(t + d, a) - p).cross(at(t, a + e) - p).normalize_or(Vec3::X);
    let out = v3(a.sin(), 0.0, a.cos());
    p + if n.dot(out) < 0.0 { -n } else { n } * h
}

fn grip(b: &mut MeshBuilder) {
    b.mat(MAT_MOLDED);
    let p = poly();
    const ROWS: usize = 30;
    const SIDES: usize = 32;
    let ring = |t: f32, k: f32, up: f32| -> Vec<Vec3> {
        let c = (grip_point(t, 0.0, 0.0) + grip_point(t, PI, 0.0)) * 0.5;
        (0..SIDES).map(|i| c + (grip_point(t, i as f32 / SIDES as f32 * TAU, 0.0) - c) * k + v3(0.0, up, 0.0)).collect()
    };
    let mut rows: Vec<Vec<Vec3>> = (0..=ROWS).map(|r| ring(r as f32 / ROWS as f32, 1.0, 0.0)).collect();
    rows.push(ring(1.0, 0.965, -0.0012));
    b.skin(&rows, true, true, p);
    // Hollow heel: flat lip, then a dark well
    b.skin(&[ring(1.0, 0.965, -0.0012), ring(1.0, 0.86, -0.0012)], true, true, mul_rgb(p, 1.2));
    b.skin(&[ring(1.0, 0.86, -0.0012), ring(1.0, 0.82, 0.0100), ring(1.0, 0.02, 0.0110)], true, true, mul_rgb(p, 0.25));
    // Fine diamond checkering on both side panels, clipped to a raked border
    let (da, dt) = (0.052f32, 0.0148f32);
    for s in [-1.0f32, 1.0] {
        for r in 0..38 {
            for c in 0..11 {
                let (a, t) = (0.98 + (c as f32 * 2.0 + (r % 2) as f32) * da, 0.455 + r as f32 * dt);
                if t > 0.955 || a > 2.12 {
                    continue;
                }
                let at = |a: f32, t: f32, h: f32| grip_point(t, s * a, h);
                let base = [at(a - da, t, 0.0001), at(a, t - dt, 0.0001), at(a + da, t, 0.0001), at(a, t + dt, 0.0001)];
                let (tip, core) = (at(a, t, 0.0010), at(a, t, -0.0040));
                for k in 0..4 {
                    let (e, f) = (base[k], base[(k + 1) % 4]);
                    b.tri(e, f, tip, mul_rgb(p, 1.12), (e + f) * 0.5 - core);
                }
            }
        }
    }
    // Horizontal ribs on the front strap below the finger rest, and on the backstrap
    for (center, half, t0, n) in [(0.0f32, 0.62f32, 0.62f32, 13), (PI, 0.60, 0.36, 21)] {
        for r in 0..n {
            let t = t0 + r as f32 * 0.0275;
            let line = |t: f32, h: f32| -> Vec<Vec3> {
                (0..=4).map(|k| (k as f32 / 2.0 - 1.0, k)).map(|(u, k)| grip_point(t, center + u * half, if k == 0 || k == 4 { -0.0002 } else { h })).collect()
            };
            b.skin(&[line(t - 0.0095, -0.0002), line(t, 0.0009), line(t + 0.0095, -0.0002)], false, true, mul_rgb(p, 1.08));
        }
    }
    b.mat(MAT_ANODIZED);
}

fn stock(b: &mut MeshBuilder) {
    let (m, w, p) = (metal(), worn(), poly());
    let ring = |z: f32, r: f32| rz(0.0, 0.0600, z, r, r, m);
    // Guide tube, end plate and notched castle nut
    b.cyl(v3(0.0, 0.0600, -0.050), v3(0.0, 0.0600, -0.240), 0.0145, 0.0145, 24, m);
    pierced(b, &round_poly(&[[-0.0640, 0.0360], [-0.0600, 0.0330], [-0.0600, 0.0800], [-0.0640, 0.0800]], 0.0010, 1), &[], 0.0160, 0.0010, m, mul_rgb(m, 1.5));
    b.loft(&[ring(-0.0760, 0.0150), ring(-0.0750, 0.0176), ring(-0.0650, 0.0176), ring(-0.0640, 0.0160)], 24, false, false);
    for k in 0..8 {
        b.set_xf(Mat4::from_translation(v3(0.0, 0.0600, 0.0)) * Mat4::from_rotation_z(k as f32 * FRAC_PI_4 + 0.2));
        b.bx(v3(0.0, 0.0170, -0.0735), v3(0.0042, 0.0018, 0.0040), void());
    }
    b.set_xf(Mat4::IDENTITY);
    // Spine under the tube with its six position holes
    b.rbox(v3(0.0, 0.0445, -0.1550), v3(0.0096, 0.0090, 0.1560), 0.0015, m);
    for k in 0..6 {
        slab(b, &|x, z, h| v3(x, 0.0400 - h, z), &disc(0.0, -0.086 - k as f32 * 0.0175, 0.0030), -0.001, 0.0005, 0.0001, 1, false, void());
    }

    b.mat(MAT_MOLDED);
    let edge = mul_rgb(p, 1.35);
    // Sleeve around the tube: thick front lip, slightly flattened sides
    let sleeve = |z: f32, r: f32, c: Rgb| rz(0.0, 0.0600, z, r * 0.95, r, c).p(2.5);
    b.loft(&[sleeve(-0.1270, 0.0152, p), sleeve(-0.1270, 0.0196, p), sleeve(-0.1284, 0.0212, p), sleeve(-0.1370, 0.0212, p), sleeve(-0.1384, 0.0203, p), sleeve(-0.2860, 0.0208, p)], 28, false, true);
    // Body in two depths: a rim that follows the belly, and a recessed web with open vents
    let belly = [[-0.2880f32, -0.0510f32], [-0.2700, -0.0510], [-0.2540, -0.0450], [-0.2320, -0.0290], [-0.2030, -0.0075], [-0.1740, 0.0120], [-0.1520, 0.0230], [-0.1310, 0.0280]];
    let outer: Vec<_> = belly.iter().copied().chain([[-0.1310, 0.0560], [-0.2880, 0.0560]]).collect();
    let inner = [[-0.2770f32, -0.0420f32], [-0.2690, -0.0420], [-0.2580, -0.0375], [-0.2360, -0.0215], [-0.2070, 0.0000], [-0.1780, 0.0195], [-0.1560, 0.0310], [-0.1480, 0.0400], [-0.2770, 0.0400]];
    pierced(b, &round_poly(&outer, 0.0070, 3), &[round_poly(&inner, 0.0050, 3)], 0.0172, 0.0016, p, edge);
    let vents: Vec<_> = [(-0.1905f32, 0.0238f32, 0.021f32), (-0.2160, 0.0062, 0.025), (-0.2430, -0.0130, 0.025)]
        .iter()
        .map(|&(z, y, len)| {
            let (sn, cs) = 0.625f32.sin_cos();
            round_poly(&[[-len * 0.5, -0.0045], [len * 0.5, -0.0045], [len * 0.5, 0.0045], [-len * 0.5, 0.0045]], 0.0044, 4).into_iter().map(|[a, c]| [z + a * cs - c * sn, y + a * sn + c * cs]).collect::<Vec<_>>()
        })
        .collect();
    pierced(b, &round_poly(&outer, 0.0070, 2), &vents, 0.0118, 0.0010, mul_rgb(p, 0.9), edge);
    // Two stiffening ribs along the sleeve
    for s in [-1.0f32, 1.0] {
        for y in [0.0540f32, 0.0640] {
            detail(b, s, &rect(-0.2130, y, 0.1300, 0.0034, 0.0015), 0.012, 0.0209, p);
        }
    }
    // Release lever: separate part hanging under the front, with its pin
    let lever = [[-0.1360f32, 0.0400f32], [-0.1390, 0.0260], [-0.1500, 0.0190], [-0.1700, 0.0085], [-0.1810, -0.0010], [-0.1780, -0.0045], [-0.1620, 0.0055], [-0.1390, 0.0170], [-0.1240, 0.0270], [-0.1240, 0.0400]];
    pierced(b, &round_poly(&lever, 0.0030, 2), &[], 0.0092, 0.0012, mul_rgb(p, 1.15), edge);
    for k in 0..5 {
        let f = k as f32 / 4.0;
        b.bx_rot(v3(0.0, 0.0098 - 0.0080 * f, -0.1520 - 0.0160 * f), v3(0.0160, 0.0016, 0.0016), Quat::from_rotation_x(0.45), edge);
    }
    // Butt pad: dark parting line, softly crowned rubber with fine ribs
    let rubber = srgb(0.115, 0.115, 0.118);
    let pad = |z: f32, k: f32, c: Rgb| rz(0.0, 0.0145, z, 0.0192 * k, 0.0680 * k, c).p(5.0);
    b.loft(&[pad(-0.2840, 0.93, void()), pad(-0.2885, 0.93, void())], 32, true, false);
    b.loft(&[pad(-0.2880, 0.90, rubber), pad(-0.2880, 0.98, rubber), pad(-0.2892, 1.0, rubber), pad(-0.2965, 1.0, rubber), pad(-0.2985, 0.975, rubber), pad(-0.2992, 0.93, rubber)], 32, false, true);
    for k in 0..22 {
        let dy = -0.0578 + k as f32 * 0.0055;
        let hw = 0.0172 * (1.0 - (dy / 0.0660).abs().powi(5)).max(0.0).powf(0.2);
        let (y, z) = (0.0145 + dy, -0.2990);
        let line = |y: f32, z: f32, hw: f32| vec![v3(-hw, y, z), v3(hw, y, z)];
        b.skin(&[line(y - 0.0019, z, hw), line(y, z - 0.0014, hw - 0.001), line(y + 0.0019, z, hw)], false, true, mul_rgb(rubber, 1.15));
    }
    // Rear sling loop at the toe
    b.mat(MAT_ANODIZED);
    b.rbox(v3(0.0, -0.0525, -0.268), v3(0.0100, 0.0070, 0.0140), 0.0020, m);
    torus(b, v3(0.0, -0.0640, -0.268), Vec3::Z, Vec3::Y, 0.0095, 0.0016, 24, w);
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
        assert!(tris <= 22_000, "{tris}");
    }
}
