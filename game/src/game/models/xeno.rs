//! Biomechanical xenomorph. Part ids: 0 torso, 1 head, 2/3 arms, 4/5 legs, 6 tail root, 7 tail tip.
//! Pivots must match `shaders/anim_xeno.wgsl`: hip (0,0.76,0), neck (0,1.44,0.02),
//! shoulders (+-0.30,1.32,0.04), hips (+-0.16,0.76,-0.02), tail root (0,0.78,-0.18), mid (0,0.86,-1.15).
//! Light palette: the instance tint (near black) and the wet chitin material do the look.

use glam::{Mat4, Quat, Vec3};

use toaster_engine::mesh::builder::*;
use toaster_engine::types::*;

const HI: Rgb = [0.95, 0.95, 0.97];
const MID: Rgb = [0.70, 0.71, 0.74];
const LOW: Rgb = [0.40, 0.41, 0.44];
const TEETH: Rgb = [1.0, 1.0, 1.0];

/// Segmented limb: smooth muscle spindle with a raised tendon and joint knuckles.
fn limb(b: &mut MeshBuilder, a: Vec3, e: Vec3, r0: f32, r1: f32, sides: usize) {
    let d = e - a;
    let at = |t: f32| a + d * t;
    b.tube_c(&[(at(-0.04), r0 * 0.55, MID), (at(0.04), r0 * 1.10, HI), (at(0.14), r0 * 0.86, LOW), (at(0.34), r0 * 1.12, HI), (at(0.66), (r0 + r1) * 0.44, MID), (at(0.90), r1 * 0.92, LOW), (at(0.97), r1 * 1.25, HI), (at(1.04), r1 * 0.6, MID)], sides, true);
    if b.detail() {
        let side = d.cross(Vec3::X).normalize_or(Vec3::Z);
        b.tube_c(&[(at(0.06) + side * r0 * 0.9, 0.010, HI), (at(0.45) + side * r0 * 1.15, 0.013, HI), (at(0.92) + side * r1 * 0.9, 0.007, MID)], 6, true);
    }
}

pub fn build(lod: u8) -> MeshData {
    let mut b = MeshBuilder::with_lod(MAT_CHITIN, lod);

    // --- Torso: wasp waist flaring into a ribbed, keeled thorax.
    b.part(0);
    b.loft(
        &[
            ry(0.0, 0.660, -0.045, 0.050, 0.055, LOW),
            ry(0.0, 0.710, -0.040, 0.125, 0.095, MID),
            ry(0.0, 0.780, -0.035, 0.132, 0.098, HI),
            ry(0.0, 0.860, -0.020, 0.088, 0.074, LOW),
            ry(0.0, 0.960, -0.005, 0.082, 0.076, LOW),
            ry(0.0, 1.060, 0.012, 0.120, 0.104, MID),
            ry(0.0, 1.180, 0.026, 0.158, 0.126, MID),
            ry(0.0, 1.300, 0.022, 0.176, 0.118, HI),
            ry(0.0, 1.380, 0.010, 0.140, 0.092, MID),
            ry(0.0, 1.430, 0.012, 0.070, 0.062, LOW),
        ],
        16,
        true,
        true,
    );
    let ribs = if b.detail() { 7 } else { 0 };
    for k in 0..ribs {
        let t = k as f32 / ribs as f32;
        let y = 1.030 + t * 0.300;
        let r = 0.118 + (t * 2.6).sin() * 0.066;
        for s in [-1.0f32, 1.0] {
            let path: Vec<_> = (0..6)
                .map(|i| {
                    let a = 0.16 + i as f32 * 0.46;
                    (v3(s * a.sin() * r * 1.08, y + 0.050 - (i as f32 - 2.0).abs() * 0.018, a.cos() * r * 0.88 + 0.020), 0.0135 - i as f32 * 0.0012, HI)
                })
                .collect();
            b.tube_c(&path, 7, true);
        }
    }
    // Sternum keel, pelvic blades, abdominal cables
    b.tube_c(&[(v3(0.0, 1.345, 0.118), 0.018, HI), (v3(0.0, 1.220, 0.152), 0.024, HI), (v3(0.0, 1.080, 0.128), 0.016, MID), (v3(0.0, 0.980, 0.082), 0.008, LOW)], 8, true);
    for s in [-1.0f32, 1.0] {
        if b.detail() {
            b.tube_c(&[(v3(s * 0.050, 1.040, 0.090), 0.016, MID), (v3(s * 0.046, 0.930, 0.070), 0.015, LOW), (v3(s * 0.060, 0.820, 0.060), 0.017, MID)], 7, true);
        }
        b.blob(v3(s * 0.105, 0.780, -0.015), v3(0.050, 0.068, 0.078), 2.6, Quat::from_rotation_z(s * 0.35), 12, HI);
        // Shoulder girdle: clavicle strut and deltoid shell reaching the arm pivot
        b.tube_c(&[(v3(s * 0.030, 1.365, 0.085), 0.020, MID), (v3(s * 0.160, 1.385, 0.080), 0.024, HI), (v3(s * 0.275, 1.345, 0.045), 0.030, HI)], 8, true);
        b.blob(v3(s * 0.225, 1.330, 0.018), v3(0.088, 0.058, 0.066), 2.4, Quat::from_rotation_z(-s * 0.25), 12, HI);
        // Dorsal tubes
        for (x, len, up) in [(0.120f32, 0.42f32, 0.30f32), (0.062, 0.36, 0.20)] {
            let root = v3(s * x, 1.315, -0.070);
            let tip = root + v3(s * x * 0.75, up, -len);
            let mid = root + v3(s * x * 0.35, up * 0.72, -len * 0.38);
            b.tube_c(&[(root, 0.040, LOW), (root.lerp(mid, 0.55) + v3(0.0, 0.03, 0.0), 0.034, MID), (mid, 0.036, HI), (mid.lerp(tip, 0.5), 0.032, MID), (tip, 0.036, HI), (tip + (tip - mid) * 0.02, 0.022, [0.05; 3])], 9, true);
        }
    }
    // Vertebral crest
    let verts = if b.detail() { 9 } else { 0 };
    for k in 0..verts {
        let t = k as f32 / (verts - 1) as f32;
        let y = 0.800 + t * 0.560;
        let z = -0.120 - (t * 3.0).sin() * 0.018 + if t < 0.4 { 0.030 * (1.0 - t / 0.4) - 0.02 } else { 0.0 };
        b.blob(v3(0.0, y, z), v3(0.026, 0.024, 0.042), 2.6, Quat::from_rotation_x(0.55), 8, HI);
    }

    // --- Head: elongated smooth carapace, lipless jaws, tendons, inner mouth.
    b.part(1);
    b.tube_c(&[(v3(0.0, 1.360, 0.000), 0.066, LOW), (v3(0.0, 1.440, 0.040), 0.054, MID), (v3(0.0, 1.530, 0.080), 0.060, LOW)], 12, true);
    let dome = [
        (0.455f32, 1.545f32, 0.030f32, 0.026f32),
        (0.435, 1.558, 0.054, 0.048),
        (0.370, 1.580, 0.074, 0.070),
        (0.270, 1.608, 0.088, 0.086),
        (0.140, 1.640, 0.097, 0.096),
        (0.000, 1.670, 0.102, 0.100),
        (-0.150, 1.692, 0.102, 0.098),
        (-0.300, 1.696, 0.094, 0.088),
        (-0.430, 1.680, 0.076, 0.070),
        (-0.520, 1.655, 0.048, 0.046),
        (-0.560, 1.640, 0.016, 0.016),
    ];
    let m = b.mark();
    let rings: Vec<Ring> = dome.iter().map(|&(z, y, rx, ryy)| rz(0.0, y, z, rx, ryy, HI)).collect();
    b.loft(&rings, 20, true, true);
    b.sculpt(m, |p, _| {
        // Flatten the underside and pinch a brow ridge above the jaw line.
        let axis = 1.60 + smooth(0.4, -0.1, p.z) * 0.08;
        let under = smooth(axis, axis - 0.07, p.y);
        v3(p.x * (1.0 - 0.16 * under), p.y + under * 0.022, p.z)
    });
    b.paint(m, |p, _, c| mul_rgb(c, 0.72 + 0.28 * smooth(1.56, 1.68, p.y)));
    for s in [-1.0f32, 1.0] {
        // Lateral skull rail and cheek tendons
        b.tube_c(&[(v3(s * 0.052, 1.548, 0.400), 0.012, HI), (v3(s * 0.088, 1.570, 0.230), 0.018, HI), (v3(s * 0.104, 1.615, 0.000), 0.020, MID), (v3(s * 0.094, 1.640, -0.260), 0.016, MID), (v3(s * 0.050, 1.632, -0.480), 0.009, LOW)], 8, true);
        if b.detail() {
            for k in 0..3 {
                let z = 0.215 + k as f32 * 0.040;
                b.tube_c(&[(v3(s * 0.070, 1.555, z), 0.0075, MID), (v3(s * 0.066, 1.515, z + 0.015), 0.0050, HI), (v3(s * 0.050, 1.478, z + 0.010), 0.0070, MID)], 6, true);
            }
        }
    }
    // Lower jaw slung open
    b.loft(&[rz(0.0, 1.500, 0.120, 0.056, 0.032, LOW), rz(0.0, 1.478, 0.220, 0.056, 0.026, MID), rz(0.0, 1.462, 0.330, 0.046, 0.021, HI), rz(0.0, 1.462, 0.400, 0.030, 0.017, HI), rz(0.0, 1.468, 0.422, 0.010, 0.008, MID)], 12, true, true);
    b.tube_c(&[(v3(0.0, 1.512, 0.200), 0.026, LOW), (v3(0.0, 1.508, 0.350), 0.021, MID), (v3(0.0, 1.508, 0.395), 0.023, HI)], 8, true);
    let fangs = if b.detail() { 7 } else { 0 };
    for k in 0..fangs {
        let a = (k as f32 / (fangs - 1) as f32 - 0.5) * 2.1;
        let (x, z) = (a.sin() * 0.044, 0.380 + a.cos() * 0.052);
        let long = if k == 1 || k == fangs - 2 { 1.45 } else { 1.0 };
        b.cyl(v3(x, 1.535, z), v3(x * 0.94, 1.535 - 0.030 * long, z + 0.004), 0.0062, 0.0008, 6, TEETH);
        b.cyl(v3(x * 0.82, 1.470, z - 0.022), v3(x * 0.80, 1.470 + 0.024 * long, z - 0.018), 0.0054, 0.0008, 6, TEETH);
    }

    // --- Arms and legs
    for (k, s) in [-1.0f32, 1.0].into_iter().enumerate() {
        let k = k as i8;
        b.set_xf(if s > 0.0 { Mat4::IDENTITY } else { mirror_x() });
        b.part(2 + k);
        let (sh, el, wr) = (v3(0.300, 1.340, 0.040), v3(0.362, 1.010, -0.030), v3(0.340, 0.700, 0.045));
        limb(&mut b, sh, el, 0.056, 0.036, 10);
        limb(&mut b, el, wr, 0.042, 0.028, 10);
        // Elbow spur
        b.tube_c(&[(el, 0.028, HI), (el + v3(0.012, 0.030, -0.080), 0.016, MID), (el + v3(0.014, 0.075, -0.150), 0.002, HI)], 7, true);
        b.blob(wr + v3(0.0, -0.035, 0.012), v3(0.026, 0.044, 0.042), 2.5, Quat::IDENTITY, 10, MID);
        for f in (0..4).step_by(if b.detail() { 1 } else { 3 }) {
            let z = -0.030 + f as f32 * 0.026;
            let p = wr + v3(0.0, -0.070, z + 0.008);
            let l = [0.85f32, 1.05, 1.0, 0.8][f];
            b.tube_c(&[(p, 0.0115, MID), (p + v3(0.012, -0.060 * l, z * 0.35 + 0.010), 0.0120, HI), (p + v3(0.002, -0.118 * l, z * 0.55 + 0.030), 0.0085, MID), (p + v3(-0.020, -0.172 * l, z * 0.6 + 0.062), 0.0012, HI)], 7, true);
        }

        b.part(4 + k);
        let (hip, kn, an, toe) = (v3(0.160, 0.760, -0.020), v3(0.200, 0.450, 0.170), v3(0.200, 0.170, -0.130), v3(0.192, 0.028, 0.060));
        limb(&mut b, hip + v3(0.0, 0.020, 0.0), kn, 0.082, 0.046, 12);
        limb(&mut b, kn, an, 0.054, 0.030, 10);
        limb(&mut b, an, toe, 0.036, 0.028, 9);
        b.blob(kn + v3(0.0, 0.012, 0.022), v3(0.044, 0.062, 0.040), 2.5, Quat::from_rotation_x(-0.5), 10, HI);
        // Heel spur and splayed talons
        b.tube_c(&[(an, 0.026, MID), (an + v3(0.0, 0.040, -0.080), 0.014, HI), (an + v3(0.0, 0.105, -0.135), 0.002, HI)], 7, true);
        for x in [-0.046f32, 0.046, 0.0].into_iter().take(if b.detail() { 3 } else { 2 }) {
            b.tube_c(&[(toe, 0.022, MID), (toe + v3(x * 0.7, 0.006, 0.050), 0.018, HI), (toe + v3(x * 1.2, -0.010, 0.100), 0.013, MID), (toe + v3(x * 1.45, -0.027, 0.150), 0.0015, HI)], 7, true);
        }
    }
    b.set_xf(Mat4::IDENTITY);

    // --- Tail: beaded vertebrae with dorsal spines, ending in a bladed stinger.
    let root = |t: f32| v3(0.0, 0.780 + 0.080 * t, -0.180 - 0.970 * t);
    let tip = |t: f32| v3(0.0, 0.860 + 0.220 * t.powf(1.2), -1.150 - 0.950 * t);
    for (part, r0, r1, n, curve) in [(6i8, 0.084f32, 0.050f32, 10usize, &root as &dyn Fn(f32) -> Vec3), (7, 0.050, 0.020, 11, &tip)] {
        b.part(part);
        let n = if b.detail() { n } else { 3 };
        let mut pts = Vec::with_capacity(n * 2 + 2);
        if part == 6 {
            pts.push((v3(0.0, 0.775, -0.060), 0.070, LOW));
        }
        for k in 0..=n * 2 {
            let t = k as f32 / (n * 2) as f32;
            let r = r0 + (r1 - r0) * t;
            pts.push(if k % 2 == 0 { (curve(t), r * 0.74, LOW) } else { (curve(t), r * 1.06, HI) });
        }
        b.tube_c(&pts, 10, true);
        for k in 0..n {
            let t = (k as f32 + 0.5) / n as f32;
            let r = r0 + (r1 - r0) * t;
            let p = curve(t) + v3(0.0, r * 0.85, 0.0);
            b.cyl(p, p + v3(0.0, r * 0.95, -r * 1.10), r * 0.34, 0.0015, 6, MID);
        }
    }
    let br = v3(0.0, 1.080, -2.100);
    let blade = |t: f32, w: f32, h: f32| {
        let c = br + v3(0.0, 0.110 * t, -0.360 * t);
        Ring { c, u: Vec3::X * w, v: v3(0.0, 0.95, 0.30) * h, p: 1.5, col: HI }
    };
    b.loft(&[blade(-0.08, 0.018, 0.018), blade(0.10, 0.016, 0.030), blade(0.24, 0.015, 0.072), blade(0.45, 0.012, 0.056), blade(0.75, 0.008, 0.030), blade(1.0, 0.001, 0.002)], 10, true, true);
    b.finish()
}
