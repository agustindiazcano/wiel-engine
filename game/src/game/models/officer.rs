//! Police tactical officer: navy uniform, plate carrier, duty belt, ballistic helmet.
//! Same skeleton, pivots and palm contact plane as `soldier`, so every pose and weapon anchor
//! is shared. Facing +Z, +Y up; the anatomical right side is -X.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Quat, Vec3};

use toaster_engine::mesh::builder::*;
use super::soldier::{BOOT, SHIN};
use toaster_engine::types::*;

fn navy() -> Rgb {
    srgb(0.165, 0.205, 0.320)
}
/// Plate carrier and pouches: a darker nylon than the uniform.
fn carrier() -> Rgb {
    srgb(0.130, 0.155, 0.235)
}
fn webbing() -> Rgb {
    srgb(0.165, 0.195, 0.285)
}
fn black() -> Rgb {
    srgb(0.135, 0.135, 0.145)
}
fn gold() -> Rgb {
    srgb(0.86, 0.66, 0.26)
}
fn steel() -> Rgb {
    srgb(0.66, 0.67, 0.69)
}

// ---------------------------------------------------------------------------- modeling helpers

fn catmull(a: f32, b: f32, c: f32, d: f32, t: f32) -> f32 {
    b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
}

fn catmull3(k: &[Vec3], i: usize, t: f32) -> Vec3 {
    let at = |j: isize| k[j.clamp(0, k.len() as isize - 1) as usize];
    let i = i as isize;
    let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
    v3(catmull(a.x, b.x, c.x, d.x, t), catmull(a.y, b.y, c.y, d.y, t), catmull(a.z, b.z, c.z, d.z, t))
}

/// Subdivides a control polyline into a smooth curve.
pub(super) fn curve(keys: &[Vec3], sub: usize) -> Vec<Vec3> {
    let mut out: Vec<Vec3> = (0..keys.len() - 1).flat_map(|i| (0..sub).map(move |s| catmull3(keys, i, s as f32 / sub as f32))).collect();
    out.push(keys[keys.len() - 1]);
    out
}

/// Loft whose cross-sections are spline-interpolated between the key rings.
fn soft_loft(b: &mut MeshBuilder, keys: &[Ring], sub: usize, sides: usize, caps: bool) {
    let (c, r): (Vec<Vec3>, Vec<Vec3>) = keys.iter().map(|k| (k.c, v3(k.u.x, k.p, k.v.z))).unzip();
    let (c, r) = (curve(&c, sub), curve(&r, sub));
    let rings: Vec<Ring> = c.iter().zip(&r).map(|(c, r)| ry(c.x, c.y, c.z, r.x, r.z, keys[0].col).p(r.y)).collect();
    b.loft(&rings, sides, caps, caps);
}

/// Cloth folds: ridged noise stretched around the limb, strongest near the bend heights.
fn folds(b: &mut MeshBuilder, m: Mark, amp: f32, bends: &[f32]) {
    b.sculpt(m, |p, n| {
        let near = bends.iter().map(|&y| (-((p.y - y) / 0.065).powi(2)).exp()).fold(0.0f32, f32::max);
        let q = v3(p.x * 9.0, p.y * 30.0 + p.x * 13.0 - p.z * 9.0, p.z * 9.0);
        let ridge = 1.0 - (2.0 * fbm3(q, 2) - 1.0).abs() * 2.2;
        let soft = fbm3(p * 13.0 + Vec3::splat(5.0), 2) - 0.5;
        p + n * (amp * ((ridge - 0.55) * (0.45 + 0.85 * near) + soft * 1.1))
    });
}

/// Rounded convex polygon, counter-clockwise.
pub(super) fn round_poly(pts: &[[f32; 2]], r: f32, seg: usize) -> Vec<[f32; 2]> {
    let n = pts.len();
    let sub = |a: [f32; 2], b: [f32; 2]| glam::Vec2::from(a) - glam::Vec2::from(b);
    let mut out = Vec::with_capacity(n * (seg + 1));
    for i in 0..n {
        let p = glam::Vec2::from(pts[i]);
        let (e0, e1) = (sub(pts[(i + n - 1) % n], pts[i]), sub(pts[(i + 1) % n], pts[i]));
        let k = r.min(e0.length() * 0.45).min(e1.length() * 0.45);
        let (a, c) = (p + e0.normalize() * k, p + e1.normalize() * k);
        for s in 0..=seg {
            let t = s as f32 / seg as f32;
            out.push(a.lerp(p, t).lerp(p.lerp(c, t), t).to_array());
        }
    }
    out
}

pub(super) fn rect(cx: f32, cy: f32, w: f32, h: f32, r: f32) -> Vec<[f32; 2]> {
    let (x, y) = (w * 0.5, h * 0.5);
    round_poly(&[[cx - x, cy - y], [cx + x, cy - y], [cx + x, cy + y], [cx - x, cy + y]], r, if r < 0.0045 { 1 } else { 2 })
}

/// Heater shield, used by the badge and the shoulder patches.
fn shield(cx: f32, cy: f32, w: f32, h: f32) -> Vec<[f32; 2]> {
    let (x, y) = (w * 0.5, h * 0.5);
    let p = [[0.0, -1.0], [0.62, -0.55], [1.0, 0.15], [1.0, 0.82], [0.0, 1.0], [-1.0, 0.82], [-1.0, 0.15], [-0.62, -0.55]];
    round_poly(&p.map(|[a, b]| [cx + a * x, cy + b * y]), w * 0.10, 2)
}

fn star(cx: f32, cy: f32, r: f32) -> Vec<[f32; 2]> {
    (0..10)
        .map(|k| {
            let a = FRAC_PI_2 + k as f32 * TAU / 10.0;
            let q = if k % 2 == 0 { r } else { r * 0.45 };
            [cx + a.cos() * q, cy + a.sin() * q]
        })
        .collect()
}

pub(super) fn disc(cx: f32, cy: f32, r: f32) -> Vec<[f32; 2]> {
    (0..10).map(|k| (k as f32 / 10.0 * TAU).sin_cos()).map(|(s, c)| [cx + c * r, cy + s * r]).collect()
}

/// Maps (right, up, height above surface) to mesh space.
pub(super) type Surface<'a> = &'a dyn Fn(f32, f32, f32) -> Vec3;

/// Cushioned slab that follows a curved surface. `fill` = inner rings that carry the curvature.
/// `solid` also closes the side facing the surface.
pub(super) fn slab(b: &mut MeshBuilder, f: Surface, outline: &[[f32; 2]], h0: f32, h1: f32, bevel: f32, fill: usize, solid: bool, col: Rgb) {
    let src: Vec<glam::Vec2> = outline.iter().map(|&p| p.into()).collect();
    // Long edges are split so that the slab bends with the surface.
    let mut pts = Vec::with_capacity(src.len() * 2);
    for (i, &p) in src.iter().enumerate() {
        let q = src[(i + 1) % src.len()];
        let parts = (p.distance(q) / if fill > 1 { 0.028 } else { 0.045 }).ceil().max(1.0);
        pts.extend((0..parts as usize).map(|k| p.lerp(q, k as f32 / parts)));
    }
    let n = pts.len();
    let mid = pts.iter().sum::<glam::Vec2>() / n as f32;
    let inset = |k: usize, d: f32| {
        let t = (pts[(k + 1) % n] - pts[(k + n - 1) % n]).normalize_or(glam::Vec2::X);
        pts[k] + t.perp() * d
    };
    let row = |d: f32, s: f32, h: f32| -> Vec<Vec3> {
        (0..n)
            .map(|k| {
                let p = mid + (inset(k, d) - mid) * s;
                f(p.x, p.y, h)
            })
            .collect()
    };
    let mut rows = Vec::new();
    if solid {
        rows.push(row(0.0, 0.0, h0));
    }
    rows.push(row(0.0, 1.0, h0));
    rows.push(row(0.0, 1.0, h1 - bevel));
    // Large cushions get a rounded edge and a support loop that keeps the face flat-shaded;
    // on small trim a single chamfer is indistinguishable.
    if fill > 1 {
        rows.push(row(bevel * 0.30, 1.0, h1 - bevel * 0.30));
        rows.push(row(bevel, 1.0, h1));
    }
    rows.push(row(bevel * 1.35, 1.0, h1));
    for k in 1..=fill {
        rows.push(row(bevel * 1.35, 1.0 - k as f32 / fill as f32, h1));
    }
    let e = 1e-3;
    let o = f(mid.x, mid.y, h0);
    let hand = (f(mid.x + e, mid.y, h0) - o).cross(f(mid.x, mid.y + e, h0) - o).dot(f(mid.x, mid.y, h0 + e) - o);
    b.skin(&rows, true, hand < 0.0, col);
}

/// Flat strap along `path` = (point, outward normal). Open underneath.
pub(super) fn strap(b: &mut MeshBuilder, path: &[(Vec3, Vec3)], w: f32, t: f32, col: Rgb) {
    let last = path.len() - 1;
    let c = (w * 0.12).min(t);
    let rows: Vec<Vec<Vec3>> = path
        .iter()
        .enumerate()
        .map(|(i, &(p, n))| {
            let d = (path[(i + 1).min(last)].0 - path[i.saturating_sub(1)].0).normalize_or(Vec3::Y);
            let s = d.cross(n).normalize_or(Vec3::X);
            let n = s.cross(d);
            // The ends are tucked in so that the strap has no visible open edge.
            let lift = if i == 0 || i == last { 0.0 } else { t };
            vec![p - s * w * 0.5 - n * 0.002, p - s * w * 0.5 + n * (lift - c).max(0.0), p - s * (w * 0.5 - c) + n * lift, p + s * (w * 0.5 - c) + n * lift, p + s * w * 0.5 + n * (lift - c).max(0.0), p + s * w * 0.5 - n * 0.002]
        })
        .collect();
    b.skin(&rows, false, false, col);
}

/// Closed ring of round section (cuffs, eyelets).
pub(super) fn torus(b: &mut MeshBuilder, c: Vec3, u: Vec3, v: Vec3, r: f32, tube: f32, segs: usize, col: Rgb) {
    let n = u.cross(v);
    let rows: Vec<Vec<Vec3>> = (0..=segs)
        .map(|i| {
            let (s, co) = (i as f32 / segs as f32 * TAU).sin_cos();
            let d = u * co + v * s;
            (0..5).map(|k| (k as f32 / 5.0 * TAU).sin_cos()).map(|(q, p)| c + d * (r + tube * p) + n * (tube * q)).collect()
        })
        .collect();
    b.skin(&rows, true, true, col);
}

// ---------------------------------------------------------------------------- torso surface

/// (y, half width, half depth, center z) of the shirt.
const TORSO: [[f32; 4]; 12] = [
    [-0.160, 0.060, 0.060, -0.005],
    [-0.132, 0.112, 0.090, -0.006],
    [-0.090, 0.164, 0.110, -0.007],
    [-0.030, 0.176, 0.119, -0.006],
    [0.040, 0.162, 0.113, 0.000],
    [0.140, 0.150, 0.108, 0.004],
    [0.260, 0.166, 0.118, 0.008],
    [0.380, 0.184, 0.119, 0.004],
    [0.460, 0.172, 0.102, -0.004],
    [0.505, 0.128, 0.084, -0.009],
    [0.530, 0.088, 0.072, -0.010],
    [0.552, 0.070, 0.066, -0.008],
];
const TORSO_P: f32 = 2.3;

fn torso_at(y: f32) -> [f32; 3] {
    let i = TORSO.iter().rposition(|k| k[0] <= y).unwrap_or(0).min(TORSO.len() - 2);
    let t = ((y - TORSO[i][0]) / (TORSO[i + 1][0] - TORSO[i][0])).clamp(0.0, 1.0);
    let at = |j: isize, c: usize| TORSO[j.clamp(0, TORSO.len() as isize - 1) as usize][c];
    [1, 2, 3].map(|c| catmull(at(i as isize - 1, c), at(i as isize, c), at(i as isize + 1, c), at(i as isize + 2, c), t))
}

/// Point at arc length `s` from the front center (+s toward +X, the officer's left) and `h`
/// meters above the shirt.
fn wrap(s: f32, y: f32, h: f32) -> Vec3 {
    let [a, d, zc] = torso_at(y);
    let at = |phi: f32| {
        let (sn, cs) = phi.sin_cos();
        let r = ((sn.abs() / a).powf(TORSO_P) + (cs.abs() / d).powf(TORSO_P)).powf(-1.0 / TORSO_P);
        glam::Vec2::new(sn * r, cs * r)
    };
    const STEP: f32 = PI / 90.0;
    let (mut left, mut phi, mut p) = (s.abs(), 0.0, at(0.0));
    loop {
        let q = at(phi + STEP);
        let l = q.distance(p);
        if l >= left {
            p = p.lerp(q, left / l);
            break;
        }
        left -= l;
        phi += STEP;
        p = q;
    }
    let g = |v: f32, r: f32| (v.abs() / r).powf(TORSO_P - 1.0) / r * v.signum();
    let n = glam::Vec2::new(g(p.x, a), g(p.y, d)).normalize();
    let q = p + n * h;
    v3(q.x * if s < 0.0 { -1.0 } else { 1.0 }, y, q.y + zc)
}

/// Same surface measured from the back center (+s toward -X, so the frame stays right-handed).
fn wrap_back(s: f32, y: f32, h: f32) -> Vec3 {
    let zc = torso_at(y)[2];
    let p = wrap(s, y, h);
    v3(-p.x, y, 2.0 * zc - p.z)
}

/// MOLLE row: webbing stitched every 38 mm, bulging between the bar tacks.
fn molle(b: &mut MeshBuilder, f: Surface, y: f32, s0: f32, s1: f32, h: f32) {
    let cells = ((s1 - s0) / 0.038).round().max(1.0) as usize;
    let n = cells * 4;
    let w = 0.0115;
    let rows: Vec<Vec<Vec3>> = (0..=n)
        .map(|i| {
            let s = s0 + (s1 - s0) * i as f32 / n as f32;
            let t = if i % 4 == 0 { 0.0012 } else { 0.0044 };
            [(-w, -0.002), (-w + 0.0015, t), (w - 0.0015, t), (w, -0.002)].map(|(dy, dh)| f(s, y - dy, h + dh)).to_vec()
        })
        .collect();
    let out = f(s0, y, h + 0.01) - f(s0, y, h);
    let flip = (rows[0][2] - rows[0][1]).cross(rows[4][1] - rows[0][1]).dot(out) < 0.0;
    b.skin(&rows, false, flip, webbing());
    for i in 1..cells {
        let s = s0 + (s1 - s0) * i as f32 / cells as f32;
        let q = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(a, c)| f(s + a * 0.0017, y + c * 0.009, h + 0.0022));
        b.quad(q, mul_rgb(webbing(), 0.6), out);
    }
}

/// Pouch with bellows body, overlapping flap, pull tab and snap.
fn pouch(b: &mut MeshBuilder, f: Surface, c: [f32; 2], size: [f32; 3], h: f32, col: Rgb) {
    let ([x, y], [w, tall, depth]) = (c, size);
    slab(b, f, &rect(x, y, w, tall, 0.007), h, h + depth, 0.007, 2, true, col);
    // Stitched binding around the front face
    slab(b, f, &rect(x, y - tall * 0.16, w * 0.80, tall * 0.50, 0.005), h + depth - 0.003, h + depth + 0.0016, 0.0012, 1, false, mul_rgb(col, 1.12));
    let flap = tall * 0.42;
    slab(b, f, &rect(x, y + tall * 0.5 - flap * 0.5 + 0.004, w + 0.005, flap, 0.007), h, h + depth + 0.0055, 0.006, 2, true, mul_rgb(col, 1.10));
    slab(b, f, &rect(x, y + tall * 0.5 - flap - 0.003, w * 0.34, 0.030, 0.003), h + depth, h + depth + 0.0085, 0.0015, 1, false, webbing());
    let mat = MAT_PLAIN;
    b.mat(mat);
    slab(b, f, &disc(x, y + tall * 0.5 - flap * 0.70, 0.0046), h + depth, h + depth + 0.0098, 0.0012, 1, false, black());
    b.mat(MAT_TWILL);
}

/// Torso, plate carrier and duty belt. Origin at the hip center (y = 0.92 standing).
pub fn body() -> MeshData {
    let mut b = MeshBuilder::new(MAT_TWILL);
    let c = navy();
    // Trousers seat and shirt as one skin; the belt hides the transition.
    let m = b.mark();
    let keys: Vec<Ring> = TORSO.iter().map(|&[y, a, d, z]| ry(0.0, y, z, a, d, c).p(TORSO_P)).collect();
    soft_loft(&mut b, &keys, 3, 36, true);
    folds(&mut b, m, 0.0045, &[0.06, 0.48]);
    collar(&mut b);
    plate_carrier(&mut b);
    front_gear(&mut b);
    duty_belt(&mut b);
    b.finish()
}

fn collar(b: &mut MeshBuilder) {
    let c = navy();
    // Black undershirt inside a folded uniform collar, open at the throat.
    b.loft(&[ry(0.0, 0.535, -0.008, 0.066, 0.064, black()), ry(0.0, 0.572, -0.004, 0.062, 0.064, black()), ry(0.0, 0.574, -0.004, 0.056, 0.058, black())], 28, false, false);
    let rows: Vec<Vec<Vec3>> = [(0.545f32, 0.069f32, 0.0f32), (0.590, 0.070, 0.0), (0.594, 0.073, 0.0), (0.588, 0.078, 0.0), (0.556, 0.092, 1.0), (0.548, 0.093, 1.0), (0.552, 0.086, 0.8)]
        .iter()
        .map(|&(y, r, drop)| {
            (0..=36)
                .map(|k| {
                    // Opening of 36 degrees at the front; the collar points drop toward it.
                    let a = 0.32 + (TAU - 0.64) * k as f32 / 36.0;
                    let front = a.cos().max(0.0).powi(3);
                    v3(a.sin() * r, y - front * (0.018 + 0.014 * drop), a.cos() * (r * 0.98) - 0.006 + front * 0.010 * drop)
                })
                .collect()
        })
        .collect();
    b.skin(&rows, false, true, mul_rgb(c, 1.08));
}

fn plate_carrier(b: &mut MeshBuilder) {
    let v = carrier();
    // Cummerbund: padded band around the ribs with three MOLLE rows per side
    let band: Vec<Vec<Vec3>> = [(0.118f32, 0.002f32), (0.120, 0.012), (0.128, 0.017), (0.200, 0.019), (0.277, 0.017), (0.285, 0.012), (0.287, 0.002)]
        .iter()
        .map(|&(y, h)| (0..48).map(|k| k as f32 / 48.0).map(|t| if t <= 0.5 { wrap(t * 0.88, y, h) } else { wrap((t - 1.0) * 0.88, y, h) }).collect())
        .collect();
    b.skin(&band, true, false, v);
    for side in [-1.0f32, 1.0] {
        for y in [0.152f32, 0.202, 0.252] {
            let f = |s: f32, y: f32, h: f32| wrap(side * s, y, h);
            molle(b, &f, y, 0.166, 0.280, 0.018);
        }
    }
    // Front and back panels with shooter cuts, bound edges and a raised plate pocket
    let cut = |k: f32| {
        round_poly(&[[-0.128 * k, 0.108], [0.128 * k, 0.108], [0.150 * k, 0.150], [0.150 * k, 0.325], [0.112 * k, 0.400], [0.108 * k, 0.468], [-0.108 * k, 0.468], [-0.112 * k, 0.400], [-0.150 * k, 0.325], [-0.150 * k, 0.150]], 0.020, 4)
    };
    for f in [&wrap as Surface, &wrap_back as Surface] {
        slab(b, f, &cut(1.0), 0.004, 0.031, 0.009, 6, false, v);
        slab(b, f, &cut(1.012), 0.012, 0.021, 0.003, 1, false, mul_rgb(webbing(), 0.85));
    }
    for y in [0.268f32, 0.303, 0.338] {
        molle(b, &wrap, y, -0.133, 0.133, 0.0305);
    }
    for k in 0..7 {
        let y = 0.138 + k as f32 * 0.034;
        molle(b, &wrap_back, y, -0.133, 0.133, 0.0305);
    }
    // Back: hook-and-loop identification field and drag handle
    slab(b, &wrap_back, &rect(0.0, 0.405, 0.176, 0.052, 0.004), 0.029, 0.0335, 0.0015, 3, false, black());
    let grab: Vec<(Vec3, Vec3)> = curve(&[wrap_back(-0.050, 0.446, 0.030), wrap_back(-0.040, 0.468, 0.046), wrap_back(0.0, 0.478, 0.054), wrap_back(0.040, 0.468, 0.046), wrap_back(0.050, 0.446, 0.030)], 4).into_iter().map(|p| (p, Vec3::NEG_Z)).collect();
    strap(b, &grab, 0.024, 0.005, webbing());
    // Shoulder straps: padded yoke, adjustment webbing and side-release buckles
    for s in [-1.0f32, 1.0] {
        let keys = [wrap(s * 0.090, 0.435, 0.030), v3(s * 0.093, 0.485, 0.094), v3(s * 0.095, 0.517, 0.050), v3(s * 0.096, 0.527, -0.006), v3(s * 0.095, 0.517, -0.064), v3(s * 0.093, 0.485, -0.106), wrap_back(-s * 0.090, 0.435, 0.030)];
        let up = |p: Vec3| (p, v3(s * 0.12, p.y - 0.40, p.z * 1.1).normalize());
        let path: Vec<(Vec3, Vec3)> = curve(&keys, 4).into_iter().map(up).collect();
        strap(b, &path, 0.060, 0.013, v);
        let web: Vec<(Vec3, Vec3)> = path[2..path.len() - 2].iter().map(|&(p, n)| (p + n * 0.012, n)).collect();
        strap(b, &web, 0.027, 0.004, webbing());
        b.mat(MAT_PLAIN);
        for f in [&wrap as Surface, &wrap_back as Surface] {
            let x = s * 0.090;
            slab(b, f, &rect(x, 0.437, 0.038, 0.030, 0.005), 0.030, 0.0430, 0.003, 1, false, black());
            for d in [-0.021f32, 0.021] {
                slab(b, f, &rect(x + d, 0.437, 0.006, 0.016, 0.002), 0.030, 0.0395, 0.002, 1, false, mul_rgb(black(), 1.5));
            }
        }
        b.mat(MAT_TWILL);
    }
}

fn front_gear(b: &mut MeshBuilder) {
    let v = carrier();
    // Three rifle magazine pouches
    for k in -1..=1 {
        pouch(b, &wrap, [k as f32 * 0.086, 0.186], [0.078, 0.136, 0.034], 0.030, v);
    }
    // Left ribs: utility pouch. Right ribs: medical pouch.
    pouch(b, &wrap, [-0.196, 0.205], [0.072, 0.120, 0.040], 0.020, v);

    // Badge on the left breast: backing, shield, rays, star and seal
    b.mat(MAT_PLAIN);
    slab(b, &wrap, &shield(0.062, 0.383, 0.056, 0.068), 0.030, 0.0345, 0.0015, 1, false, black());
    b.mat(MAT_GUNMETAL);
    slab(b, &wrap, &shield(0.062, 0.383, 0.048, 0.060), 0.033, 0.0385, 0.0025, 2, false, gold());
    slab(b, &wrap, &shield(0.062, 0.383, 0.040, 0.051), 0.036, 0.0392, 0.0008, 1, false, mul_rgb(gold(), 0.45));
    slab(b, &wrap, &star(0.062, 0.386, 0.0185), 0.036, 0.0415, 0.0015, 1, false, gold());
    slab(b, &wrap, &disc(0.062, 0.386, 0.0065), 0.038, 0.0430, 0.001, 1, false, steel());
    // Right breast: blank name tape and rank bars
    b.mat(MAT_TWILL);
    slab(b, &wrap, &rect(-0.060, 0.372, 0.092, 0.026, 0.002), 0.030, 0.0335, 0.0012, 2, false, black());
    b.mat(MAT_GUNMETAL);
    slab(b, &wrap, &rect(-0.060, 0.372, 0.074, 0.0045, 0.001), 0.033, 0.0347, 0.0005, 2, false, gold());

    // Shoulder microphone clipped to the left strap
    b.mat(MAT_PLAIN);
    let k = black();
    let q = Quat::from_rotation_x(-0.42) * Quat::from_rotation_z(-0.10);
    let o = v3(0.100, 0.470, 0.150);
    let mic = move |x: f32, y: f32, h: f32| o + q * v3(x, y, h);
    slab(b, &mic, &round_poly(&[[-0.019, -0.036], [0.019, -0.036], [0.024, 0.010], [0.022, 0.036], [-0.022, 0.036], [-0.024, 0.010]], 0.008, 3), -0.012, 0.014, 0.005, 2, true, mul_rgb(k, 1.25));
    slab(b, &mic, &rect(0.0, 0.012, 0.034, 0.034, 0.006), 0.010, 0.0155, 0.001, 1, false, mul_rgb(k, 0.7));
    for r in 0..5 {
        slab(b, &mic, &rect(0.0, 0.0 + r as f32 * 0.006, 0.026, 0.0024, 0.001), 0.013, 0.0172, 0.0005, 1, false, mul_rgb(k, 1.9));
    }
    slab(b, &mic, &rect(0.0, -0.020, 0.014, 0.010, 0.002), 0.010, 0.0165, 0.001, 1, false, srgb(0.42, 0.42, 0.43));
    b.rbox_rot(o + q * v3(0.026, 0.004, 0.0), v3(0.008, 0.034, 0.014), q, 0.002, srgb(0.30, 0.30, 0.31));
    // Coiled cable: straight tail, helix hugging the vest edge, tail into the belt radio
    let run = curve(&[o + q * v3(0.0, -0.038, 0.0), wrap(0.134, 0.385, 0.045), wrap(0.176, 0.330, 0.038), wrap(0.200, 0.240, 0.036), wrap(0.214, 0.150, 0.036), wrap(0.224, 0.070, 0.036), v3(0.196, 0.018, 0.022)], 40);
    let n = run.len() - 1;
    let coil: Vec<(Vec3, f32, Rgb)> = run
        .iter()
        .enumerate()
        .map(|(i, &p)| {
            let t = i as f32 / n as f32;
            let d = (run[(i + 1).min(n)] - run[i.saturating_sub(1)]).normalize_or(Vec3::Y);
            let u = d.any_orthonormal_vector();
            let (s, c) = (i as f32 * TAU / 8.0).sin_cos();
            let r = 0.0068 * smooth(0.05, 0.14, t) * smooth(0.97, 0.88, t);
            (p + (u * c + d.cross(u) * s) * r, 0.0021, mul_rgb(k, 1.35))
        })
        .collect();
    b.tube_c(&coil, 5, true);
    b.mat(MAT_TWILL);
}

fn duty_belt(b: &mut MeshBuilder) {
    let k = black();
    // Trouser belt loops show above a 55 mm duty belt with stitched edges
    let ring = |y: f32, h: f32| -> Vec<Vec3> { (0..48).map(|i| i as f32 / 48.0).map(|t| if t <= 0.5 { wrap(t * 0.90, y, h) } else { wrap((t - 1.0) * 0.90, y, h) }).collect() };
    b.mat(MAT_PLAIN);
    b.skin(&[ring(-0.046, 0.001), ring(-0.045, 0.011), ring(-0.041, 0.0135), ring(-0.037, 0.0125), ring(0.003, 0.0125), ring(0.007, 0.0135), ring(0.011, 0.011), ring(0.012, 0.001)], true, false, k);
    for s in [-0.075f32, 0.075, -0.300, 0.300, 0.150, -0.135] {
        slab(b, &wrap, &rect(s, -0.017, 0.016, 0.066, 0.004), 0.008, 0.0175, 0.002, 1, false, mul_rgb(k, 1.3));
        b.mat(MAT_GUNMETAL);
        for y in [-0.032f32, -0.004] {
            slab(b, &wrap, &disc(s, y, 0.0042), 0.016, 0.0195, 0.001, 1, false, steel());
        }
        b.mat(MAT_PLAIN);
    }
    // Triple-release buckle
    slab(b, &wrap, &rect(0.0, -0.017, 0.074, 0.050, 0.008), 0.010, 0.0230, 0.004, 2, false, mul_rgb(k, 1.35));
    slab(b, &wrap, &rect(0.0, -0.017, 0.030, 0.050, 0.004), 0.016, 0.0260, 0.003, 1, false, k);
    for s in [-0.030f32, 0.030] {
        slab(b, &wrap, &rect(s, -0.017, 0.007, 0.026, 0.002), 0.018, 0.0255, 0.001, 1, false, mul_rgb(k, 1.9));
    }

    // Left front: double pistol magazine pouch with exposed base plates
    for x in [0.108f32, 0.140] {
        slab(b, &wrap, &rect(x - 0.002, -0.034, 0.029, 0.088, 0.005), 0.012, 0.036, 0.005, 1, true, mul_rgb(k, 1.15));
        slab(b, &wrap, &rect(x - 0.002, 0.012, 0.024, 0.022, 0.003), 0.016, 0.033, 0.003, 1, true, mul_rgb(k, 0.8));
    }
    // Right front: handcuffs hanging out of an open case
    slab(b, &wrap, &rect(-0.112, -0.030, 0.054, 0.052, 0.008), 0.012, 0.026, 0.004, 1, true, mul_rgb(k, 1.15));
    b.mat(MAT_GUNMETAL);
    let cuff = |b: &mut MeshBuilder, s: f32, y: f32, h: f32, tilt: f32| {
        let o = wrap(s, y, h);
        let u = (wrap(s + 0.01, y, h) - o).normalize();
        let n = u.cross(Vec3::Y);
        let turn = Quat::from_axis_angle(n, tilt);
        let (u, w) = (turn * u, turn * Vec3::Y);
        for d in [-0.0024f32, 0.0024] {
            torus(b, o + n * d, u, w, 0.0275, 0.0026, 24, steel());
        }
        // Ratchet cheek, lock housing and swivel
        b.rbox_rot(o + w * 0.0265, v3(0.034, 0.016, 0.0115), Quat::from_mat3(&glam::Mat3::from_cols(u, w, n)), 0.003, steel());
        b.cyl(o + w * 0.026 + n * 0.005, o + w * 0.026 + n * 0.0072, 0.0035, 0.0030, 8, mul_rgb(steel(), 0.35));
        o + w * 0.036
    };
    let a = cuff(b, -0.102, -0.066, 0.031, 0.35);
    let e = cuff(b, -0.130, -0.080, 0.037, -0.30);
    for i in 0..4 {
        let p = a.lerp(e, (i as f32 + 0.5) / 4.0) + v3(0.0, 0.0, 0.003);
        let d = (e - a).normalize_or(Vec3::X);
        let o = d.cross(if i % 2 == 0 { Vec3::Y } else { Vec3::Z }).normalize_or(Vec3::Y);
        torus(b, p, d, o, 0.0052, 0.0014, 10, steel());
    }
    b.mat(MAT_PLAIN);

    radio(b);
    holster(b);
    // Rear: glove pouch, medical pouch and flashlight ring
    b.mat(MAT_TWILL);
    pouch(b, &wrap_back, [-0.075, -0.030], [0.070, 0.078, 0.034], 0.012, k);
    pouch(b, &wrap_back, [0.035, -0.032], [0.092, 0.088, 0.040], 0.012, k);
    b.mat(MAT_PLAIN);
    let (t0, t1) = (wrap_back(0.120, 0.022, 0.030), wrap_back(0.120, -0.110, 0.030));
    b.tube_c(&[(t0, 0.016, k), (t0.lerp(t1, 0.18), 0.016, k), (t0.lerp(t1, 0.28), 0.0115, k), (t1, 0.0115, mul_rgb(k, 1.3))], 14, true);
    torus(b, t0.lerp(t1, 0.33), Vec3::X, Vec3::NEG_Z, 0.0145, 0.0035, 14, mul_rgb(k, 1.5));
    b.mat(MAT_TWILL);
}

/// Portable radio in a belt holder on the left hip.
fn radio(b: &mut MeshBuilder) {
    let k = black();
    // Frame: u forward, v up, h outward (+X)
    let f = |u: f32, v: f32, h: f32| v3(0.182 + h + v * 0.03, v, u - 0.004);
    slab(b, &f, &rect(0.0, -0.046, 0.066, 0.092, 0.008), 0.006, 0.046, 0.006, 1, true, mul_rgb(k, 1.1));
    slab(b, &f, &rect(0.0, -0.024, 0.056, 0.128, 0.006), 0.010, 0.042, 0.005, 1, true, mul_rgb(k, 1.6));
    slab(b, &f, &rect(0.0, 0.018, 0.040, 0.018, 0.002), 0.038, 0.0435, 0.001, 1, false, srgb(0.36, 0.44, 0.40));
    // Retention strap, volume knob, channel knob, antenna
    let over: Vec<(Vec3, Vec3)> = curve(&[f(0.0, -0.010, 0.046), f(0.0, 0.036, 0.046), f(0.0, 0.044, 0.028), f(0.0, 0.036, 0.008)], 3).into_iter().map(|p| (p, (p - f(0.0, -0.01, 0.026)).normalize())).collect();
    strap(b, &over, 0.016, 0.004, k);
    b.cyl(f(0.018, 0.038, 0.026), f(0.018, 0.054, 0.026), 0.0075, 0.0065, 10, k);
    b.cyl(f(0.002, 0.038, 0.034), f(0.002, 0.049, 0.034), 0.0060, 0.0055, 10, srgb(0.55, 0.24, 0.10));
    b.tube(&[f(-0.018, 0.036, 0.026), f(-0.018, 0.060, 0.026), f(-0.019, 0.066, 0.026), f(-0.024, 0.185, 0.028)], 0.0068, 0.0040, 10, k);
}

/// Retention holster with a holstered pistol on the right hip.
fn holster(b: &mut MeshBuilder) {
    let k = black();
    // Frame: u forward, v up, h outward (-X); canted to clear the moving thigh
    let f = |u: f32, v: f32, h: f32| v3(-0.184 - h + v * 0.06, v, u - 0.006 - v * 0.10);
    // Belt loop and hanger plate
    slab(b, &f, &rect(0.0, -0.024, 0.056, 0.090, 0.010), 0.002, 0.018, 0.004, 1, true, k);
    // Molded shell: slide channel and trigger guard bulge
    let shell = [[-0.022f32, -0.168f32], [0.018, -0.172], [0.030, -0.110], [0.040, -0.082], [0.040, -0.040], [-0.030, -0.034]];
    slab(b, &f, &round_poly(&shell, 0.012, 4), 0.014, 0.054, 0.009, 2, true, mul_rgb(k, 1.25));
    slab(b, &f, &rect(-0.004, -0.108, 0.022, 0.092, 0.006), 0.046, 0.0580, 0.003, 1, false, mul_rgb(k, 1.5));
    for v in [-0.066f32, -0.154] {
        b.cyl(f(0.022 - (v + 0.066) * -0.16, v, 0.050), f(0.022 - (v + 0.066) * -0.16, v, 0.0565), 0.0042, 0.0036, 8, steel());
    }
    // Pistol: slide rear, sights and a stippled grip raked backwards
    b.mat(MAT_GUNMETAL);
    slab(b, &f, &rect(0.002, -0.022, 0.034, 0.044, 0.004), 0.020, 0.047, 0.004, 1, true, mul_rgb(k, 1.4));
    b.mat(MAT_PLAIN);
    slab(b, &f, &round_poly(&[[-0.016, -0.036], [-0.010, 0.002], [-0.086, 0.034], [-0.098, 0.002]], 0.009, 4), 0.020, 0.048, 0.008, 2, true, k);
    slab(b, &f, &round_poly(&[[-0.030, -0.020], [-0.028, -0.002], [-0.078, 0.018], [-0.084, 0.004]], 0.004, 2), 0.044, 0.0495, 0.001, 1, false, mul_rgb(k, 1.7));
    slab(b, &f, &round_poly(&[[-0.092, -0.002], [-0.080, 0.038], [-0.088, 0.042], [-0.102, 0.002]], 0.002, 2), 0.018, 0.050, 0.003, 1, true, mul_rgb(k, 0.8));
    // Rotating retention hood over the slide
    let hood: Vec<(Vec3, Vec3)> = curve(&[f(0.012, -0.030, 0.052), f(0.012, 0.004, 0.050), f(0.012, 0.010, 0.034), f(0.012, 0.002, 0.016)], 3).into_iter().map(|p| (p, (p - f(0.012, -0.04, 0.034)).normalize())).collect();
    strap(b, &hood, 0.018, 0.005, mul_rgb(k, 1.4));
}

// ---------------------------------------------------------------------------- head

/// (y, half width, front depth, back depth) of neck and skull.
const SKULL: [[f32; 4]; 14] = [
    [-0.030, 0.058, 0.052, 0.066],
    [0.006, 0.055, 0.050, 0.064],
    [0.026, 0.054, 0.056, 0.066],
    [0.036, 0.053, 0.072, 0.070],
    [0.044, 0.050, 0.083, 0.074],
    [0.056, 0.055, 0.088, 0.080],
    [0.076, 0.062, 0.090, 0.087],
    [0.100, 0.069, 0.092, 0.092],
    [0.126, 0.072, 0.093, 0.096],
    [0.150, 0.074, 0.095, 0.098],
    [0.176, 0.074, 0.093, 0.098],
    [0.200, 0.069, 0.084, 0.092],
    [0.225, 0.050, 0.060, 0.068],
    [0.240, 0.012, 0.014, 0.016],
];

fn bump(d: f32, w: f32) -> f32 {
    (-(d / w).powi(2)).exp()
}

const EYE: Vec3 = Vec3::new(0.0315, 0.1385, 0.0668);

/// Bare head with modeled features. Origin at the neck base, skull center y = 0.13.
pub fn face() -> MeshData {
    // The skin layer is tuned for hordes and looks pebbled up close; fine polymer grain reads as pores.
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let skin = srgb(0.72, 0.56, 0.47);
    // Row spacing: 2 to 3 mm over the mouth, nose and eyes; coarse on the neck and scalp
    let mut ys = vec![-0.030f32, -0.015, 0.0, 0.012, 0.022, 0.030, 0.036, 0.042, 0.048, 0.054, 0.060, 0.065];
    ys.extend((0..34).map(|i| 0.068 + i as f32 * 0.0026));
    ys.extend([0.159, 0.164, 0.170, 0.178, 0.188, 0.200, 0.212, 0.225, 0.234, 0.240]);
    const SIDES: usize = 76;
    let m = b.mark();
    let rows: Vec<Vec<Vec3>> = ys
        .iter()
        .map(|&y| {
            let i = SKULL.iter().rposition(|k| k[0] <= y).unwrap_or(0).min(SKULL.len() - 2);
            let t = (y - SKULL[i][0]) / (SKULL[i + 1][0] - SKULL[i][0]);
            let at = |j: isize, c: usize| SKULL[j.clamp(0, SKULL.len() as isize - 1) as usize][c];
            let [rx, zf, zb] = [1, 2, 3].map(|c| catmull(at(i as isize - 1, c), at(i as isize, c), at(i as isize + 1, c), at(i as isize + 2, c), t));
            (0..SIDES)
                .map(|k| {
                    // Three times denser at the front than at the nape
                    let phi = (k as f32 / SIDES as f32) * TAU;
                    let a = phi - 0.62 * phi.sin();
                    let (s, c) = a.sin_cos();
                    let z = c * if c > 0.0 { zf } else { zb };
                    v3(s * rx, y, z - 0.004)
                })
                .collect()
        })
        .collect();
    b.skin(&rows, true, false, skin);
    b.sculpt(m, |p, _| {
        let front = smooth(0.030, 0.065, p.z);
        let (ax, y) = (p.x.abs(), p.y);
        // Nose: bridge to tip, wings and nostril undercut
        let ny = ((0.150 - y) / 0.048).clamp(0.0, 1.0);
        let height = (0.0035 + 0.0145 * ny.powf(1.15)) * smooth(0.0925, 0.1065, y) * smooth(0.166, 0.146, y);
        let mut d = height * bump(p.x, 0.0060 + 0.0020 * ny);
        d += 0.0030 * bump(p.x, 0.0062) * bump(y - 0.1065, 0.0060);
        d += 0.0050 * bump(ax - 0.0105, 0.0044) * bump(y - 0.1030, 0.0050);
        d -= 0.0050 * bump(ax - 0.0060, 0.0034) * bump(y - 0.0975, 0.0026);
        // Orbits, brow ridge, cheekbones, hollow cheeks, nasolabial fold
        d -= 0.0080 * bump(ax - EYE.x, 0.0165) * bump(y - EYE.y, 0.0105);
        d += 0.0045 * bump(ax - 0.026, 0.022) * bump(y - 0.1560, 0.0070);
        d += 0.0045 * bump(ax - 0.044, 0.017) * bump(y - 0.1160, 0.0110);
        d -= 0.0040 * bump(ax - 0.046, 0.014) * bump(y - 0.0850, 0.0130);
        d -= 0.0018 * bump(ax - (0.0170 + (0.105 - y).max(0.0) * 0.35), 0.0035) * smooth(0.074, 0.084, y) * smooth(0.112, 0.102, y);
        // Lips, mouth line, mentolabial fold and chin
        let mouth = smooth(0.0290, 0.0110, ax);
        d += mouth * (0.0034 * bump(y - 0.0818, 0.0040) + 0.0046 * bump(y - 0.0722, 0.0046) - 0.0020 * bump(y - 0.0772, 0.0020));
        d -= 0.0030 * bump(p.x, 0.020) * bump(y - 0.0640, 0.0040);
        d += 0.0062 * bump(p.x, 0.0170) * bump(y - 0.0510, 0.0095);
        // Jaw corners widen the lower face
        let jaw = 0.0040 * bump(y - 0.062, 0.016) * bump(p.z - 0.022, 0.024);
        p + v3(p.x.signum() * jaw, 0.0, front * d)
    });
    b.paint(m, |p, _, c| {
        let front = smooth(0.045, 0.075, p.z);
        let ax = p.x.abs();
        let stubble = smooth(0.112, 0.088, p.y) * smooth(-0.005, 0.040, p.z) * smooth(0.026, 0.042, p.y) * (1.0 - bump(ax, 0.017) * bump(p.y - 0.077, 0.008));
        let lips = smooth(0.0255, 0.0190, ax) * bump(p.y - 0.0770, 0.0082).powi(2) * front;
        let flush = (bump(ax - 0.042, 0.018) * bump(p.y - 0.108, 0.014) + bump(ax, 0.013) * bump(p.y - 0.104, 0.010)) * front;
        let socket = bump(ax - EYE.x, 0.017) * bump(p.y - EYE.y, 0.011) * front;
        let line = smooth(0.0250, 0.0190, ax) * bump(p.y - 0.0772, 0.0015) * front;
        let mut c = lerp_rgb(c, srgb(0.50, 0.41, 0.37), stubble * 0.42);
        c = lerp_rgb(c, srgb(0.78, 0.49, 0.42), flush * 0.30);
        c = lerp_rgb(c, srgb(0.66, 0.40, 0.36), lips * 0.55);
        c = lerp_rgb(c, srgb(0.52, 0.36, 0.30), socket * 0.35);
        c = lerp_rgb(c, srgb(0.26, 0.14, 0.12), line * 0.55);
        // Cropped hair on the nape and temples, visible under the helmet
        let hair = smooth(0.076, 0.096, p.y) * smooth(-0.022, -0.036, p.z) + smooth(0.128, 0.142, p.y) * smooth(0.030, 0.014, p.z);
        lerp_rgb(c, srgb(0.17, 0.12, 0.09), hair.min(1.0) * 0.85)
    });
    for s in [-1.0f32, 1.0] {
        eye(&mut b, s, skin);
        // Ear: rim, bowl and lobe
        let m = b.mark();
        b.blob(v3(s * 0.077, 0.124, -0.010), v3(0.0085, 0.030, 0.018), 2.2, Quat::from_rotation_y(s * 0.35) * Quat::from_rotation_x(-0.15), 20, mul_rgb(skin, 0.96));
        b.sculpt(m, |p, n| if n.x * s > 0.3 { p - v3(s * 0.0075 * bump(p.y - 0.127, 0.014) * bump(p.z + 0.007, 0.008), 0.0, 0.0) } else { p });
    }
    b.finish()
}

fn eye(b: &mut MeshBuilder, s: f32, skin: Rgb) {
    let c = v3(s * EYE.x, EYE.y, EYE.z);
    let r = 0.0118;
    // Spherical patch between two elevations; azimuth 0 looks along +Z.
    let cap = |b: &mut MeshBuilder, r: f32, e0: f32, e1: f32, rows: usize, tilt: f32, col: Rgb| {
        let grid: Vec<Vec<Vec3>> = (0..=rows)
            .map(|i| {
                (0..=16)
                    .map(|k| {
                        let az = -1.60 + 3.20 * k as f32 / 16.0;
                        // Lid edges follow an almond: they close toward both corners.
                        let almond = (az / 1.60).abs().powi(2);
                        let t = i as f32 / rows as f32;
                        let el = (e0 + (e1 - e0) * t) * (1.0 - almond * if e0.abs() < e1.abs() { 1.0 - t } else { t }) + tilt * az * s;
                        c + v3(az.sin() * el.cos(), el.sin(), az.cos() * el.cos()) * r
                    })
                    .collect()
            })
            .collect();
        b.skin(&grid, false, false, col);
    };
    b.mat(MAT_PLAIN);
    b.blob(c, Vec3::splat(r), 2.0, Quat::IDENTITY, 14, srgb(0.70, 0.67, 0.64));
    // Iris and pupil as shallow discs on the cornea
    let f = |x: f32, y: f32, h: f32| c + v3(x, y, (r * r - x * x - y * y).max(0.0).sqrt() + h);
    slab(b, &f, &disc(0.0, 0.0, 0.0056), -0.0005, 0.0005, 0.0003, 2, false, srgb(0.20, 0.13, 0.09));
    slab(b, &f, &disc(0.0, 0.0, 0.0048), 0.0, 0.0007, 0.0002, 2, false, srgb(0.36, 0.25, 0.16));
    slab(b, &f, &disc(0.0, 0.0, 0.0022), 0.0, 0.0010, 0.0002, 1, false, srgb(0.03, 0.03, 0.03));
    let lid = mul_rgb(skin, 0.94);
    cap(b, r + 0.0014, 0.34, 1.35, 6, 0.05, lid);
    // The orbit occludes the lower lid heavily in the AO bake; compensate its albedo.
    cap(b, r + 0.0012, -1.25, -0.40, 5, 0.05, mul_rgb(skin, 1.45));
    // Lash line and eyebrow
    let hair = srgb(0.22, 0.16, 0.12);
    cap(b, r + 0.0018, 0.30, 0.37, 1, 0.05, hair);
    b.mat(MAT_TWILL);
    let brow = curve(&[v3(s * 0.0130, 0.1535, 0.0935), v3(s * 0.0240, 0.1575, 0.0920), v3(s * 0.0370, 0.1590, 0.0850), v3(s * 0.0500, 0.1540, 0.0730)], 4);
    let n = brow.len() as f32 - 1.0;
    let hairs: Vec<(Vec3, f32, Rgb)> = brow.iter().enumerate().map(|(i, &p)| (p, 0.0025 * (1.0 - 0.6 * (i as f32 / n).powi(2)), hair)).collect();
    b.tube_c(&hairs, 6, true);
    b.mat(MAT_PLAIN);
}

/// Shell center and radii of the helmet.
const SHELL_C: Vec3 = Vec3::new(0.0, 0.158, -0.006);
const SHELL_R: Vec3 = Vec3::new(0.108, 0.122, 0.130);

/// Outer shell point at azimuth `az` (0 = front, +X = left) and elevation `el`, `h` above it.
fn shell(az: f32, el: f32, h: f32) -> Vec3 {
    let (se, ce) = el.sin_cos();
    // Below the equator the shell drops almost straight instead of curving back in.
    let (se, ce) = if el < 0.0 { (el, 1.0 + 0.05 * el.abs()) } else { (se, ce) };
    let d = v3(az.sin() * ce, se, az.cos() * ce);
    let n = v3(d.x / SHELL_R.x, d.y.max(0.0) / SHELL_R.y, d.z / SHELL_R.z).normalize();
    // Side bulge over the ears
    let ear = 0.004 * bump(az.sin().abs() - 1.0, 0.25) * smooth(0.7, 0.0, el);
    SHELL_C + d * SHELL_R + n * (h + ear)
}

/// Elevation of the rim: high over the brow, arched above the ears, low at the nape.
fn rim(az: f32) -> f32 {
    let c = az.cos();
    0.10 * smooth(0.2, 1.0, c) - 0.10 * smooth(0.75, 0.0, c.abs()) - 0.50 * smooth(-0.15, -0.75, c)
}

/// Black ballistic helmet with trim, side rails, shroud and four-point chin strap.
/// Same origin as `face`.
pub fn helmet() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let k = srgb(0.155, 0.155, 0.165);
    const N: usize = 64;
    let row = |t: f32, h: f32| -> Vec<Vec3> {
        (0..N)
            .map(|i| {
                let az = i as f32 / N as f32 * TAU;
                let e = rim(az);
                shell(az, e + (FRAC_PI_2 - 0.01 - e) * t, h)
            })
            .collect()
    };
    // Inner liner, rolled rim and dome in one skin
    let mut rows = vec![row(0.30, -0.013), row(0.12, -0.012), row(0.0, -0.011), row(-0.008, -0.006), row(-0.006, 0.0), row(0.01, 0.0015)];
    rows.extend((1..=18).map(|i| row(0.02 + 0.98 * i as f32 / 18.0, 0.0)));
    b.skin(&rows, true, false, k);
    // Rubber edge trim
    let edge = [(0.030f32, 0.000f32), (0.028, 0.0028), (0.004, 0.0034), (-0.014, 0.0022), (-0.016, -0.006), (-0.004, -0.013)].map(|(t, h)| row(t, h));
    b.skin(&edge, true, true, mul_rgb(k, 0.65));

    // Front shroud, brow pad and shell bolts
    let f = |x: f32, y: f32, h: f32| shell(x / 0.125, 0.36 + y / 0.125, h);
    slab(&mut b, &f, &round_poly(&[[-0.018, -0.024], [0.018, -0.024], [0.022, 0.012], [0.012, 0.026], [-0.012, 0.026], [-0.022, 0.012]], 0.005, 3), 0.0, 0.0060, 0.002, 2, false, mul_rgb(k, 1.35));
    slab(&mut b, &f, &rect(0.0, -0.002, 0.018, 0.026, 0.003), 0.003, 0.0085, 0.0015, 1, false, mul_rgb(k, 0.7));
    b.mat(MAT_GUNMETAL);
    for (az, el) in [(0.62f32, 0.22f32), (-0.62, 0.22), (2.45, 0.10), (-2.45, 0.10)] {
        let g = |x: f32, y: f32, h: f32| shell(az + x / 0.125, el + y / 0.125, h);
        slab(&mut b, &g, &disc(0.0, 0.0, 0.0052), 0.0, 0.0030, 0.0014, 1, false, mul_rgb(steel(), 0.30));
    }
    b.mat(MAT_PLAIN);
    for s in [-1.0f32, 1.0] {
        // Accessory rail with slots
        let g = |x: f32, y: f32, h: f32| shell(s * (FRAC_PI_2 + x / 0.120), 0.22 + y / 0.122, h);
        slab(&mut b, &g, &round_poly(&[[-0.050, -0.010], [0.044, -0.014], [0.050, 0.004], [0.034, 0.014], [-0.044, 0.012]], 0.005, 3), 0.0, 0.0085, 0.002, 2, false, mul_rgb(k, 1.3));
        for i in 0..5 {
            slab(&mut b, &g, &rect(-0.034 + i as f32 * 0.016, 0.0, 0.0075, 0.012, 0.001), 0.006, 0.0100, 0.0008, 1, false, mul_rgb(k, 0.55));
        }
    }
    // Loop fields: crown and rear
    b.mat(MAT_TWILL);
    for (az, el, w, h) in [(0.75f32, 0.82f32, 0.050f32, 0.050f32), (-0.75, 0.82, 0.050, 0.050), (PI, 0.45, 0.092, 0.040)] {
        let g = |x: f32, y: f32, h: f32| shell(az + x / (0.120 * el.cos()), el + y / 0.124, h);
        slab(&mut b, &g, &rect(0.0, 0.0, w, h, 0.006), -0.001, 0.0030, 0.001, 4, false, mul_rgb(k, 0.85));
    }
    // Chin strap: front and rear webbing meet below the ear, then a padded cup under the chin
    for s in [-1.0f32, 1.0] {
        let y_joint = v3(s * 0.0745, 0.074, 0.018);
        let lane = |keys: &[Vec3]| -> Vec<(Vec3, Vec3)> { curve(keys, 5).into_iter().map(|p| (p, v3(p.x, (p.y - 0.11) * 0.35, p.z * 0.75).normalize_or(Vec3::X))).collect() };
        strap(&mut b, &lane(&[v3(s * 0.090, 0.166, 0.050), v3(s * 0.0840, 0.125, 0.042), y_joint]), 0.015, 0.0028, black());
        strap(&mut b, &lane(&[v3(s * 0.084, 0.112, -0.062), v3(s * 0.0830, 0.094, -0.030), y_joint]), 0.015, 0.0028, black());
        strap(&mut b, &lane(&[y_joint + v3(0.0, 0.006, -0.002), v3(s * 0.0660, 0.050, 0.040), v3(s * 0.0440, 0.0365, 0.0700), v3(s * 0.0120, 0.0385, 0.0960)]), 0.016, 0.0030, black());
        b.mat(MAT_PLAIN);
        b.rbox_rot(y_joint + v3(s * 0.003, 0.0, 0.0), v3(0.007, 0.024, 0.024), Quat::from_rotation_y(s * 0.15), 0.002, mul_rgb(k, 1.5));
        b.rbox_rot(v3(s * 0.0645, 0.0475, 0.045), v3(0.008, 0.020, 0.026), Quat::from_rotation_y(-s * 0.55) * Quat::from_rotation_x(0.45), 0.002, mul_rgb(k, 1.3));
        b.mat(MAT_TWILL);
    }
    b.blob(v3(0.0, 0.0420, 0.0890), v3(0.026, 0.0125, 0.0135), 2.8, Quat::from_rotation_x(0.35), 18, mul_rgb(black(), 1.2));
    b.finish()
}

// ---------------------------------------------------------------------------- limbs

fn side_xf(b: &mut MeshBuilder, right: bool) {
    if right {
        b.set_xf(mirror_x());
    }
}

/// Shoulder -> elbow along -Y with a shoulder patch on the outer side (local -X on the left arm).
pub fn upper_arm(right: bool) -> MeshData {
    let mut b = MeshBuilder::new(MAT_TWILL);
    side_xf(&mut b, right);
    let c = navy();
    let m = b.mark();
    soft_loft(
        &mut b,
        &[
            ry(0.0, 0.066, 0.0, 0.016, 0.018, c),
            ry(0.0, 0.052, 0.0, 0.050, 0.054, c),
            ry(0.0, 0.012, 0.0, 0.068, 0.072, c),
            ry(0.0, -0.050, 0.0, 0.067, 0.071, c),
            ry(0.0, -0.120, 0.002, 0.062, 0.065, c),
            ry(0.0, -0.200, 0.003, 0.057, 0.059, c),
            ry(0.0, -0.265, 0.0, 0.053, 0.055, c),
            ry(0.0, -0.305, 0.0, 0.049, 0.050, c),
            ry(0.0, -0.332, 0.0, 0.024, 0.026, c),
        ],
        4,
        26,
        true,
    );
    folds(&mut b, m, 0.0062, &[-0.275, 0.01]);
    // Patch: embroidered border, field, chevron band and star
    let r = 0.0700;
    let f = |u: f32, v: f32, h: f32| {
        let (s, co) = (u / r + 0.12).sin_cos();
        v3(-(r + h) * co, v - 0.072, (r + h) * s * 1.02)
    };
    slab(&mut b, &f, &shield(0.0, 0.0, 0.078, 0.092), -0.010, 0.0022, 0.0012, 4, false, gold());
    slab(&mut b, &f, &shield(0.0, 0.0, 0.070, 0.083), 0.0, 0.0034, 0.0008, 4, false, srgb(0.10, 0.12, 0.22));
    slab(&mut b, &f, &rect(0.0, 0.0265, 0.054, 0.0100, 0.002), 0.002, 0.0044, 0.0006, 3, false, srgb(0.80, 0.80, 0.78));
    slab(&mut b, &f, &star(0.0, -0.006, 0.0190), 0.002, 0.0046, 0.0008, 2, false, gold());
    slab(&mut b, &f, &rect(0.0, -0.031, 0.022, 0.0040, 0.001), 0.002, 0.0044, 0.0006, 1, false, gold());
    b.finish()
}

/// Elbow -> wrist along -Y with a tactical glove (palm faces +Z). The gripping hand keeps the
/// marine's palm contact; `open` is the flat hand of the bind pose.
pub fn forearm(right: bool, open: bool) -> MeshData {
    let mut b = MeshBuilder::new(MAT_TWILL);
    side_xf(&mut b, right);
    let c = navy();
    let m = b.mark();
    soft_loft(
        &mut b,
        &[
            ry(0.0, 0.032, 0.0, 0.026, 0.028, c),
            ry(0.0, 0.012, 0.0, 0.049, 0.051, c),
            ry(0.0, -0.050, 0.002, 0.053, 0.055, c),
            ry(0.0, -0.110, 0.002, 0.048, 0.050, c),
            ry(0.0, -0.170, 0.0, 0.043, 0.043, c),
            ry(0.0, -0.205, 0.0, 0.040, 0.039, c),
        ],
        5,
        24,
        true,
    );
    folds(&mut b, m, 0.0058, &[-0.02, -0.17]);
    // Buttoned shirt cuff
    soft_loft(&mut b, &[ry(0.0, -0.176, 0.0, 0.040, 0.040, c), ry(0.0, -0.181, 0.0, 0.0455, 0.0445, c), ry(0.0, -0.214, 0.0, 0.0435, 0.0415, c), ry(0.0, -0.217, 0.0, 0.036, 0.034, c)], 2, 28, false);

    let g = black();
    // Gauntlet with hook-and-loop closure
    soft_loft(&mut b, &[ry(0.0, -0.205, 0.0, 0.036, 0.034, g), ry(0.0, -0.216, 0.0, 0.0395, 0.0365, g), ry(0.0, -0.240, 0.0, 0.0355, 0.0305, g), ry(0.0, -0.268, 0.0, 0.0365, 0.0260, g).p(2.4)], 4, 26, true);
    b.mat(MAT_PLAIN);
    b.loft(&[ry(0.0, -0.226, 0.0, 0.0375, 0.0335, g), ry(0.0, -0.229, 0.0, 0.0400, 0.0360, mul_rgb(g, 1.5)), ry(0.0, -0.245, 0.0, 0.0385, 0.0335, mul_rgb(g, 1.5)), ry(0.0, -0.248, 0.0, 0.0355, 0.0305, g)], 26, false, false);
    b.rbox(v3(0.010, -0.237, -0.0355), v3(0.026, 0.013, 0.005), 0.0015, mul_rgb(g, 2.2));
    b.mat(MAT_TWILL);
    // Palm with thumb mound, back-of-hand panel
    b.blob(v3(0.0, -0.300, -0.004), v3(0.0445, 0.052, 0.0215), 2.8, Quat::IDENTITY, 18, g);
    b.blob(v3(0.026, -0.288, 0.006), v3(0.020, 0.030, 0.018), 2.3, Quat::from_rotation_z(0.35), 12, g);
    let back = |u: f32, v: f32, h: f32| v3(-u, v, 0.0055 * (u / 0.04).powi(2) - 0.0235 - h);
    slab(&mut b, &back, &rect(0.0, -0.290, 0.062, 0.046, 0.010), -0.004, 0.0030, 0.0015, 2, false, mul_rgb(g, 1.5));
    for x in [-0.018f32, 0.0, 0.018] {
        slab(&mut b, &back, &rect(x, -0.290, 0.0045, 0.034, 0.002), 0.001, 0.0045, 0.001, 1, false, mul_rgb(g, 0.8));
    }
    // Hard knuckle guard: one shell and four domes
    b.mat(MAT_PLAIN);
    b.blob(v3(0.0, -0.327, -0.0180), v3(0.0435, 0.0130, 0.0095), 3.2, Quat::IDENTITY, 14, mul_rgb(g, 1.25));
    for k in 0..4 {
        b.blob(v3(-0.033 + k as f32 * 0.022, -0.327, -0.0240), v3(0.0095, 0.0110, 0.0075), 2.4, Quat::IDENTITY, 10, mul_rgb(g, 1.7));
    }
    b.mat(MAT_TWILL);
    for k in 0..4 {
        let x = -0.033 + k as f32 * 0.022;
        let l = [0.90f32, 1.0, 0.98, 0.85][k];
        let bones = if open {
            let fan = (k as f32 - 1.5) * 0.0045;
            [v3(x, -0.334, -0.006), v3(x + fan, -0.334 - 0.040 * l, -0.006), v3(x + fan * 1.7, -0.334 - 0.066 * l, -0.002), v3(x + fan * 2.2, -0.334 - 0.088 * l, 0.004)]
        } else {
            [v3(x, -0.335, -0.010), v3(x, -0.335 - 0.036 * l, 0.010), v3(x, -0.335 - 0.030 * l, 0.040), v3(x, -0.318, 0.052)]
        };
        finger(&mut b, &bones, 0.0115, g);
    }
    let thumb = if open { [v3(0.030, -0.272, 0.004), v3(0.050, -0.296, 0.012), v3(0.062, -0.318, 0.017), v3(0.069, -0.338, 0.019)] } else { [v3(0.034, -0.276, 0.000), v3(0.050, -0.306, 0.024), v3(0.044, -0.322, 0.040), v3(0.036, -0.330, 0.048)] };
    finger(&mut b, &thumb, 0.0132, g);
    b.finish()
}

/// Gloved finger: tapered tube with thicker joints, a padded middle segment and a round tip.
fn finger(b: &mut MeshBuilder, bones: &[Vec3; 4], r: f32, col: Rgb) {
    let path = curve(bones, 4);
    let n = path.len() - 1;
    let mut pts: Vec<(Vec3, f32, Rgb)> = path
        .iter()
        .enumerate()
        .map(|(i, &p)| {
            let t = i as f32 / n as f32;
            let joint = bump(t - 0.333, 0.07) + bump(t - 0.667, 0.07);
            (p, r * (1.0 - 0.16 * t) * (0.94 + 0.10 * joint), if joint > 0.5 { mul_rgb(col, 0.75) } else { col })
        })
        .collect();
    let d = (path[n] - path[n - 1]).normalize_or(Vec3::NEG_Y);
    for (e, k) in [(0.35f32, 0.93f32), (0.65, 0.74), (0.85, 0.45), (0.92, 0.10)] {
        pts.push((path[n] + d * r * e, r * 0.84 * k, col));
    }
    b.tube_c(&pts, 10, true);
}

/// Hip -> knee along -Y with a bellows cargo pocket on the outer side (+X on the left leg).
pub fn thigh(right: bool) -> MeshData {
    let mut b = MeshBuilder::new(MAT_TWILL);
    side_xf(&mut b, right);
    let c = mul_rgb(navy(), 0.94);
    let m = b.mark();
    soft_loft(
        &mut b,
        &[
            ry(0.0, 0.030, 0.0, 0.040, 0.050, c),
            ry(0.0, 0.010, 0.0, 0.060, 0.078, c),
            ry(0.0, -0.040, 0.0, 0.080, 0.106, c),
            ry(0.0, -0.090, 0.000, 0.089, 0.110, c),
            ry(0.0, -0.170, 0.004, 0.085, 0.093, c),
            ry(0.0, -0.240, 0.005, 0.079, 0.084, c),
            ry(0.0, -0.300, 0.006, 0.076, 0.080, c),
            ry(0.0, -0.360, 0.005, 0.070, 0.073, c),
            ry(0.0, -0.405, 0.001, 0.060, 0.062, c),
            ry(0.0, -0.440, 0.000, 0.036, 0.038, c),
        ],
        4,
        30,
        true,
    );
    folds(&mut b, m, 0.0070, &[-0.340, -0.06]);
    // Pocket surface: wraps the outer thigh, u toward the front
    let f = |u: f32, v: f32, h: f32| {
        let y = v - 0.215;
        let r = 0.0835 + (y + 0.215) * 0.075;
        let (s, co) = (u / r).sin_cos();
        v3((r + h) * co, y, (r + h) * s * 1.07 + 0.004)
    };
    slab(&mut b, &f, &rect(0.0, -0.008, 0.122, 0.150, 0.010), -0.008, 0.019, 0.006, 4, false, c);
    for u in [-0.028f32, 0.028] {
        slab(&mut b, &f, &rect(u, -0.026, 0.010, 0.104, 0.002), 0.016, 0.0212, 0.0015, 1, false, mul_rgb(c, 0.82));
    }
    slab(&mut b, &f, &round_poly(&[[-0.066, 0.022], [0.0, 0.012], [0.066, 0.022], [0.066, 0.076], [-0.066, 0.076]], 0.007, 3), -0.006, 0.0250, 0.004, 4, false, mul_rgb(c, 1.08));
    b.mat(MAT_PLAIN);
    for u in [-0.046f32, 0.046] {
        slab(&mut b, &f, &disc(u, 0.032, 0.0055), 0.024, 0.0272, 0.001, 1, false, black());
    }
    // Outer seam
    b.mat(MAT_TWILL);
    strap(&mut b, &curve(&[v3(0.0850, -0.070, 0.004), v3(0.0890, -0.100, 0.004), v3(0.0880, -0.140, 0.006)], 4).into_iter().map(|p| (p, Vec3::X)).collect::<Vec<_>>(), 0.006, 0.0035, mul_rgb(c, 0.8));
    b.finish()
}

/// Boot upper: (y, half width, half depth, center z).
const UPPER: [[f32; 4]; 9] = [
    [-0.262, 0.0540, 0.0600, 0.000],
    [-0.276, 0.0575, 0.0630, 0.000],
    [-0.300, 0.0545, 0.0600, 0.000],
    [-0.345, 0.0505, 0.0585, 0.002],
    [-0.390, 0.0490, 0.0660, 0.009],
    [-0.422, 0.0490, 0.0870, 0.026],
    [-0.446, 0.0505, 0.1090, 0.042],
    [-0.466, 0.0525, 0.1220, 0.051],
    [-0.482, 0.0530, 0.1260, 0.054],
];

/// Knee -> ankle along -Y, trousers bloused over a black laced boot (sole at -(SHIN + BOOT)).
pub fn shin() -> MeshData {
    let mut b = MeshBuilder::new(MAT_TWILL);
    let c = mul_rgb(navy(), 0.94);
    let m = b.mark();
    soft_loft(
        &mut b,
        &[
            ry(0.0, 0.060, -0.002, 0.040, 0.042, c),
            ry(0.0, 0.040, -0.001, 0.063, 0.066, c),
            ry(0.0, 0.000, 0.0, 0.069, 0.074, c),
            ry(0.0, -0.060, -0.004, 0.068, 0.074, c),
            ry(0.0, -0.120, -0.010, 0.066, 0.075, c),
            ry(0.0, -0.180, -0.008, 0.062, 0.069, c),
            ry(0.0, -0.225, -0.004, 0.064, 0.068, c),
            ry(0.0, -0.258, -0.001, 0.068, 0.072, c),
            ry(0.0, -0.280, 0.0, 0.062, 0.067, c),
            ry(0.0, -0.288, 0.0, 0.050, 0.056, c),
        ],
        4,
        28,
        true,
    );
    folds(&mut b, m, 0.0080, &[0.0, -0.235]);
    // Stitched knee reinforcement
    let knee = |u: f32, v: f32, h: f32| {
        let (s, co) = (u / 0.068).sin_cos();
        v3((0.0675 + h) * s, v - 0.035, (0.0735 + h) * co - 0.001)
    };
    slab(&mut b, &knee, &rect(0.0, 0.0, 0.104, 0.116, 0.016), -0.006, 0.0074, 0.0025, 4, false, mul_rgb(c, 1.06));
    for v in [-0.020f32, 0.020] {
        slab(&mut b, &knee, &rect(0.0, v, 0.088, 0.0032, 0.001), 0.004, 0.0088, 0.0008, 4, false, mul_rgb(c, 0.72));
    }

    b.mat(MAT_PLAIN);
    let k = srgb(0.115, 0.118, 0.128);
    let g = -(SHIN + BOOT);
    let m = b.mark();
    let keys: Vec<Ring> = UPPER.iter().map(|&[y, a, d, z]| ry(0.0, y, z, a, d, k).p(2.0 + 0.5 * smooth(-0.41, -0.47, y))).collect();
    soft_loft(&mut b, &keys, 3, 32, true);
    b.sculpt(m, |p, n| {
        // Toe box lift, toe cap seam and ankle creases
        let toe = smooth(0.105, 0.150, p.z);
        let cap = bump(p.z - 0.118, 0.0035) * smooth(-0.490, -0.470, p.y);
        let crease = bump(((p.y + 0.385) * 150.0 + p.x.abs() * 40.0).sin() - 1.0, 0.7) * bump(p.y + 0.395, 0.028) * smooth(0.0, 0.05, p.z);
        p + v3(0.0, toe * 0.006, 0.0) - n * (cap * 0.0022 + crease * 0.0028)
    });
    // Padded collar, tongue, heel counter, side zip panel
    let ankle = |y: f32| -> [f32; 3] {
        let i = UPPER.iter().rposition(|q| q[0] >= y).unwrap_or(0).min(UPPER.len() - 2);
        let t = ((y - UPPER[i][0]) / (UPPER[i + 1][0] - UPPER[i][0])).clamp(0.0, 1.0);
        [1, 2, 3].map(|c| UPPER[i][c] + (UPPER[i + 1][c] - UPPER[i][c]) * t)
    };
    let skin = |az: f32, y: f32, h: f32| {
        let [a, d, z] = ankle(y);
        v3(az.sin() * (a + h), y, az.cos() * (d + h) + z)
    };
    b.loft(&[ry(0.0, -0.268, 0.0, 0.056, 0.061, k), ry(0.0, -0.274, 0.0, 0.0625, 0.0675, k), ry(0.0, -0.292, 0.0, 0.0610, 0.0660, k), ry(0.0, -0.298, 0.0, 0.053, 0.058, k)], 32, false, false);
    let tongue: Vec<(Vec3, Vec3)> = (0..=10).map(|i| -0.284 - i as f32 * 0.0135).map(|y| (skin(0.0, y, 0.0005), v3(0.0, 0.25 * smooth(-0.36, -0.42, y) * 3.0, 1.0).normalize())).collect();
    strap(&mut b, &tongue, 0.036, 0.0045, mul_rgb(k, 0.75));
    let heel = |u: f32, v: f32, h: f32| skin(PI + u / 0.06, v, h);
    slab(&mut b, &heel, &round_poly(&[[-0.055, -0.478], [0.055, -0.478], [0.040, -0.420], [0.012, -0.385], [-0.012, -0.385], [-0.040, -0.420]], 0.010, 3), -0.003, 0.0030, 0.0015, 3, false, mul_rgb(k, 1.25));
    // Laces: crossed runs between eyelets, bow at the collar
    let n = 8;
    let hole = |i: usize, s: f32| {
        let y = -0.306 - i as f32 * 0.0155;
        let [a, _, _] = ankle(y);
        let p = skin((s * 0.0225 / a).asin(), y, 0.0055);
        p + v3(0.0, 0.003, 0.006) * smooth(-0.35, -0.41, y)
    };
    let lace = mul_rgb(k, 1.9);
    for i in 0..n {
        for s in [-1.0f32, 1.0] {
            let p = hole(i, s);
            b.mat(MAT_GUNMETAL);
            torus(&mut b, p, Vec3::X, Vec3::Y, 0.0034, 0.0012, 6, mul_rgb(steel(), 0.5));
            b.mat(MAT_PLAIN);
            if i + 1 < n {
                let q = hole(i + 1, -s);
                b.tube(&[p, p.lerp(q, 0.5) + v3(0.0, 0.002, 0.0060 + 0.001 * s), q], 0.0019, 0.0019, 5, lace);
            }
        }
    }
    for s in [-1.0f32, 1.0] {
        let o = hole(0, 0.0) + v3(0.0, 0.0, 0.008);
        b.tube(&curve(&[o, o + v3(s * 0.016, 0.004, 0.003), o + v3(s * 0.026, -0.010, 0.0), o + v3(s * 0.012, -0.010, 0.004), o], 3), 0.0018, 0.0018, 5, lace);
    }
    // Midsole, outsole and tread lugs
    let s = srgb(0.095, 0.095, 0.10);
    b.loft(&[ry(0.0, g + 0.030, 0.054, 0.0535, 0.1275, s).p(2.5), ry(0.0, g + 0.026, 0.054, 0.0565, 0.1310, s).p(2.6), ry(0.0, g + 0.014, 0.054, 0.0575, 0.1320, s).p(2.6), ry(0.0, g + 0.010, 0.054, 0.0545, 0.1290, s).p(2.6)], 40, false, true);
    for i in 0..30 {
        let a = (i as f32 + 0.5) / 30.0 * TAU;
        let p = |a: f32| {
            let (sn, cs) = a.sin_cos();
            v3(sn.signum() * sn.abs().powf(2.0 / 2.6) * 0.0525, g + 0.0065, 0.054 + cs.signum() * cs.abs().powf(2.0 / 2.6) * 0.1270)
        };
        let d = p(a + 0.02) - p(a - 0.02);
        b.bx_rot(p(a), v3(0.017, 0.013, 0.015), Quat::from_rotation_y(-d.z.atan2(d.x)), s);
    }
    for i in 0..8 {
        b.bx(v3(0.0, g + 0.0065, -0.045 + i as f32 * 0.027), v3(0.070, 0.013, 0.014), s);
    }
    b.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::soldier::{self, FOREARM, PALM, THIGH, UPPER_ARM};

    fn bounds(m: &MeshData) -> (Vec3, Vec3) {
        m.vertices.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), v| (lo.min(v.position.into()), hi.max(v.position.into())))
    }

    #[test]
    fn limbs_match_the_shared_skeleton() {
        assert!((bounds(&shin()).0.y + SHIN + BOOT).abs() < 0.005);
        for right in [false, true] {
            assert!(bounds(&thigh(right)).0.y < -THIGH);
            assert!(bounds(&upper_arm(right)).0.y < -UPPER_ARM);
            assert!(bounds(&forearm(right, false)).0.y < -(FOREARM + PALM));
        }
    }

    /// Weapons are anchored to the marine's grip, so the closed hand may not drift from it.
    #[test]
    fn gripping_hand_matches_the_marine() {
        for right in [false, true] {
            let hand = |m: MeshData| {
                let v: Vec<Vec3> = m.vertices.iter().map(|v| v.position.into()).filter(|p: &Vec3| p.y < -FOREARM).collect();
                v.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), &p| (lo.min(p), hi.max(p)))
            };
            let (a, b) = (hand(soldier::forearm(right)), hand(forearm(right, false)));
            assert!((a.0 - b.0).abs().max_element() < 0.008 && (a.1 - b.1).abs().max_element() < 0.008, "{a:?} {b:?}");
        }
    }

    #[test]
    fn left_and_right_limbs_are_mirrored() {
        for (l, r) in [(upper_arm(false), upper_arm(true)), (forearm(false, true), forearm(true, true)), (thigh(false), thigh(true))] {
            let ((ll, lh), (rl, rh)) = (bounds(&l), bounds(&r));
            // Fold noise is sampled in mesh space, so the two sides wrinkle differently on purpose.
            assert!((ll.x + rh.x).abs() < 0.01 && (lh.x + rl.x).abs() < 0.01, "{ll} {lh} {rl} {rh}");
        }
    }

    #[test]
    fn officer_stays_within_its_triangle_budget() {
        let t = |m: MeshData| m.indices.len() / 3;
        let total = t(body()) + t(face()) + t(helmet()) + 2 * (t(upper_arm(false)) + t(forearm(false, false)) + t(thigh(false)) + t(shin()));
        println!("officer: {total} tris");
        assert!(total <= 90_000, "{total}");
    }
}
