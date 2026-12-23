//! Static battlefield props for both maps.

use std::f32::consts::{FRAC_PI_2, TAU};

use glam::{Quat, Vec3};

use toaster_engine::mesh::builder::*;
use toaster_engine::types::*;

/// 1: unit cube with neutral concrete material (tinted by instance).
pub fn unit_box() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    b.bx(Vec3::ZERO, Vec3::ONE, [0.90; 3]);
    b.finish_raw()
}

/// 2: smooth unit cylinder (height 1, radius 0.5, centered). Also the RTS selection ring.
pub fn unit_cylinder() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    b.cyl(v3(0.0, -0.5, 0.0), v3(0.0, 0.5, 0.0), 0.5, 0.5, 20, [0.92; 3]);
    b.finish_raw()
}

/// 11: glowing tracer needle along +Z.
pub fn tracer() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    b.tube_c(&[(v3(0.0, 0.0, -0.90), 0.006, [1.0, 0.86, 0.65]), (v3(0.0, 0.0, 0.35), 0.046, [1.0, 0.96, 0.88]), (v3(0.0, 0.0, 0.90), 0.002, [1.0, 1.0, 0.98])], 6, false);
    b.finish_raw()
}

/// 12: octahedron for sparks, blood, muzzle flash and debris.
pub fn particle() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    for i in 0..4 {
        let (a, c) = (i as f32 * FRAC_PI_2, (i + 1) as f32 * FRAC_PI_2);
        let (p, q) = (v3(a.cos(), 0.0, a.sin()) * 0.5, v3(c.cos(), 0.0, c.sin()) * 0.5);
        for (y, k) in [(0.5f32, 1.0f32), (-0.5, 0.84)] {
            let t = v3(0.0, y, 0.0);
            b.tri(p, q, t, [k; 3], p + q + t);
        }
    }
    b.finish_raw()
}

/// 30: 200-liter steel drum, unit height centered like `unit_cylinder` so scales are shared.
pub fn barrel() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let c = [0.95; 3];
    let rib = |y: f32| [(y - 0.030, 0.480f32), (y - 0.012, 0.500), (y + 0.012, 0.500), (y + 0.030, 0.480)];
    let mut prof = vec![(-0.470f32, 0.440f32), (-0.500, 0.480), (-0.500, 0.500), (-0.478, 0.500), (-0.470, 0.480)];
    prof.extend(rib(-0.165));
    prof.extend(rib(0.165));
    prof.extend([(0.470, 0.480), (0.478, 0.500), (0.500, 0.500), (0.500, 0.480), (0.472, 0.470), (0.470, 0.440)]);
    let m = b.mark();
    let rings: Vec<Ring> = prof.iter().map(|&(y, r)| ry(0.0, y, 0.0, r, r, c)).collect();
    b.loft(&rings, 26, true, true);
    // One old dent
    b.sculpt(m, |p, n| p - n * 0.045 * (-((p - v3(0.35, 0.02, 0.33)) / 0.16).length_squared()).exp());
    b.paint(m, |p, _, c| lerp_rgb(c, [0.55, 0.36, 0.26], smooth(0.52, 0.70, fbm3(p * 6.0, 4)) * smooth(0.1, -0.5, p.y) * 0.9));
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.26, 0.470, 0.0), v3(0.26, 0.488, 0.0), 0.062, 0.058, 12, [0.45; 3]);
    b.cyl(v3(-0.28, 0.470, 0.05), v3(-0.28, 0.482, 0.05), 0.034, 0.032, 10, [0.45; 3]);
    b.finish_grounded()
}

/// 4: sandbag barricade (~2.4 m wide, 1.0 m tall, 0.8 m deep).
pub fn sandbags() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    let tones = [srgb(0.62, 0.55, 0.41), srgb(0.57, 0.50, 0.37), srgb(0.66, 0.59, 0.45), srgb(0.52, 0.46, 0.34)];
    let mut k = 0i32;
    for (row, count, w) in [(0, 4, 0.62f32), (1, 4, 0.60), (2, 4, 0.60), (3, 3, 0.62)] {
        for col in 0..count {
            let deep = if row < 3 { 2 } else { 1 };
            for d in 0..deep {
                let (h1, h2, h3) = (hash2(k, 5), hash2(k, 17), hash2(k, 29));
                let stagger = if (row + d) % 2 == 0 { -0.15 } else { 0.15 };
                let x = (col as f32 - (count - 1) as f32 * 0.5) * w + stagger * 0.9 + (h1 - 0.5) * 0.05;
                let z = if deep == 2 { (d as f32 - 0.5) * (0.36 - row as f32 * 0.02) } else { (h3 - 0.5) * 0.06 };
                let c = v3(x, 0.125 + row as f32 * 0.235, z);
                let q = Quat::from_rotation_y((h2 - 0.5) * 0.22) * Quat::from_rotation_z((h3 - 0.5) * 0.12);
                let m = b.mark();
                b.blob(c, v3(0.335, 0.142, 0.200), 2.7, q, 11, tones[(h1 * 3.99) as usize]);
                // Sag over the course below, stitched ends pinched flat
                b.sculpt(m, |p, n| {
                    let l = q.inverse() * (p - c);
                    let end = smooth(0.22, 0.335, l.x.abs());
                    let lump = (fbm3(p * 9.0, 2) - 0.5) * 0.045;
                    let sag = -0.030 * (l.x * 9.0).cos().abs() * smooth(0.02, -0.12, l.y);
                    c + q * v3(l.x, l.y * (1.0 - 0.45 * end) + sag * (1.0 - end), l.z) + n * lump
                });
                // Tied choke
                let s = if h2 > 0.5 { 1.0 } else { -1.0 };
                b.blob(c + q * v3(s * 0.335, 0.0, 0.0), v3(0.030, 0.034, 0.075), 2.4, q, 5, mul_rgb(tones[3], 0.8));
                k += 1;
            }
        }
    }
    b.finish_grounded()
}

/// 5: military supply crate (1.4 x 1.2 x 1.4 m).
pub fn supply_crate() -> MeshData {
    let mut b = MeshBuilder::new(MAT_WOOD);
    let wood = srgb(0.70, 0.60, 0.46);
    let brace = srgb(0.62, 0.52, 0.38);
    let olive = srgb(0.36, 0.38, 0.27);
    b.bx(v3(0.0, 0.62, 0.0), v3(1.28, 1.06, 1.28), mul_rgb(wood, 0.45));
    for side in 0..4 {
        let q = Quat::from_rotation_y(side as f32 * FRAC_PI_2);
        // Individually cut planks with uneven gaps and heights
        for k in 0..6 {
            let h = hash2(k, side);
            let y = 0.190 + k as f32 * 0.172;
            b.rbox_rot(q * v3((h - 0.5) * 0.012, y, 0.650 + h * 0.008), v3(1.300, 0.158, 0.030), q * Quat::from_rotation_z((h - 0.5) * 0.010), 0.007, mul_rgb(wood, 0.80 + h * 0.40));
        }
        // Frame battens and diagonal
        for y in [0.120f32, 1.120] {
            b.rbox_rot(q * v3(0.0, y, 0.682), v3(1.380, 0.130, 0.036), q, 0.010, brace);
        }
        for x in [-0.625f32, 0.625] {
            b.rbox_rot(q * v3(x, 0.62, 0.681), v3(0.130, 0.870, 0.034), q, 0.010, mul_rgb(brace, 0.92));
        }
        b.rbox_rot(q * v3(0.0, 0.62, 0.676), v3(1.360, 0.110, 0.026), q * Quat::from_rotation_z(0.60 * if side % 2 == 0 { 1.0 } else { -1.0 }), 0.008, brace);
        // Steel corner straps with bolts
        b.mat(MAT_PAINT);
        for y in [0.120f32, 1.120] {
            for x in [-0.640f32, 0.640] {
                b.rbox_rot(q * v3(x, y, 0.7035), v3(0.125, 0.115, 0.008), q, 0.003, olive);
                for (dx, dy) in [(-0.035f32, 0.030f32), (0.035, -0.030)] {
                    let p = q * v3(x + dx, y + dy, 0.707);
                    b.cyl(p, p + q * v3(0.0, 0.0, 0.008), 0.012, 0.009, 6, mul_rgb(olive, 1.5));
                }
            }
        }
        b.mat(MAT_WOOD);
    }
    for k in 0..7 {
        let h = hash2(k, 77);
        b.rbox(v3(-0.588 + k as f32 * 0.196, 1.186 + h * 0.006, 0.0), v3(0.184, 0.032, 1.370), 0.008, mul_rgb(wood, 0.85 + h * 0.35));
    }
    // Rope handles
    b.mat(MAT_CLOTH);
    for s in [-1.0f32, 1.0] {
        b.tube(&[v3(s * 0.700, 0.88, -0.170), v3(s * 0.745, 0.80, -0.120), v3(s * 0.755, 0.76, 0.0), v3(s * 0.745, 0.80, 0.120), v3(s * 0.700, 0.88, 0.170)], 0.017, 0.017, 7, srgb(0.60, 0.53, 0.40));
    }
    b.finish_grounded()
}

fn rubble_pile(b: &mut MeshBuilder, seed: i32, n: i32, spread: Vec3, size: f32, brick: Rgb, conc: Rgb) {
    for k in 0..n {
        let h = |s: i32| hash2(k + seed * 131, s);
        let a = h(1) * TAU;
        let r = h(2).sqrt();
        let s = size * (0.45 + h(3) * 0.9);
        let pos = v3(a.cos() * r * spread.x, spread.y * (1.0 - r) * h(4) + s * 0.28, a.sin() * r * spread.z);
        let q = Quat::from_euler(glam::EulerRot::YXZ, h(5) * TAU, (h(6) - 0.5) * 1.1, (h(7) - 0.5) * 1.1);
        if k % 3 == 0 {
            b.mat(MAT_STONE);
            b.rbox_rot(pos, v3(0.22, 0.075, 0.105), q, 0.010, mul_rgb(brick, 0.8 + h(8) * 0.4));
        } else {
            b.mat(MAT_CONCRETE);
            chunk(b, pos, v3(s, s * 0.62, s * 0.8), q, k + seed * 17, mul_rgb(conc, 0.8 + h(8) * 0.4));
        }
    }
}

/// Fractured angular chunk.
fn chunk(b: &mut MeshBuilder, c: Vec3, r: Vec3, q: Quat, seed: i32, col: Rgb) {
    let m = b.mark();
    b.blob(c, r * 0.5, 3.6, q, 8, col);
    let o = v3(seed as f32 * 3.7, seed as f32 * 1.3, 0.0);
    b.sculpt(m, |p, n| p + n * (noise3((p - c) / r.max_element() * 3.4 + o) - 0.5) * r.max_element() * 0.42);
    b.facet(m);
}

/// Wall silhouette helper: masonry columns with a broken top edge, plaster outside, brick core.
fn broken_wall(b: &mut MeshBuilder, half_w: f32, thick: f32, top: impl Fn(f32) -> f32, hole: impl Fn(f32, f32) -> bool, plaster: Rgb, brick: Rgb, seed: f32) {
    let (cw, ch) = (0.20f32, 0.15f32);
    let nx = (half_w * 2.0 / cw).round() as i32;
    let ny = 22;
    let solid = |i: i32, j: i32| -> bool {
        if i < 0 || i >= nx || j < 0 {
            return false;
        }
        let x = -half_w + (i as f32 + 0.5) * cw;
        let y = (j as f32 + 0.5) * ch;
        y < top(x) && !hole(x, y)
    };
    // Plaster survives in patches; the brick core sits 2.5 cm deeper.
    let coated = |x: f32, y: f32, z: f32| fbm3(v3(x * 0.9 + seed, y * 0.9, z * 4.0), 4) + smooth(0.6, 0.0, top(x) - y) * -0.16 > 0.44;
    for i in 0..nx {
        for j in 0..ny {
            if !solid(i, j) {
                continue;
            }
            let (x0, x1) = (-half_w + i as f32 * cw, -half_w + (i + 1) as f32 * cw);
            let (y0, y1) = (j as f32 * ch, (j + 1) as f32 * ch);
            let (xm, ym) = ((x0 + x1) * 0.5, (y0 + y1) * 0.5);
            for s in [-1.0f32, 1.0] {
                let coat = coated(xm, ym, s);
                let z = s * (thick * 0.5 + if coat { 0.0 } else { -0.025 });
                let dirt = 0.62 + 0.38 * smooth(0.0, 0.7, ym);
                b.mat(if coat { MAT_CONCRETE } else { MAT_STONE });
                b.quad([v3(x0, y0, z), v3(x1, y0, z), v3(x1, y1, z), v3(x0, y1, z)], mul_rgb(if coat { plaster } else { brick }, dirt), v3(0.0, 0.0, s));
                // Plaster rim where the coat ends
                if coat {
                    let zi = z - s * 0.025;
                    for (di, dj, p, q, n) in [
                        (1, 0, v3(x1, y0, z), v3(x1, y1, z), Vec3::X),
                        (-1, 0, v3(x0, y0, z), v3(x0, y1, z), -Vec3::X),
                        (0, 1, v3(x0, y1, z), v3(x1, y1, z), Vec3::Y),
                        (0, -1, v3(x0, y0, z), v3(x1, y0, z), -Vec3::Y),
                    ] {
                        let (ox, oy) = (xm + di as f32 * cw, ym + dj as f32 * ch);
                        if solid(i + di, j + dj) && !coated(ox, oy, s) {
                            let e = |v: Vec3| v3(v.x, v.y, zi);
                            b.quad([p, q, e(q), e(p)], mul_rgb(plaster, 0.8), n);
                        }
                    }
                }
            }
            // Broken cross-section shows brick
            b.mat(MAT_STONE);
            let t = thick * 0.5;
            let c = mul_rgb(brick, 0.85 + 0.3 * hash2(i, j));
            if !solid(i, j + 1) {
                b.quad([v3(x0, y1, -t), v3(x1, y1, -t), v3(x1, y1, t), v3(x0, y1, t)], c, Vec3::Y);
            }
            if j > 0 && !solid(i, j - 1) {
                b.quad([v3(x0, y0, -t), v3(x1, y0, -t), v3(x1, y0, t), v3(x0, y0, t)], c, -Vec3::Y);
            }
            for (d, x, n) in [(1, x1, Vec3::X), (-1, x0, -Vec3::X)] {
                if !solid(i + d, j) {
                    b.quad([v3(x, y0, -t), v3(x, y1, -t), v3(x, y1, t), v3(x, y0, t)], c, n);
                }
            }
        }
    }
}

/// 6: shelled masonry wall (~4.0 m wide, 2.4 m tall, 0.6 m deep).
pub fn ruin_wall() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let plaster = srgb(0.68, 0.65, 0.58);
    let brick = srgb(0.58, 0.41, 0.34);
    let conc = srgb(0.58, 0.56, 0.52);
    let top = |x: f32| (1.62 - 0.42 * x * 0.9 + 0.55 * (x * 1.9 + 2.2).sin() + (noise3(v3(x * 3.1, 0.0, 7.0)) - 0.5) * 0.9).clamp(0.45, 2.40);
    broken_wall(&mut b, 2.0, 0.40, top, |x, y| ((x - 0.55) / 0.36).powi(2) + ((y - 0.95) / 0.28).powi(2) < 1.0 + noise3(v3(x * 8.0, y * 8.0, 1.0)) * 0.5, plaster, brick, 0.0);
    b.mat(MAT_CONCRETE);
    b.rbox(v3(0.0, 0.07, 0.0), v3(4.04, 0.24, 0.56), 0.03, mul_rgb(conc, 0.85));
    // Bent rebar
    b.mat(MAT_PAINT);
    let rust = srgb(0.42, 0.26, 0.18);
    for (x, dx, dz) in [(-1.65f32, 0.14f32, 0.10f32), (-1.35, -0.10, 0.22), (-0.70, 0.22, -0.12), (0.15, 0.10, 0.18), (1.25, -0.20, 0.06), (1.60, 0.18, -0.15)] {
        let y = top(x) - 0.05;
        b.tube(&[v3(x, y - 0.1, 0.0), v3(x + dx * 0.2, y + 0.16, dz * 0.3), v3(x + dx, y + 0.34, dz), v3(x + dx * 2.1, y + 0.38, dz * 1.7)], 0.011, 0.010, 6, rust);
    }
    rubble_pile(&mut b, 1, 34, v3(2.0, 0.10, 0.62), 0.26, brick, conc);
    b.finish_grounded()
}

/// 40: farmhouse wall with a framed window opening (4 m wide, 2.6 m tall).
pub fn house_wall() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let plaster = srgb(0.74, 0.69, 0.58);
    let brick = srgb(0.59, 0.42, 0.35);
    let wood = srgb(0.44, 0.35, 0.26);
    let top = |x: f32| (2.55 - smooth(0.5, 2.0, x) * 1.0 + (noise3(v3(x * 2.7, 4.0, 1.0)) - 0.5) * 0.55).clamp(0.6, 2.55);
    broken_wall(&mut b, 2.0, 0.34, top, |x, y| (x + 0.5).abs() < 0.50 && (0.90..1.95).contains(&y), plaster, brick, 9.0);
    b.mat(MAT_WOOD);
    b.rbox(v3(-0.5, 0.880, 0.0), v3(1.24, 0.070, 0.480), 0.015, wood);
    b.rbox(v3(-0.5, 1.990, 0.0), v3(1.30, 0.120, 0.390), 0.015, wood);
    for x in [-0.985f32, -0.015] {
        b.rbox(v3(x, 1.430, 0.0), v3(0.060, 1.050, 0.120), 0.010, wood);
    }
    b.rbox(v3(-0.5, 1.430, 0.0), v3(0.045, 1.050, 0.050), 0.008, wood);
    b.rbox_rot(v3(-0.62, 1.560, 0.01), v3(0.700, 0.040, 0.045), Quat::from_rotation_z(-0.22), 0.008, wood);
    // One shutter hanging from a single hinge
    b.rbox_rot(v3(-1.310, 1.360, 0.205), v3(0.500, 1.040, 0.040), Quat::from_rotation_z(0.13), 0.010, srgb(0.36, 0.43, 0.40));
    b.mat(MAT_CONCRETE);
    b.rbox(v3(0.0, 0.10, 0.0), v3(4.04, 0.30, 0.44), 0.03, srgb(0.52, 0.50, 0.46));
    rubble_pile(&mut b, 5, 22, v3(1.9, 0.08, 0.55), 0.22, brick, srgb(0.60, 0.57, 0.51));
    b.finish_grounded()
}

/// 38: debris heap (~2.4 m wide).
pub fn rubble() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let (brick, conc) = (srgb(0.58, 0.41, 0.34), srgb(0.60, 0.58, 0.53));
    let m = b.mark();
    b.mat(MAT_TERRAIN);
    b.blob(v3(0.0, -0.10, 0.0), v3(1.15, 0.36, 0.95), 2.0, Quat::IDENTITY, 16, srgb(0.47, 0.42, 0.35));
    b.sculpt(m, |p, n| p + n * (fbm3(p * 3.0, 3) - 0.5) * 0.30);
    rubble_pile(&mut b, 9, 46, v3(1.10, 0.46, 0.92), 0.30, brick, conc);
    b.mat(MAT_WOOD);
    for (p, q, l) in [(v3(0.2, 0.36, 0.1), Quat::from_euler(glam::EulerRot::YXZ, 0.6, 0.0, 0.24), 1.9f32), (v3(-0.3, 0.30, -0.2), Quat::from_euler(glam::EulerRot::YXZ, -0.9, 0.0, -0.18), 1.5)] {
        b.rbox_rot(p, v3(l, 0.10, 0.13), q, 0.012, srgb(0.40, 0.32, 0.24));
    }
    b.finish_grounded()
}

/// 34: weathered boulder (~1.4 m). Tinted per map.
pub fn rock() -> MeshData {
    let mut b = MeshBuilder::new(MAT_ROCK);
    for (c, r, s) in [(v3(0.0, 0.26, 0.0), v3(0.68, 0.50, 0.54), 1.0f32), (v3(0.62, 0.10, 0.30), v3(0.27, 0.20, 0.24), 5.0), (v3(-0.55, 0.08, -0.36), v3(0.22, 0.16, 0.20), 9.0)] {
        let m = b.mark();
        b.blob(c, r, 2.6, Quat::from_rotation_y(s), 18, [0.40, 0.40, 0.385]);
        b.sculpt(m, |p, n| {
            // Quantized noise gives planar fracture faces instead of a potato.
            let q = noise3(p * 2.4 / r.x.max(0.4) + Vec3::splat(s));
            let f = fbm3(p * 5.0 + Vec3::splat(s), 3) - 0.5;
            p + n * r.x * (((q * 5.0).round() / 5.0 - 0.5) * 0.42 + f * 0.24)
        });
        b.paint(m, |p, n, c| lerp_rgb(c, [0.44, 0.50, 0.32], smooth(0.45, 0.9, n.y) * smooth(0.45, 0.6, fbm3(p * 4.0, 3)) * 0.6));
    }
    b.finish_grounded()
}

/// 3 / 29: conifer (~5.5 m). LOD 0 has individually modeled drooping boughs.
pub fn conifer(lod: u8) -> MeshData {
    let mut b = MeshBuilder::with_lod(MAT_BARK, lod);
    let bark = srgb(0.44, 0.36, 0.29);
    let m = b.mark();
    b.tube_c(&[(v3(0.0, -0.25, 0.0), 0.34, bark), (v3(0.0, 0.10, 0.0), 0.225, bark), (v3(0.02, 0.60, 0.01), 0.175, bark), (v3(0.03, 2.40, 0.0), 0.120, bark), (v3(0.0, 4.20, 0.02), 0.055, bark), (v3(0.0, 5.30, 0.0), 0.012, bark)], 11, false);
    if b.detail() {
        b.sculpt(m, |p, n| p + n * ((p.z.atan2(p.x) * 5.0).sin() * 0.05 * smooth(0.7, -0.1, p.y)));
        for k in 0..7 {
            let (a, y) = (hash2(k, 3) * TAU, 0.75 + k as f32 * 0.14);
            let d = v3(a.cos(), 0.12, a.sin());
            b.cyl(v3(0.0, y, 0.0) + d * 0.12, v3(0.0, y, 0.0) + d * (0.34 + hash2(k, 9) * 0.25), 0.017, 0.005, 5, mul_rgb(bark, 0.8));
        }
    }
    b.mat(MAT_FOLIAGE);
    let (deep, lit) = (srgb(0.17, 0.25, 0.14), srgb(0.36, 0.44, 0.24));
    let whorls = if b.detail() { 21 } else { 9 };
    for w in 0..whorls {
        let t = w as f32 / (whorls - 1) as f32;
        let y = 0.95 + t * 4.35;
        let reach = (1.62 * (1.0 - t).powf(0.85) + 0.16) * (0.88 + 0.24 * hash2(w, 41));
        let boughs = if b.detail() { 10 - (t * 4.0) as i32 } else { 7 };
        for k in 0..boughs {
            let h = hash2(w * 31 + k, 57);
            let a = (k as f32 + h * 0.6 + w as f32 * 0.41) / boughs as f32 * TAU;
            let d = v3(a.cos(), 0.0, a.sin());
            let side = v3(-d.z, 0.0, d.x);
            let len = reach * (0.80 + 0.35 * h);
            let droop = len * (0.58 - 0.36 * t);
            // Spine: rises slightly, then droops under its own weight
            let spine = |s: f32| v3(0.0, y + len * 0.10 * s - droop * s * s, 0.0) + d * (len * s);
            let n_up = |s: f32| (Vec3::Y * 0.85 + d * (0.35 + 0.4 * s)).normalize();
            let segs = if b.detail() { 4 } else { 1 };
            for i in 0..segs {
                let (s0, s1) = (i as f32 / segs as f32, (i + 1) as f32 / segs as f32);
                let wide = len * 0.46 * (1.0 - s0).powf(0.7) + 0.06;
                let c0 = lerp_rgb(deep, lit, s0 * 0.8);
                let c1 = lerp_rgb(deep, lit, 0.45 + s1 * 0.55 + (h - 0.5) * 0.3);
                let bend = (20.0 + 45.0 * s1) as i8;
                if segs == 1 {
                    let base = spine(0.0);
                    b.blade(base - side * len * 0.52 - d * 0.1, base + side * len * 0.52 - d * 0.1, spine(1.0), n_up(0.5), lerp_rgb(deep, lit, 0.25), c1, 0);
                    continue;
                }
                // Paired side sprays sweeping forward, plus the leader; serrated silhouette, no alpha test
                let p = spine(s0);
                for sg in [-1.0f32, 1.0] {
                    let tip = spine((s0 + 0.30).min(1.04)) + side * (sg * wide) - Vec3::Y * wide * 0.22;
                    b.blade(p, spine((s0 + 0.24).min(1.0)), tip, (n_up(s0) + side * (sg * 0.25)).normalize(), c0, c1, bend);
                }
                if i == segs - 1 {
                    b.blade(p - side * 0.06, p + side * 0.06, spine(1.10), n_up(1.0), c0, c1, bend);
                }
            }
        }
    }
    for k in 0..4 {
        let a = k as f32 * FRAC_PI_2;
        let d = v3(a.cos(), 0.0, a.sin()) * 0.10;
        b.blade(v3(0.0, 5.05, 0.0) - d, v3(0.0, 5.05, 0.0) + d, v3(0.0, 5.62, 0.0), (d + Vec3::Y).normalize(), deep, lit, 60);
    }
    b.finish()
}

/// 39: shattered, burned tree (~4.5 m).
pub fn dead_tree() -> MeshData {
    let mut b = MeshBuilder::new(MAT_BARK);
    let c = srgb(0.33, 0.29, 0.26);
    let char = srgb(0.13, 0.12, 0.12);
    fn grow(b: &mut MeshBuilder, p: Vec3, d: Vec3, r: f32, len: f32, depth: i32, seed: i32, c0: Rgb, c1: Rgb) {
        let h = |k: i32| hash2(seed, k) - 0.5;
        let m = p + d * len * 0.5 + v3(h(1), h(2) * 0.4, h(3)) * len * 0.22;
        let e = p + d * len + v3(h(4), h(5) * 0.4, h(6)) * len * 0.22;
        b.tube_c(&[(p, r, c0), (m, r * 0.80, lerp_rgb(c0, c1, 0.5)), (e, r * if depth == 0 { 0.12 } else { 0.62 }, c1)], if depth > 1 { 10 } else { 6 }, true);
        if depth == 0 {
            return;
        }
        for k in 0..3 {
            let a = (k as f32 + h(10 + k) * 0.8) / 3.0 * TAU;
            let nd = (d * 0.75 + v3(a.cos(), 0.25 + h(20 + k) * 0.5, a.sin()) * 0.75).normalize();
            let at = if k == 0 { e } else { m.lerp(e, 0.3 + 0.35 * k as f32) };
            grow(b, at, nd, r * 0.48, len * (0.62 + h(30 + k) * 0.3), depth - 1, seed * 3 + k + 1, c1, c1);
        }
    }
    let m = b.mark();
    b.tube_c(&[(v3(0.0, -0.25, 0.0), 0.36, c), (v3(0.0, 0.15, 0.0), 0.23, c)], 11, false);
    b.sculpt(m, |p, n| p + n * ((p.z.atan2(p.x) * 5.0).sin() * 0.06));
    grow(&mut b, v3(0.0, 0.12, 0.0), v3(0.05, 1.0, 0.02).normalize(), 0.235, 2.1, 3, 7, c, char);
    b.finish_grounded()
}

/// 33: ~2.6 m patch of mixed grass, seed heads and weeds. Origin on the ground.
pub fn grass_patch() -> MeshData {
    let mut b = MeshBuilder::new(MAT_FOLIAGE);
    let (root, green, straw) = (srgb(0.24, 0.27, 0.15), srgb(0.44, 0.50, 0.25), srgb(0.66, 0.60, 0.36));
    for t in 0..34 {
        let (a, r) = (hash2(t, 1) * TAU, hash2(t, 2).sqrt() * 1.30);
        let c = v3(a.cos() * r, -0.03, a.sin() * r);
        let tall = 0.16 + 0.26 * hash2(t, 3) * (1.2 - r * 0.6);
        let dry = hash2(t, 4);
        for k in 0..6 {
            let h = |s: i32| hash2(t * 17 + k, s);
            let ang = h(5) * TAU;
            let d = v3(ang.cos(), 0.0, ang.sin());
            let side = v3(-d.z, 0.0, d.x) * (0.009 + h(6) * 0.008);
            let base = c + d * h(7) * 0.07;
            let len = tall * (0.65 + h(8) * 0.6);
            let tip = base + d * len * (0.25 + h(9) * 0.45) + Vec3::Y * len;
            let col = lerp_rgb(green, straw, (dry * 0.75 + h(10) * 0.35).min(1.0));
            // Normals lean up so blades shade like the ground they grow from.
            b.blade(base - side, base + side, tip, (Vec3::Y * 1.6 + d * 0.5).normalize(), root, col, (50.0 + 70.0 * h(11)) as i8);
        }
    }
    for t in 0..5 {
        let (a, r) = (hash2(t, 61) * TAU, hash2(t, 62) * 1.1);
        let c = v3(a.cos() * r, 0.0, a.sin() * r);
        for k in 0..5 {
            let ang = (k as f32 + hash2(t, k)) / 5.0 * TAU;
            let d = v3(ang.cos(), 0.0, ang.sin());
            let side = v3(-d.z, 0.0, d.x) * 0.045;
            b.blade(c + d * 0.07 - side + Vec3::Y * 0.04, c + d * 0.07 + side + Vec3::Y * 0.04, c + d * 0.20 + Vec3::Y * 0.09, Vec3::Y, root, green, 8);
        }
    }
    b.finish_raw()
}

/// 36: 2.5 m of triple-strand concertina wire between two steel pickets, along Z.
pub fn barbed_wire() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let steel = srgb(0.52, 0.50, 0.47);
    let rust = srgb(0.40, 0.27, 0.20);
    let l = 2.5f32;
    b.mat(MAT_PAINT);
    for z in [-l * 0.5, 0.0] {
        b.rbox(v3(0.0, 0.55, z), v3(0.045, 1.35, 0.045), 0.012, rust);
        b.tube(&[v3(0.0, 1.10, z), v3(0.050, 1.13, z), v3(0.050, 1.18, z)], 0.007, 0.007, 5, rust);
    }
    b.mat(MAT_GUNMETAL);
    // Coil
    let turns = 9;
    let n = turns * 10;
    let pts: Vec<Vec3> = (0..=n)
        .map(|k| {
            let t = k as f32 / n as f32;
            let a = t * turns as f32 * TAU;
            v3(0.18 + a.cos() * 0.33, 0.37 + a.sin() * 0.33, (t - 0.5) * l)
        })
        .collect();
    b.tube(&pts, 0.0055, 0.0055, 3, steel);
    for k in (0..n).step_by(4) {
        let p = pts[k as usize];
        for q in [0.7f32, -0.7] {
            let d = Quat::from_euler(glam::EulerRot::XYZ, q, k as f32, 0.8) * v3(0.0, 0.030, 0.0);
            b.blade(p - d, p - d + v3(0.005, 0.0, 0.005), p + d, Vec3::Y, steel, steel, 0);
        }
    }
    for y in [0.45f32, 0.80, 1.12] {
        b.tube(&[v3(0.0, y, -l * 0.5), v3(0.0, y - 0.03, 0.0 - l * 0.25), v3(0.0, y, 0.0), v3(0.0, y - 0.03, l * 0.25), v3(0.0, y, l * 0.5)], 0.0050, 0.0050, 4, steel);
        for k in 0..12 {
            let p = v3(0.0, y - 0.015, -l * 0.5 + (k as f32 + 0.5) * l / 12.0);
            let d = Quat::from_rotation_x(0.6 + k as f32) * v3(0.0, 0.027, 0.0);
            b.blade(p - d, p - d + v3(0.005, 0.0, 0.0), p + d, Vec3::Y, steel, steel, 0);
        }
    }
    b.finish_raw()
}

/// 32: timber guard tower (3 x 3 m platform at 4.6 m, 7.2 m overall).
pub fn watchtower() -> MeshData {
    let mut b = MeshBuilder::new(MAT_WOOD);
    let wood = srgb(0.52, 0.42, 0.31);
    let dark = srgb(0.40, 0.32, 0.24);
    let beam = |b: &mut MeshBuilder, p: Vec3, q: Vec3, w: f32, c: Rgb| {
        let d = q - p;
        b.rbox_rot((p + q) * 0.5, v3(w, w, d.length()), Quat::from_rotation_arc(Vec3::Z, d.normalize()), w * 0.12, c);
    };
    let leg = |sx: f32, sz: f32, y: f32| {
        let k = 1.35 - 0.25 * (y / 4.5).min(1.0);
        v3(sx * k, y, sz * k)
    };
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            beam(&mut b, leg(sx, sz, -0.2), leg(sx, sz, 4.55), 0.17, wood);
            beam(&mut b, v3(sx * 1.36, 4.6, sz * 1.36), v3(sx * 1.36, 6.62, sz * 1.36), 0.12, wood);
        }
    }
    // X-bracing and girts on every face
    let corners = [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    for k in 0..4 {
        let (a, c) = (corners[k], corners[(k + 1) % 4]);
        for (y0, y1) in [(0.35f32, 2.30f32), (2.45, 4.30)] {
            beam(&mut b, leg(a.0, a.1, y0), leg(c.0, c.1, y1), 0.075, dark);
            beam(&mut b, leg(c.0, c.1, y0), leg(a.0, a.1, y1), 0.075, dark);
        }
        beam(&mut b, leg(a.0, a.1, 2.38), leg(c.0, c.1, 2.38), 0.10, wood);
        beam(&mut b, leg(a.0, a.1, 4.42), leg(c.0, c.1, 4.42), 0.14, wood);
    }
    for k in 0..12 {
        let h = hash2(k, 7);
        b.rbox(v3(-1.43 + k as f32 * 0.26, 4.585 + h * 0.008, (h - 0.5) * 0.06), v3(0.245, 0.055, 3.10), 0.010, mul_rgb(wood, 0.8 + h * 0.4));
    }
    // Parapet planks with sandbags on the threat side; gap over the ladder
    for k in 0..4 {
        let q = Quat::from_rotation_y(k as f32 * FRAC_PI_2);
        for r in 0..4 {
            let h = hash2(k, r + 50);
            if k == 0 {
                for x in [-1.02f32, 1.02] {
                    b.rbox_rot(q * v3(x, 4.78 + r as f32 * 0.215, 1.44), v3(0.86, 0.19, 0.045), q, 0.010, mul_rgb(wood, 0.8 + h * 0.4));
                }
            } else {
                b.rbox_rot(q * v3((h - 0.5) * 0.10, 4.78 + r as f32 * 0.215, 1.44), v3(2.94, 0.19, 0.045), q * Quat::from_rotation_z((h - 0.5) * 0.02), 0.010, mul_rgb(wood, 0.8 + h * 0.4));
            }
        }
    }
    b.mat(MAT_CLOTH);
    for k in 0..5 {
        b.blob(v3(-1.12 + k as f32 * 0.56, 5.64, -1.42), v3(0.31, 0.11, 0.19), 2.7, Quat::from_rotation_y((hash2(k, 90) - 0.5) * 0.3), 10, srgb(0.60, 0.53, 0.40));
    }
    // Corrugated steel roof
    b.mat(MAT_PAINT);
    let tin = srgb(0.50, 0.46, 0.41);
    let n = 44;
    let tilt = Quat::from_rotation_x(0.16);
    let up = |k: i32| v3(-1.85 + k as f32 * 3.7 / n as f32, (k as f32 * 1.6).sin() * 0.028, 0.0);
    for k in 0..n {
        let (p, q) = (up(k), up(k + 1));
        for (s, z) in [(1.0f32, 0.0f32), (-1.0, -0.012)] {
            let f = |v: Vec3, zz: f32| v3(0.0, 6.78 + z, 0.0) + tilt * v3(v.x, v.y, zz);
            b.quad([f(p, -1.85), f(q, -1.85), f(q, 1.85), f(p, 1.85)], mul_rgb(tin, if s > 0.0 { 1.0 } else { 0.5 }), Vec3::Y * s);
        }
    }
    // Searchlight and ladder
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(1.1, 5.55, -1.55), v3(1.1, 5.95, -1.55), 0.025, 0.025, 8, srgb(0.30, 0.30, 0.30));
    b.loft(&[rz(1.1, 6.02, -1.45, 0.07, 0.07, srgb(0.28, 0.30, 0.26)), rz(1.1, 6.02, -1.50, 0.15, 0.15, srgb(0.28, 0.30, 0.26)), rz(1.1, 6.02, -1.72, 0.18, 0.18, srgb(0.28, 0.30, 0.26)), rz(1.1, 6.02, -1.72, 0.16, 0.16, srgb(0.85, 0.85, 0.78))], 16, true, true);
    b.mat(MAT_WOOD);
    for x in [-0.28f32, 0.28] {
        beam(&mut b, v3(x, -0.1, 2.05), v3(x, 5.15, 1.52), 0.07, wood);
    }
    for k in 0..14 {
        let y = 0.25 + k as f32 * 0.33;
        b.rbox(v3(0.0, y, 2.05 - (y + 0.1) * 0.101), v3(0.60, 0.045, 0.055), 0.010, dark);
    }
    b.finish_grounded()
}

/// 31: burned-out 6-wheel army truck (~2.3 x 2.7 x 6.2 m), cab toward +Z.
pub fn truck() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let paint = srgb(0.38, 0.37, 0.29);
    let burnt = srgb(0.25, 0.20, 0.17);
    let frame = srgb(0.20, 0.18, 0.17);
    let tire = srgb(0.17, 0.17, 0.17);
    let m = b.mark();
    for x in [-0.42f32, 0.42] {
        b.rbox(v3(x, 0.80, -0.1), v3(0.10, 0.20, 5.9), 0.015, frame);
    }
    // Hood with grille and fenders
    b.loft(&[rz(0.0, 1.22, 3.02, 0.62, 0.40, paint).p(5.0), rz(0.0, 1.24, 2.96, 0.68, 0.44, paint).p(5.0), rz(0.0, 1.32, 1.90, 0.80, 0.50, paint).p(5.0)], 20, true, false);
    for k in 0..7 {
        b.rbox(v3(-0.42 + k as f32 * 0.14, 1.18, 3.035), v3(0.045, 0.56, 0.030), 0.006, mul_rgb(frame, 0.7));
    }
    b.rbox(v3(0.0, 0.74, 3.18), v3(2.20, 0.22, 0.12), 0.025, frame);
    for s in [-1.0f32, 1.0] {
        b.loft(&[rz(s * 0.95, 1.02, 3.02, 0.22, 0.05, paint).p(4.0), rz(s * 0.95, 1.20, 2.80, 0.24, 0.05, paint).p(4.0), rz(s * 0.95, 1.26, 2.40, 0.24, 0.05, paint).p(4.0), rz(s * 0.95, 1.16, 1.98, 0.24, 0.05, paint).p(4.0), rz(s * 0.95, 0.86, 1.72, 0.22, 0.05, paint).p(4.0)], 12, true, true);
        b.cyl(v3(s * 0.88, 1.36, 2.72), v3(s * 0.88, 1.36, 2.92), 0.12, 0.14, 14, frame);
        b.cyl(v3(s * 0.88, 1.36, 2.915), v3(s * 0.88, 1.36, 2.925), 0.115, 0.115, 14, srgb(0.40, 0.40, 0.38));
        // Cab posts, doors (left one blown open), step
        b.rbox(v3(s * 1.04, 1.90, 1.86), v3(0.07, 0.86, 0.08), 0.015, paint);
        b.rbox(v3(s * 1.04, 1.90, 0.72), v3(0.07, 0.86, 0.08), 0.015, paint);
        b.rbox(v3(s * 1.02, 0.82, 1.28), v3(0.30, 0.05, 0.90), 0.012, frame);
    }
    b.rbox(v3(-1.05, 1.22, 1.30), v3(0.055, 0.70, 1.06), 0.015, paint);
    b.rbox_rot(v3(1.42, 1.20, 1.95), v3(0.055, 0.70, 1.02), Quat::from_rotation_y(0.95), 0.015, burnt);
    b.rbox(v3(0.0, 1.22, 0.70), v3(2.14, 0.72, 0.06), 0.015, paint);
    b.rbox(v3(0.0, 0.94, 1.30), v3(2.10, 0.06, 1.20), 0.015, frame);
    b.rbox_rot(v3(0.0, 2.34, 1.28), v3(2.16, 0.07, 1.26), Quat::from_rotation_z(0.03), 0.025, burnt);
    b.rbox(v3(0.0, 1.62, 1.86), v3(2.10, 0.08, 0.10), 0.02, paint);
    b.rbox(v3(0.0, 1.98, 1.87), v3(0.05, 0.70, 0.06), 0.012, paint);
    // Dash, seat springs, steering wheel
    b.rbox(v3(0.0, 1.42, 1.70), v3(1.96, 0.24, 0.26), 0.04, frame);
    for x in [-0.55f32, 0.45] {
        b.rbox(v3(x, 1.18, 1.10), v3(0.62, 0.14, 0.52), 0.03, burnt);
        b.rbox_rot(v3(x, 1.48, 0.84), v3(0.62, 0.54, 0.10), Quat::from_rotation_x(-0.14), 0.03, burnt);
    }
    let ring: Vec<Vec3> = (0..=14).map(|k| k as f32 / 14.0 * TAU).map(|a| v3(0.45, 1.58, 1.46) + Quat::from_rotation_x(-0.6) * v3(a.cos() * 0.21, 0.0, a.sin() * 0.21)).collect();
    b.tube(&ring, 0.016, 0.016, 6, frame);
    // Cargo bed: floor, slatted sides, bent canvas hoops
    b.rbox(v3(0.0, 1.02, -1.22), v3(2.26, 0.08, 3.70), 0.015, burnt);
    b.mat(MAT_WOOD);
    for s in [-1.0f32, 1.0] {
        for k in 0..4 {
            if s > 0.0 && k == 3 {
                continue;
            }
            b.rbox_rot(v3(s * 1.12, 1.17 + k as f32 * 0.17, -1.22), v3(0.040, 0.145, 3.66), Quat::from_rotation_x((hash2(k, 3) - 0.5) * 0.02), 0.008, srgb(0.30, 0.25, 0.21));
        }
    }
    b.mat(MAT_PAINT);
    for k in 0..4 {
        let z = -2.90 + k as f32 * 1.12;
        let sag = [0.0f32, 0.10, 0.34, 0.04][k];
        b.tube(&[v3(-1.12, 1.10, z), v3(-1.10, 2.05, z), v3(-0.72, 2.52 - sag, z + sag * 0.3), v3(0.0, 2.64 - sag * 1.6, z + sag * 0.5), v3(0.72, 2.52 - sag, z + sag * 0.3), v3(1.10, 2.05, z), v3(1.12, 1.10, z)], 0.022, 0.022, 7, frame);
    }
    b.cyl(v3(0.78, 0.72, 0.10), v3(0.78, 0.72, 0.62), 0.20, 0.20, 14, burnt); // fuel tank
    b.cyl(v3(-1.12, 1.0, 0.56), v3(-1.12, 2.55, 0.56), 0.045, 0.045, 10, frame); // exhaust stack
    b.paint(m, |p, _, c| {
        let n = fbm3(p * 1.8, 4);
        let c = lerp_rgb(c, srgb(0.50, 0.31, 0.20), smooth(0.46, 0.62, n) * 0.85);
        lerp_rgb(c, srgb(0.09, 0.085, 0.08), smooth(0.40, 0.70, fbm3(p * 1.1 + Vec3::splat(20.0), 3) + (p.y - 1.4) * 0.10) * 0.8)
    });
    // Axles and wheels; the front-left tire burned down to the rim
    for (z, dual) in [(2.38f32, false), (-1.05, true), (-2.35, true)] {
        b.mat(MAT_PAINT);
        b.cyl(v3(-0.95, 0.52, z), v3(0.95, 0.52, z), 0.07, 0.07, 10, frame);
        for s in [-1.0f32, 1.0] {
            let flat = z > 2.0 && s > 0.0;
            let w = if dual { 0.40 } else { 0.27 };
            let x = s * (1.12 - w * 0.5);
            let r = if flat { 0.34 } else { 0.52 };
            let wheel = |dx: f32, rr: f32, c: Rgb| Ring { c: v3(x + s * dx, r, z), u: Vec3::Z * rr, v: Vec3::Y * rr, p: 2.0, col: c };
            let h = w * 0.5;
            if !flat {
                b.mat(MAT_PLAIN);
                b.loft(&[wheel(-h, 0.32, tire), wheel(-h, 0.47, tire), wheel(-h + 0.04, 0.52, tire), wheel(h - 0.04, 0.52, tire), wheel(h, 0.47, tire), wheel(h, 0.32, tire), wheel(h - 0.07, 0.30, tire)], 24, true, false);
                for k in 0..20 {
                    let a = k as f32 / 20.0 * TAU;
                    b.bx_rot(v3(x, r + a.sin() * 0.522, z + a.cos() * 0.522), v3(w * 0.86, 0.030, 0.070), Quat::from_rotation_x(-a + FRAC_PI_2), mul_rgb(tire, 0.8));
                }
            }
            b.mat(MAT_PAINT);
            b.loft(&[wheel(h - 0.02, 0.33, burnt), wheel(h - 0.05, 0.29, burnt), wheel(h - 0.12, 0.22, burnt), wheel(h - 0.08, 0.12, burnt), wheel(h - 0.01, 0.09, burnt)], 18, false, true);
        }
    }
    b.finish_grounded()
}

// ---------------------------------------------------------------------------------- LV-426

const RESIN_LO: Rgb = [0.34, 0.37, 0.36];
const RESIN_HI: Rgb = [0.74, 0.78, 0.74];

/// Tapered resin conduit with rib collars.
fn conduit(b: &mut MeshBuilder, path: &[Vec3], r0: f32, r1: f32, sides: usize, ribs: usize) {
    // Catmull-Rom through the control points
    let n = path.len() - 1;
    let at = |t: f32| -> Vec3 {
        let f = (t * n as f32).min(n as f32 - 1e-4);
        let i = f as usize;
        let u = f - i as f32;
        let g = |k: isize| path[(i as isize + k).clamp(0, n as isize) as usize];
        let (p0, p1, p2, p3) = (g(-1), g(0), g(1), g(2));
        0.5 * (2.0 * p1 + (p2 - p0) * u + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * u * u + (3.0 * p1 - p0 - 3.0 * p2 + p3) * u * u * u)
    };
    let steps = ribs * 2;
    let pts: Vec<_> = (0..=steps)
        .map(|k| {
            let t = k as f32 / steps as f32;
            let r = r0 + (r1 - r0) * t;
            if k % 2 == 1 { (at(t), r * 1.12, RESIN_HI) } else { (at(t), r * 0.86, RESIN_LO) }
        })
        .collect();
    b.tube_c(&pts, sides, true);
}

/// 15: hive spire (~7 m): a braided bundle of ribbed conduits fused by resin webbing.
pub fn hive_spire() -> MeshData {
    let mut b = MeshBuilder::new(MAT_RESIN);
    let m = b.mark();
    let core: Vec<_> = (0..=16)
        .map(|k| {
            let t = k as f32 / 16.0;
            let lean = v3((t * 2.6).sin() * 0.50 * t, 0.0, ((t * 1.9).cos() - 1.0) * 0.35 * t);
            let r = 0.92 * (1.0 - t).powf(0.75) + 0.05 + 0.30 * (1.0 - t).powi(6);
            (v3(0.0, t * 6.9 - 0.15, 0.0) + lean, r * if k % 2 == 0 { 0.92 } else { 1.05 }, lerp_rgb(RESIN_LO, RESIN_HI, 0.25 + 0.4 * t))
        })
        .collect();
    b.tube_c(&core, 18, true);
    b.sculpt(m, |p, n| p + n * ((fbm3(v3(p.x * 1.4, p.y * 0.8, p.z * 1.4), 3) - 0.5) * 0.55 * smooth(7.0, 2.0, p.y)));
    for k in 0..7 {
        let a0 = k as f32 / 7.0 * TAU;
        let h = hash2(k, 5);
        let top = 0.45 + h * 0.50;
        let path: Vec<Vec3> = (0..7)
            .map(|i| {
                let s = i as f32 / 6.0;
                let t = s * top;
                let a = a0 + s * (1.4 + h);
                let r = 0.96 * (1.0 - t).powf(0.75) + 0.10 + 1.15 * (1.0 - s).powi(4);
                let lean = v3((t * 2.6).sin() * 0.50 * t, 0.0, ((t * 1.9).cos() - 1.0) * 0.35 * t);
                v3(a.cos() * r, t * 6.9 - 0.12, a.sin() * r) + lean
            })
            .collect();
        conduit(&mut b, &path, 0.200, 0.055, 9, 13);
    }
    // Secondary spikes breaking the silhouette
    for k in 0..6 {
        let a = hash2(k, 31) * TAU;
        let y = 1.6 + k as f32 * 0.75;
        let r = 0.80 * (1.0 - y / 7.0).powf(0.75);
        let d = v3(a.cos(), 0.0, a.sin());
        conduit(&mut b, &[v3(0.1, y, 0.0) + d * r * 0.7, v3(0.12, y + 0.35, 0.0) + d * (r + 0.38), v3(0.12, y + 1.05, 0.0) + d * (r + 0.46)], 0.115, 0.010, 7, 5);
    }
    b.finish_grounded()
}

/// 16: Ovomorph (~1 m) with a four-lobed mouth, veins and a root collar.
pub fn alien_egg() -> MeshData {
    let mut b = MeshBuilder::new(MAT_SKIN);
    let shell = srgb(0.64, 0.58, 0.44);
    let dark = srgb(0.36, 0.33, 0.25);
    let m = b.mark();
    let prof = [(-0.05f32, 0.30f32), (0.06, 0.34), (0.20, 0.385), (0.38, 0.410), (0.56, 0.392), (0.72, 0.335), (0.84, 0.262), (0.92, 0.205), (0.965, 0.160), (0.950, 0.100), (0.900, 0.060)];
    let rings: Vec<Ring> = prof.iter().map(|&(y, r)| ry(0.0, y, 0.0, r, r, lerp_rgb(dark, shell, y * 1.2))).collect();
    b.loft(&rings, 28, false, true);
    b.sculpt(m, |p, n| {
        let a = p.z.atan2(p.x);
        // Four petals: creases at the lobe borders deepen toward the crown
        let lobe = (a * 2.0).cos().abs().powf(0.35);
        let crown = smooth(0.58, 0.95, p.y);
        p + n * ((fbm3(p * 6.0, 3) - 0.5) * 0.06 - (1.0 - lobe) * 0.075 * crown) + v3(0.0, (lobe - 0.5) * 0.075 * crown, 0.0)
    });
    b.paint(m, |p, _, c| {
        let r = (p.x * p.x + p.z * p.z).sqrt();
        let wet = smooth(0.150, 0.085, r) * smooth(0.80, 0.90, p.y);
        lerp_rgb(mul_rgb(c, 0.75 + 0.5 * fbm3(p * 8.0, 3)), srgb(0.62, 0.30, 0.26), wet)
    });
    b.mat(MAT_RESIN);
    for k in 0..9 {
        let a0 = k as f32 / 9.0 * TAU + hash2(k, 3) * 0.4;
        let path: Vec<_> = (0..5)
            .map(|i| {
                let t = i as f32 / 4.0;
                let a = a0 + (hash2(k, i + 7) - 0.5) * 0.5 * t;
                let y = 0.02 + t * (0.42 + hash2(k, 21) * 0.25);
                let r = 0.40 * (1.0 - (y - 0.38).powi(2) * 1.15) + 0.16 * (1.0 - t).powi(5);
                (v3(a.cos() * r, y - 0.03, a.sin() * r), 0.030 * (1.0 - t) + 0.007, lerp_rgb(dark, shell, t * 0.6))
            })
            .collect();
        b.tube_c(&path, 6, true);
    }
    b.finish_grounded()
}

/// 35: vaulted hive rib arch (~7 m span, 5 m tall), opening along Z.
pub fn hive_arch() -> MeshData {
    let mut b = MeshBuilder::new(MAT_RESIN);
    let arc = |t: f32, r: f32, z: f32| {
        let a = std::f32::consts::PI * t;
        v3(a.cos() * r, a.sin().max(0.0).powf(0.8) * (r * 1.35) - 0.2, z)
    };
    for (z, r, w) in [(0.0f32, 3.5f32, 0.34f32), (-0.55, 3.25, 0.20), (0.55, 3.25, 0.20)] {
        let path: Vec<Vec3> = (0..=10).map(|k| arc(k as f32 / 10.0, r, z * (1.0 + 0.5 * (k as f32 * 0.314).cos().abs()))).collect();
        conduit(&mut b, &path, w, w, 11, 22);
    }
    for k in 1..12 {
        let t = k as f32 / 12.0;
        let (p, c) = (arc(t, 3.5, 0.0), v3(0.0, 1.4, 0.0));
        let out = (p - c).normalize();
        b.tube_c(&[(p + out * 0.18, 0.10, RESIN_HI), (p + out * (0.55 + hash2(k, 2) * 0.35) + v3(0.0, 0.0, -0.25), 0.045, RESIN_LO), (p + out * 0.85 + v3(0.0, 0.0, -0.55), 0.006, RESIN_HI)], 7, true);
        for s in [-1.0f32, 1.0] {
            b.tube_c(&[(p - out * 0.10, 0.07, RESIN_LO), (arc(t, 3.18, s * 0.35), 0.05, RESIN_HI), (arc(t, 3.25, s * 0.62), 0.06, RESIN_LO)], 6, true);
        }
        // Hanging resin drips
        if (3..=9).contains(&k) {
            let l = 0.35 + hash2(k, 9) * 0.9;
            b.tube_c(&[(p - out * 0.2, 0.055, RESIN_LO), (p - out * 0.2 - v3(0.0, l * 0.6, 0.0), 0.022, RESIN_HI), (p - out * 0.2 - v3(0.0, l, 0.0), 0.004, RESIN_HI)], 6, true);
        }
    }
    b.finish_grounded()
}

/// 37: secreted resin barricade (~4 m wide, 2.4 m tall) with an embedded host.
pub fn resin_wall() -> MeshData {
    let mut b = MeshBuilder::new(MAT_RESIN);
    let top = |x: f32| 1.85 + 0.45 * (x * 1.7 + 0.8).sin() - x * x * 0.17;
    let m = b.mark();
    let rings: Vec<Ring> = (0..=20)
        .map(|k| {
            let x = -2.0 + k as f32 * 0.2;
            let h = top(x).max(0.4);
            Ring { c: v3(x, h * 0.42, 0.0), u: Vec3::Y * (h * 0.58), v: Vec3::Z * (0.26 + 0.05 * (x * 3.0).cos()), p: 2.6, col: lerp_rgb(RESIN_LO, RESIN_HI, 0.35) }
        })
        .collect();
    b.loft(&rings, 22, true, true);
    b.sculpt(m, |p, n| p + n * ((fbm3(p * 1.7, 4) - 0.5) * 0.40 - 0.02));
    for k in 0..13 {
        let x0 = -1.95 + k as f32 * 0.325;
        for s in [-1.0f32, 1.0] {
            let h = |i: i32| hash2(k * 2 + (s > 0.0) as i32, i) - 0.5;
            let t = top(x0).max(0.5) + 0.05 + h(9) * 0.3;
            conduit(&mut b, &[v3(x0 + h(1) * 0.4, -0.08, s * (0.62 + h(2) * 0.3)), v3(x0 + h(3) * 0.3, t * 0.35, s * 0.33), v3(x0 + h(4) * 0.4, t * 0.72, s * 0.27), v3(x0 + h(5) * 0.3, t, s * 0.02)], 0.095 + h(6) * 0.04, 0.050, 8, 9);
        }
    }
    // Cocooned colonist, half submerged
    b.mat(MAT_SKIN);
    let pale = srgb(0.62, 0.58, 0.52);
    b.blob(v3(0.55, 1.42, 0.36), v3(0.085, 0.115, 0.100), 2.1, Quat::from_rotation_x(0.5), 12, pale);
    b.mat(MAT_CLOTH);
    b.blob(v3(0.56, 1.06, 0.26), v3(0.20, 0.28, 0.14), 2.5, Quat::IDENTITY, 12, srgb(0.45, 0.38, 0.27));
    b.mat(MAT_SKIN);
    b.tube(&[v3(0.40, 1.24, 0.34), v3(0.24, 1.10, 0.44), v3(0.20, 0.90, 0.40)], 0.042, 0.030, 8, pale);
    b.mat(MAT_RESIN);
    for y in [0.86f32, 1.06, 1.24] {
        conduit(&mut b, &[v3(0.22, y - 0.05, 0.30), v3(0.50, y + 0.04, 0.44), v3(0.86, y - 0.02, 0.30)], 0.040, 0.030, 7, 7);
    }
    b.finish_grounded()
}

/// 41: ground-hugging resin roots radiating ~3 m.
pub fn hive_tendrils() -> MeshData {
    let mut b = MeshBuilder::new(MAT_RESIN);
    for k in 0..7 {
        let h = |i: i32| hash2(k, i + 100);
        let mut a = (k as f32 + h(0) * 0.7) / 7.0 * TAU;
        let len = 1.6 + h(1) * 1.5;
        let mut p = v3(a.cos() * 0.15, 0.03, a.sin() * 0.15);
        let mut path = vec![p];
        for i in 0..5 {
            a += (h(10 + i) - 0.5) * 1.1;
            p += v3(a.cos(), 0.0, a.sin()) * (len / 5.0);
            p.y = 0.05 * (i as f32 * 2.1 + h(3) * 6.0).sin() + 0.02 - i as f32 * 0.012;
            path.push(p);
        }
        conduit(&mut b, &path, 0.105 + h(4) * 0.04, 0.012, 8, 12);
    }
    let m = b.mark();
    b.blob(v3(0.0, -0.02, 0.0), v3(0.55, 0.17, 0.50), 2.2, Quat::IDENTITY, 14, RESIN_LO);
    b.sculpt(m, |p, n| p + n * (fbm3(p * 4.0, 3) - 0.5) * 0.22);
    b.finish_grounded()
}
