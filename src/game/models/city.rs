//! NEON SQUARE (city) and BLACKSTORM (machine war) static meshes.
//! Vehicles and signs face +Z with their base on y = 0.
use crate::engine::mesh::flat::*;
use glam::vec3 as v;

/// City street layout shared with `world/city.rs`. Three avenues run along Z and three streets along
/// X; the middle ones are the wide ones. Blocks fill the space between them.
pub const AVE_HALF: f32 = 13.0;
pub const STREET_HALF: f32 = 11.0;
/// Center lines and half width of the outer avenues and streets.
pub const SIDE_AVE: f32 = 58.0;
pub const SIDE_STREET: f32 = 52.0;
pub const SIDE_HALF: f32 = 8.0;
pub const SIDEWALK: f32 = 4.5;
pub const CURB_H: f32 = 0.15;
/// Half side of the ground.
pub const CITY_HALF: f32 = 136.0;

/// Curb to curb spans of the blocks along X and along Z, on the positive side.
pub const BLOCKS_X: [(f32, f32); 2] = [(AVE_HALF, SIDE_AVE - SIDE_HALF), (SIDE_AVE + SIDE_HALF, CITY_HALF)];
pub const BLOCKS_Z: [(f32, f32); 2] = [(STREET_HALF, SIDE_STREET - SIDE_HALF), (SIDE_STREET + SIDE_HALF, CITY_HALF)];

/// Whether a point is on a raised block (sidewalk or lot) instead of on the asphalt.
pub fn on_block(x: f32, z: f32) -> bool {
    let within = |spans: &[(f32, f32); 2], v: f32| spans.iter().any(|s| v > s.0 && v < s.1);
    within(&BLOCKS_X, x.abs()) && within(&BLOCKS_Z, z.abs())
}

const ASPHALT: [f32; 3] = [0.060, 0.062, 0.068];
const CONCRETE: [f32; 3] = [0.25, 0.245, 0.23];
const PAINT_W: [f32; 3] = [0.70, 0.70, 0.66];
const PAINT_Y: [f32; 3] = [0.75, 0.52, 0.05];

/// City ground: asphalt, raised blocks, lane paint, crosswalks and stop lines.
pub(super) fn terrain_city() -> MeshData {
    let mut b = MeshBuilder::new();
    let half = CITY_HALF;
    // Asphalt base with low-frequency wear so the street does not read as a flat colour.
    let n = 46;
    let step = 2.0 * half / n as f32;
    let wear = |x: f32, z: f32| {
        let h = hash2((x * 0.5) as i32, (z * 0.5) as i32);
        let stain = ((x * 0.11).sin() * (z * 0.09).cos() * 0.5 + 0.5) * 0.35;
        mul_rgb(ASPHALT, 0.85 + h * 0.3 + stain)
    };
    for i in 0..n {
        for j in 0..n {
            let (x0, z0) = (-half + i as f32 * step, -half + j as f32 * step);
            let (x1, z1) = (x0 + step, z0 + step);
            // Nothing to see under the lots.
            if on_block(x0, z0) && on_block(x1, z1) && on_block(x0, z1) && on_block(x1, z0) {
                continue;
            }
            b.quad_flat_vc(v(x0, 0., z0), v(x0, 0., z1), v(x1, 0., z1), v(x1, 0., z0), wear(x0, z0), wear(x0, z1), wear(x1, z1), wear(x1, z0), Vec3::Y);
        }
    }
    // Raised blocks with paving joints along the sidewalks
    let joint = mul_rgb(CONCRETE, 0.7);
    let y = CURB_H + 0.004;
    let mut flat = |x0: f32, z0: f32, x1: f32, z1: f32, y: f32, c: [f32; 3]| {
        let (x0, x1, z0, z1) = (x0.min(x1), x0.max(x1), z0.min(z1), z0.max(z1));
        b.quad_flat(v(x0, y, z0), v(x0, y, z1), v(x1, y, z1), v(x1, y, z0), c, Vec3::Y);
    };
    for sx in [-1.0_f32, 1.0] {
        for sz in [-1.0_f32, 1.0] {
            for (bx, (x0, x1)) in BLOCKS_X.into_iter().enumerate() {
                for (bz, (z0, z1)) in BLOCKS_Z.into_iter().enumerate() {
                    let mut d = 1.5;
                    while d < (z1 - z0).min(44.0) {
                        flat(sx * x0, sz * (z0 + d) - 0.03, sx * (x0 + SIDEWALK), sz * (z0 + d) + 0.03, y, joint);
                        if bx == 0 {
                            flat(sx * x1, sz * (z0 + d) - 0.03, sx * (x1 - SIDEWALK), sz * (z0 + d) + 0.03, y, joint);
                        }
                        d += 3.0;
                    }
                    let mut d = 1.5;
                    while d < (x1 - x0).min(44.0) {
                        flat(sx * (x0 + d) - 0.03, sz * z0, sx * (x0 + d) + 0.03, sz * (z0 + SIDEWALK), y, joint);
                        if bz == 0 {
                            flat(sx * (x0 + d) - 0.03, sz * z1, sx * (x0 + d) + 0.03, sz * (z1 - SIDEWALK), y, joint);
                        }
                        d += 3.0;
                    }
                }
            }
        }
    }
    // Lane paint. `cuts` are the crossings of a road, where the lines stop.
    let y = 0.008;
    let clear = |t: f32, cuts: &[(f32, f32)]| cuts.iter().all(|c| (t - c.0).abs() > c.1 + 5.2);
    for (axis, center, width, cuts) in [
        (0, 0.0, AVE_HALF, [(0.0, STREET_HALF), (-SIDE_STREET, SIDE_HALF), (SIDE_STREET, SIDE_HALF)]),
        (0, -SIDE_AVE, SIDE_HALF, [(0.0, STREET_HALF), (-SIDE_STREET, SIDE_HALF), (SIDE_STREET, SIDE_HALF)]),
        (0, SIDE_AVE, SIDE_HALF, [(0.0, STREET_HALF), (-SIDE_STREET, SIDE_HALF), (SIDE_STREET, SIDE_HALF)]),
        (1, 0.0, STREET_HALF, [(0.0, AVE_HALF), (-SIDE_AVE, SIDE_HALF), (SIDE_AVE, SIDE_HALF)]),
        (1, -SIDE_STREET, SIDE_HALF, [(0.0, AVE_HALF), (-SIDE_AVE, SIDE_HALF), (SIDE_AVE, SIDE_HALF)]),
        (1, SIDE_STREET, SIDE_HALF, [(0.0, AVE_HALF), (-SIDE_AVE, SIDE_HALF), (SIDE_AVE, SIDE_HALF)]),
    ] {
        // `u` runs along the road and `w` across it.
        let mut mark = |u0: f32, w0: f32, u1: f32, w1: f32, c: [f32; 3], y: f32| {
            if axis == 0 { flat(center + w0, u0, center + w1, u1, y, c) } else { flat(u0, center + w0, u1, center + w1, y, c) }
        };
        let mut u = -half;
        while u < half {
            if clear(u, &cuts) && clear(u + 3.4, &cuts) {
                mark(u, -0.26, u + 3.4, -0.10, PAINT_Y, y);
                mark(u, 0.10, u + 3.4, 0.26, PAINT_Y, y);
                if (u / 3.4) as i32 % 2 == 0 {
                    let lanes: &[f32] = if width > 10.0 { &[4.3, 8.6] } else { &[4.0] };
                    for w in lanes {
                        mark(u, w - 0.09, u + 3.0, w + 0.09, PAINT_W, y);
                        mark(u, -w - 0.09, u + 3.0, -w + 0.09, PAINT_W, y);
                    }
                }
            }
            u += 3.4;
        }
        for (c, h) in cuts {
            for s in [-1.0_f32, 1.0] {
                let mut w = -width + 0.7;
                while w < width - 0.7 {
                    mark(c + s * (h + 0.7), w, c + s * (h + 4.0), w + 0.65, PAINT_W, y + 0.002);
                    w += 1.3;
                }
                let lane = if s > 0.0 { (0.3, width - 0.4) } else { (-width + 0.4, -0.3) };
                mark(c + s * (h + 4.6), lane.0, c + s * (h + 5.0), lane.1, PAINT_W, y);
            }
        }
    }
    for sx in [-1.0_f32, 1.0] {
        for sz in [-1.0_f32, 1.0] {
            for (x0, x1) in BLOCKS_X {
                for (z0, z1) in BLOCKS_Z {
                    b.add_box_ao(v(sx * (x0 + x1) * 0.5, CURB_H * 0.5, sz * (z0 + z1) * 0.5), v(x1 - x0, CURB_H, z1 - z0), CONCRETE, 1.0, 0.6);
                }
            }
        }
    }
    b.finish()
}

/// Footprints (x, height, z) of the towers, to fit them to a lot.
pub const TOWER_TALL: Vec3 = Vec3::new(26.0, 104.0, 24.0);
pub const TOWER_BLOCK: Vec3 = Vec3::new(26.0, 38.0, 24.0);
pub const TOWER_GLASS: Vec3 = Vec3::new(24.0, 78.0, 24.0);

const WALL: [f32; 3] = [0.56, 0.55, 0.53];
const FRAME: [f32; 3] = [0.08, 0.085, 0.09];

/// Runs `f(at, normal, length)` for the four sides of a box; `at(u, y)` is a point on the side.
fn sides(w: f32, d: f32, gap: f32, mut f: impl FnMut(&dyn Fn(f32, f32) -> Vec3, Vec3, f32, i32)) {
    for (axis, len, depth) in [(0, w, d), (1, d, w)] {
        for s in [-1.0_f32, 1.0] {
            let off = s * (depth * 0.5 + gap);
            let at = move |u: f32, y: f32| if axis == 0 { v(u, y, off) } else { v(off, y, u) };
            f(&at, if axis == 0 { v(0., 0., s) } else { v(s, 0., 0.) }, len, axis * 2 + (s > 0.0) as i32);
        }
    }
}

/// One tier of a masonry tower: wall, piers between the bays, window grid and cornice.
fn tier(b: &mut MeshBuilder, w: f32, d: f32, y0: f32, y1: f32, floor_h: f32, bay: f32, lit: f32, seed: i32) {
    b.add_box_ao(v(0., (y0 + y1) * 0.5, 0.), v(w, y1 - y0, d), WALL, 1.0, 0.6);
    let rows = ((y1 - y0 - 1.2) / floor_h).floor().max(1.0) as i32;
    sides(w, d, 0.03, |at, n, len, side| {
        let cols = (len / bay).floor().max(1.0) as i32;
        let cw = len / cols as f32;
        for c in 0..=cols {
            // Piers give the facade relief and break the light.
            let u = -len * 0.5 + c as f32 * cw;
            let p = at(u.clamp(-len * 0.5 + 0.25, len * 0.5 - 0.25), (y0 + y1) * 0.5) + n * 0.1;
            let size = n.abs() * 0.34 + Vec3::Y * (y1 - y0) + (Vec3::ONE - n.abs() - Vec3::Y) * 0.5;
            b.add_box_ao(p, size, mul_rgb(WALL, 0.92), 1.0, 0.7);
        }
        for r in 0..rows {
            let y = y0 + 0.9 + r as f32 * floor_h;
            for c in 0..cols {
                let u0 = -len * 0.5 + c as f32 * cw + cw * 0.17;
                let u1 = u0 + cw * 0.66;
                let h = hash2(c + seed * 31 + side * 7, r + seed * 17 + side);
                let on = h < lit;
                let col = if !on { [0.03, 0.04, 0.05] } else if h < lit * 0.35 { [0.36, 0.46, 0.62] } else { [0.62, 0.46, 0.26] };
                b.set_glow(on);
                b.quad_flat(at(u0, y), at(u1, y), at(u1, y + floor_h * 0.6), at(u0, y + floor_h * 0.6), col, n);
                b.set_glow(false);
            }
        }
    });
    b.add_box_ao(v(0., y1 + 0.25, 0.), v(w + 0.9, 0.6, d + 0.9), FRAME, 1.0, 0.8);
}

/// Double-height ground floor: lit shop windows between columns and a canopy band.
fn storefront(b: &mut MeshBuilder, w: f32, d: f32, h: f32) {
    b.add_box_ao(v(0., h * 0.5, 0.), v(w - 0.6, h, d - 0.6), FRAME, 1.0, 0.7);
    sides(w, d, -0.25, |at, n, len, side| {
        let shops = (len / 6.0).round().max(1.0) as i32;
        let sw = len / shops as f32;
        for k in 0..shops {
            let u = -len * 0.5 + k as f32 * sw;
            let warm = match hash2(k + side * 5, side) {
                x if x < 0.35 => [0.55, 0.70, 0.90],
                x if x < 0.5 => [0.90, 0.40, 0.50],
                _ => [0.90, 0.66, 0.40],
            };
            b.set_glow(true);
            b.quad_flat(at(u + 0.7, 0.5), at(u + sw - 0.7, 0.5), at(u + sw - 0.7, h - 1.1), at(u + 0.7, h - 1.1), warm, n);
            b.set_glow(false);
            b.add_box_ao(at(u + 0.3, h * 0.5) + n * 0.12, Vec3::new(0.7, h, 0.7), mul_rgb(WALL, 0.8), 1.0, 0.7);
        }
        b.add_box(at(0.0, h - 0.5) + n * 0.55, n.abs() * 1.5 + Vec3::Y * 0.35 + (Vec3::ONE - n.abs() - Vec3::Y) * (len - 1.0), FRAME);
    });
}

fn roof_gear(b: &mut MeshBuilder, w: f32, d: f32, h: f32) {
    b.add_box_ao(v(-w * 0.18, h + 1.6, d * 0.12), v(w * 0.34, 2.8, d * 0.3), mul_rgb(WALL, 0.6), 1.0, 0.7);
    for k in 0..3 {
        b.add_box_ao(v(w * 0.16, h + 1.0, d * (-0.3 + 0.2 * k as f32)), v(2.6, 1.6, 1.8), [0.30, 0.31, 0.32], 1.1, 0.6);
    }
}

fn beacon_mast(b: &mut MeshBuilder, x: f32, z: f32, y0: f32, y1: f32) {
    b.add_tapered_segment(v(x, y0, z), v(x, y1, z), 0.32, 0.07, 6, FRAME, FRAME, false, false);
    b.glow_box_pub(v(x, y1 + 0.2, z), Vec3::splat(0.5), [1.0, 0.05, 0.03]);
}

/// Stepped skyscraper, 104 m to the crown.
pub(super) fn tower_tall() -> MeshData {
    let mut b = MeshBuilder::new();
    let Vec3 { x: w, z: d, .. } = TOWER_TALL;
    storefront(&mut b, w, d, 6.0);
    tier(&mut b, w, d, 6.0, 56.0, 4.0, 2.9, 0.30, 1);
    tier(&mut b, w - 6.0, d - 6.0, 56.5, 84.0, 4.0, 2.9, 0.34, 5);
    tier(&mut b, w - 13.0, d - 12.0, 84.5, 98.0, 4.0, 2.6, 0.40, 9);
    b.set_glow(true);
    b.add_box(v(0., 100.0, 0.), v(w - 15.0, 2.2, d - 14.0), [0.70, 0.42, 0.18]);
    b.set_glow(false);
    b.add_tapered_box((0., 0.), 101.0, 104.0, w - 14.0, d - 13.0, 3.0, 3.0, FRAME, FRAME);
    beacon_mast(&mut b, 0.0, 0.0, 104.0, 122.0);
    b.finish()
}

/// Broad masonry block with a water tank and a setback on the roof.
pub(super) fn tower_block() -> MeshData {
    let mut b = MeshBuilder::new();
    let Vec3 { x: w, z: d, .. } = TOWER_BLOCK;
    storefront(&mut b, w, d, 5.4);
    tier(&mut b, w, d, 5.4, 32.0, 3.7, 2.6, 0.38, 2);
    tier(&mut b, w - 8.0, d - 8.0, 32.5, 38.0, 3.7, 2.6, 0.45, 3);
    b.add_frustum((w * 0.40, -d * 0.38), 33.0, 35.2, 0.2, 0.2, 4, 0., FRAME, FRAME, false, false);
    b.add_frustum((w * 0.40, -d * 0.38), 35.2, 38.6, 1.7, 1.7, 10, 0., [0.22, 0.17, 0.12], [0.26, 0.20, 0.14], true, true);
    b.add_frustum((w * 0.40, -d * 0.38), 38.6, 40.0, 1.8, 0.0, 10, 0., [0.18, 0.15, 0.12], [0.18, 0.15, 0.12], false, false);
    beacon_mast(&mut b, -w * 0.25, 0.0, 38.0, 47.0);
    b.finish()
}

/// Curtain-wall tower: glass bands lit floor by floor, corner fins and an inclined top.
pub(super) fn tower_glass() -> MeshData {
    let mut b = MeshBuilder::new();
    let Vec3 { x: w, y: h, z: d } = TOWER_GLASS;
    storefront(&mut b, w, d, 7.0);
    let skin = [0.05, 0.075, 0.10];
    b.add_box_ao(v(0., (h + 7.0) * 0.5, 0.), v(w, h - 7.0, d), skin, 1.0, 0.8);
    let rows = ((h - 9.0) / 4.0) as i32;
    sides(w, d, 0.04, |at, n, len, side| {
        for r in 0..rows {
            let y = 8.0 + r as f32 * 4.0;
            // Offices: whole stretches of a floor are lit together.
            let parts = 6;
            for c in 0..parts {
                let hsh = hash2(c / 2 + side * 13, r * 3 + side);
                let (u0, u1) = (-len * 0.5 + 0.5 + c as f32 * (len - 1.0) / parts as f32, -len * 0.5 + 0.3 + (c + 1) as f32 * (len - 1.0) / parts as f32);
                let on = hsh < 0.42;
                let col = if on { lerp_rgb([0.34, 0.50, 0.62], [0.60, 0.58, 0.48], hash2(r, side)) } else { [0.045, 0.08, 0.11] };
                b.set_glow(on);
                b.quad_flat(at(u0, y), at(u1, y), at(u1, y + 2.7), at(u0, y + 2.7), col, n);
                b.set_glow(false);
            }
        }
        for u in [-0.5_f32, -0.167, 0.167, 0.5] {
            b.add_box(at(u * len, (h + 7.0) * 0.5) + n * 0.12, n.abs() * 0.5 + Vec3::Y * (h - 7.0) + (Vec3::ONE - n.abs() - Vec3::Y) * 0.35, [0.30, 0.32, 0.34]);
        }
    });
    b.set_glow(true);
    b.add_box(v(0., h + 0.3, 0.), v(w + 0.3, 0.6, d + 0.3), [0.25, 0.65, 0.95]);
    b.set_glow(false);
    b.add_tapered_box((0., 0.), h + 0.6, h + 8.0, w - 2.0, d - 2.0, w - 14.0, d - 4.0, skin, [0.09, 0.12, 0.15]);
    roof_gear(&mut b, 6.0, 12.0, h + 8.0);
    beacon_mast(&mut b, 0.0, -4.0, h + 8.0, h + 22.0);
    b.finish()
}

impl MeshBuilder {
    fn glow_box_pub(&mut self, center: Vec3, size: Vec3, color: [f32; 3]) {
        self.set_glow(true);
        self.add_box_ao(center, size, color, 1.0, 1.0);
        self.set_glow(false);
    }

    fn glow_quad(&mut self, p: [Vec3; 4], color: [f32; 3], n: Vec3) {
        self.set_glow(true);
        self.quad_flat(p[0], p[1], p[2], p[3], color, n);
        self.set_glow(false);
    }
}

/// LED billboard face (x -0.5..0.5, y 0..1) facing +Z. Pattern: logo disc + text bars + border.
pub(super) fn billboard() -> MeshData {
    let mut b = MeshBuilder::new();
    b.add_box_ao(v(0., 0.5, -0.06), v(1.04, 1.04, 0.1), [0.05, 0.05, 0.06], 1.0, 0.8);
    let (nx, ny) = (24, 12);
    for i in 0..nx {
        for j in 0..ny {
            let u = (i as f32 + 0.5) / nx as f32;
            let w = (j as f32 + 0.5) / ny as f32;
            let disc = ((u - 0.22) * 2.0).powi(2) + (w - 0.55).powi(2) < 0.09;
            let bar = u > 0.45 && u < 0.93 && ((w > 0.62 && w < 0.78) || (w > 0.36 && w < 0.48 && u < 0.8));
            let border = i == 0 || j == 0 || i == nx - 1 || j == ny - 1;
            let base = 0.16 + hash2(i, j) * 0.08;
            let k = if disc || border { 1.0 } else if bar { 0.85 } else { base };
            let c = [k, k * 0.96, k * 0.92];
            let (x0, x1) = (u - 0.5 / nx as f32 - 0.5, u + 0.5 / nx as f32 - 0.5);
            let (y0, y1) = (w - 0.5 / ny as f32, w + 0.5 / ny as f32);
            b.glow_quad([v(x0, y0, 0.), v(x1, y0, 0.), v(x1, y1, 0.), v(x0, y1, 0.)], c, Vec3::Z);
        }
    }
    b.finish()
}

/// Tall vertical marquee sign (x -0.5..0.5, y 0..1) with stacked letter blocks and chaser bulbs.
pub(super) fn billboard_tall() -> MeshData {
    let mut b = MeshBuilder::new();
    b.add_box_ao(v(0., 0.5, -0.08), v(1.06, 1.02, 0.14), [0.05, 0.05, 0.06], 1.0, 0.8);
    for k in 0..6 {
        let y0 = 0.06 + k as f32 * 0.155;
        let c = [1.0, 0.96, 0.9];
        b.glow_quad([v(-0.34, y0, 0.), v(0.34, y0, 0.), v(0.34, y0 + 0.12, 0.), v(-0.34, y0 + 0.12, 0.)], c, Vec3::Z);
        b.quad_flat(v(-0.18, y0 + 0.03, 0.005), v(0.18, y0 + 0.03, 0.005), v(0.18, y0 + 0.09, 0.005), v(-0.18, y0 + 0.09, 0.005), [0.02, 0.02, 0.02], Vec3::Z);
    }
    for k in 0..20 {
        let y = 0.03 + k as f32 * 0.049;
        for x in [-0.45_f32, 0.45] {
            let on = (k % 2 == 0) as i32 as f32;
            b.glow_box_pub(v(x, y, 0.02), v(0.04, 0.03, 0.02), [0.5 + 0.5 * on, 0.45 + 0.4 * on, 0.3]);
        }
    }
    b.finish()
}

#[derive(Clone, Copy, PartialEq)]
enum Livery {
    Civilian,
    Taxi,
    Police,
}

/// Sedan: 1.85 m wide, 4.5 m long. Body paint is white so the instance tint sets the colour
/// (police livery bakes black/white panels and uses a white tint).
fn sedan(livery: Livery) -> MeshData {
    let mut b = MeshBuilder::new();
    let paint = if livery == Livery::Police { [0.03, 0.03, 0.035] } else { [0.85, 0.85, 0.85] };
    let glass = [0.03, 0.045, 0.06];
    let rubber = [0.02, 0.02, 0.022];
    let trim = [0.12, 0.12, 0.13];
    b.add_box_ao(v(0., 0.62, 0.), v(1.82, 0.62, 4.5), paint, 1.08, 0.6);
    if livery == Livery::Police {
        b.add_box_ao(v(0., 0.66, 0.2), v(1.845, 0.42, 2.2), [0.82, 0.82, 0.82], 1.0, 0.8);
        b.add_box(v(0., 0.95, 2.1), v(1.6, 0.08, 0.3), [0.82, 0.82, 0.82]);
    }
    b.add_tapered_box((0., -0.2), 0.93, 1.42, 1.72, 2.4, 1.40, 1.75, paint, paint);
    // Windows (slightly inset glass bands on the cabin).
    b.add_tapered_box((0., -0.2), 1.02, 1.36, 1.745, 2.2, 1.425, 1.6, glass, glass);
    b.add_box(v(0., 0.40, 2.27), v(1.84, 0.2, 0.08), trim);
    b.add_box(v(0., 0.40, -2.27), v(1.84, 0.2, 0.08), trim);
    for (x, z) in [(-0.86_f32, 1.42_f32), (0.86, 1.42), (-0.86, -1.42), (0.86, -1.42)] {
        b.add_tapered_segment(v(x - 0.12, 0.36, z), v(x + 0.12, 0.36, z), 0.36, 0.36, 10, rubber, rubber, true, true);
        b.add_tapered_segment(v(x - 0.13, 0.36, z), v(x + 0.13, 0.36, z), 0.17, 0.17, 8, trim, trim, true, true);
    }
    for s in [-1.0_f32, 1.0] {
        b.glow_box_pub(v(s * 0.66, 0.74, 2.255), v(0.34, 0.12, 0.04), [1.0, 0.95, 0.80]);
        b.glow_box_pub(v(s * 0.70, 0.76, -2.255), v(0.30, 0.10, 0.04), [1.0, 0.04, 0.02]);
    }
    match livery {
        Livery::Taxi => {
            b.add_box(v(0., 1.47, -0.2), v(0.9, 0.06, 0.3), trim);
            b.glow_box_pub(v(0., 1.60, -0.2), v(0.8, 0.22, 0.24), [1.0, 0.85, 0.40]);
            // Checker band
            for k in 0..16 {
                let z = -2.0 + k as f32 * 0.26;
                let c = if k % 2 == 0 { [0.02, 0.02, 0.02] } else { [0.9, 0.9, 0.9] };
                for s in [-1.0_f32, 1.0] {
                    b.quad_flat(v(s * 0.915, 0.70, z), v(s * 0.915, 0.70, z + 0.26), v(s * 0.915, 0.80, z + 0.26), v(s * 0.915, 0.80, z), c, v(s, 0., 0.));
                }
            }
        }
        Livery::Police => {
            // Light bar housing; the flashing lamps are dynamic emissive boxes (see world.rs).
            b.add_box(v(0., 1.47, -0.15), v(1.30, 0.10, 0.34), trim);
            b.add_box(v(0., 0.36, 2.40), v(1.7, 0.3, 0.12), trim);
        }
        Livery::Civilian => {}
    }
    b.finish()
}

pub(super) fn sedan_civilian() -> MeshData {
    sedan(Livery::Civilian)
}
pub(super) fn sedan_taxi() -> MeshData {
    sedan(Livery::Taxi)
}
pub(super) fn sedan_police() -> MeshData {
    sedan(Livery::Police)
}

/// Box-body ambulance, 2.2 m wide, 6.2 m long.
pub(super) fn ambulance() -> MeshData {
    let mut b = MeshBuilder::new();
    let white = [0.86, 0.86, 0.84];
    let red = [0.62, 0.03, 0.03];
    let orange = [0.85, 0.30, 0.02];
    let glass = [0.03, 0.045, 0.06];
    let rubber = [0.02, 0.02, 0.022];
    let trim = [0.12, 0.12, 0.13];
    // Cab and box body
    b.add_box_ao(v(0., 0.95, 2.15), v(2.0, 1.1, 1.9), white, 1.05, 0.65);
    b.add_tapered_box((0., 2.05), 1.5, 2.15, 2.0, 1.6, 1.9, 1.3, white, white);
    b.add_box(v(0., 1.80, 2.86), v(1.85, 0.5, 0.06), glass);
    b.add_box_ao(v(0., 1.55, -0.85), v(2.2, 2.3, 4.2), white, 1.05, 0.7);
    for s in [-1.0_f32, 1.0] {
        b.add_box(v(s * 1.105, 1.10, -0.85), v(0.02, 0.22, 4.15), red);
        b.add_box(v(s * 1.105, 1.36, -0.85), v(0.02, 0.10, 4.15), orange);
        b.add_box(v(s * 1.01, 0.95, 2.15), v(0.02, 0.22, 1.85), red);
        // Side cross emblem
        b.add_box(v(s * 1.11, 2.05, -0.6), v(0.02, 0.55, 0.16), red);
        b.add_box(v(s * 1.11, 2.05, -0.6), v(0.02, 0.16, 0.55), red);
        b.add_box(v(s * 0.92, 1.80, 2.0), v(0.03, 0.45, 0.9), glass);
    }
    b.add_box(v(0., 1.4, -2.96), v(1.9, 1.9, 0.04), [0.75, 0.75, 0.72]);
    b.add_box(v(0., 1.4, -2.985), v(0.04, 1.9, 0.02), trim);
    for (x, z) in [(-0.95_f32, 2.25_f32), (0.95, 2.25), (-0.95, -1.9), (0.95, -1.9)] {
        b.add_tapered_segment(v(x - 0.14, 0.42, z), v(x + 0.14, 0.42, z), 0.42, 0.42, 10, rubber, rubber, true, true);
    }
    for s in [-1.0_f32, 1.0] {
        b.glow_box_pub(v(s * 0.72, 0.85, 3.10), v(0.32, 0.16, 0.04), [1.0, 0.95, 0.8]);
        b.glow_box_pub(v(s * 0.92, 0.75, -2.99), v(0.18, 0.30, 0.04), [1.0, 0.04, 0.02]);
    }
    b.add_box(v(0., 2.72, 2.0), v(1.6, 0.10, 0.3), trim);
    b.finish()
}

/// City bus, 3 m wide and 12.5 m long. The tint paints the body.
pub(super) fn bus() -> MeshData {
    let mut b = MeshBuilder::new();
    let (paint, glass, rubber, trim) = ([0.85, 0.85, 0.85], [0.03, 0.045, 0.06], [0.02, 0.02, 0.022], [0.10, 0.10, 0.11]);
    b.add_box_ao(v(0., 1.05, 0.), v(3.0, 1.3, 12.5), paint, 1.05, 0.65);
    b.add_box_ao(v(0., 2.30, 0.), v(2.9, 1.3, 12.3), glass, 1.0, 1.0);
    b.add_box_ao(v(0., 3.20, 0.), v(3.0, 0.55, 12.5), paint, 1.1, 0.9);
    b.add_box(v(0., 3.62, -2.0), v(1.9, 0.3, 3.2), trim);
    b.add_box(v(0., 0.45, 0.), v(3.04, 0.22, 12.55), trim);
    for s in [-1.0_f32, 1.0] {
        for k in 0..8 {
            b.add_box(v(s * 1.47, 2.3, -6.0 + k as f32 * 1.714), v(0.08, 1.35, 0.22), paint);
        }
        // Lit interior seen through the side windows
        for k in 0..7 {
            let z = -5.75 + k as f32 * 1.714;
            if hash2(k, s as i32) < 0.55 {
                b.glow_quad([v(s * 1.456, 1.85, z), v(s * 1.456, 1.85, z + 1.2), v(s * 1.456, 2.75, z + 1.2), v(s * 1.456, 2.75, z)], [0.55, 0.52, 0.40], v(s, 0., 0.));
            }
        }
        for z in [-3.9_f32, 3.9] {
            b.add_tapered_segment(v(s * 1.18, 0.52, z), v(s * 1.53, 0.52, z), 0.52, 0.52, 12, rubber, rubber, true, true);
            b.add_tapered_segment(v(s * 1.2, 0.52, z), v(s * 1.55, 0.52, z), 0.25, 0.25, 8, trim, trim, true, true);
        }
        b.glow_box_pub(v(s * 1.15, 0.85, 6.27), v(0.45, 0.22, 0.05), [1.0, 0.95, 0.80]);
        b.glow_box_pub(v(s * 1.25, 1.05, -6.27), v(0.25, 0.45, 0.05), [1.0, 0.04, 0.02]);
    }
    b.add_box(v(0., 2.25, 6.2), v(2.6, 1.5, 0.12), glass);
    b.glow_box_pub(v(0., 3.22, 6.27), v(1.9, 0.32, 0.05), [1.0, 0.55, 0.10]);
    b.finish()
}

/// Ladder fire engine, 2.9 m wide and 10.5 m long.
pub(super) fn fire_truck() -> MeshData {
    let mut b = MeshBuilder::new();
    let (red, white, glass) = ([0.60, 0.025, 0.02], [0.80, 0.80, 0.78], [0.03, 0.045, 0.06]);
    let (rubber, trim, steel) = ([0.02, 0.02, 0.022], [0.12, 0.12, 0.13], [0.45, 0.46, 0.48]);
    b.add_box_ao(v(0., 1.75, 3.9), v(2.9, 2.5, 2.7), red, 1.05, 0.65);
    b.add_box_ao(v(0., 1.55, -1.4), v(2.9, 2.1, 7.6), red, 1.05, 0.65);
    b.add_box(v(0., 2.35, 5.27), v(2.5, 1.0, 0.06), glass);
    b.add_box(v(0., 1.05, 5.30), v(2.92, 0.45, 0.12), white);
    b.add_box(v(0., 0.55, 0.), v(2.96, 0.24, 10.4), trim);
    for s in [-1.0_f32, 1.0] {
        b.add_box(v(s * 1.46, 1.35, -0.2), v(0.03, 0.26, 10.0), white);
        b.add_box(v(s * 1.46, 2.35, 3.9), v(0.03, 0.9, 1.7), glass);
        for k in 0..4 {
            b.add_box(v(s * 1.46, 1.95, -4.3 + k as f32 * 1.7), v(0.04, 0.8, 1.45), steel);
        }
        for z in [-3.7_f32, -2.4, 3.6] {
            b.add_tapered_segment(v(s * 1.10, 0.55, z), v(s * 1.48, 0.55, z), 0.55, 0.55, 12, rubber, rubber, true, true);
        }
        // Ladder rails
        b.add_box(v(s * 0.42, 3.15, -0.4), v(0.10, 0.22, 9.4), steel);
        b.glow_box_pub(v(s * 1.05, 1.05, 5.38), v(0.45, 0.25, 0.05), [1.0, 0.95, 0.80]);
        b.glow_box_pub(v(s * 1.15, 1.10, -5.22), v(0.30, 0.45, 0.05), [1.0, 0.04, 0.02]);
    }
    for k in 0..16 {
        b.add_box(v(0., 3.15, -4.9 + k as f32 * 0.6), v(0.84, 0.07, 0.07), steel);
    }
    b.add_frustum((0., -3.4), 2.6, 3.05, 0.9, 0.7, 10, 0., trim, trim, false, true);
    b.finish()
}

/// Street lamp: 7 m pole with an arm reaching +Z and a glowing head.
pub(super) fn street_lamp() -> MeshData {
    let mut b = MeshBuilder::new();
    let iron = [0.06, 0.065, 0.07];
    b.add_frustum((0., 0.), 0., 0.5, 0.20, 0.16, 8, 0., iron, iron, true, false);
    b.add_frustum((0., 0.), 0.5, 7.0, 0.09, 0.07, 8, 0., iron, iron, false, true);
    b.add_tapered_segment(v(0., 6.8, 0.), v(0., 7.2, 1.6), 0.06, 0.05, 6, iron, iron, false, false);
    b.add_box(v(0., 7.18, 1.9), v(0.4, 0.14, 0.8), iron);
    b.glow_box_pub(v(0., 7.08, 1.9), v(0.32, 0.06, 0.66), [1.0, 0.78, 0.45]);
    b.finish()
}

/// Traffic light: pole on the corner, mast arm over the road toward +Z with a 3-lamp head.
pub(super) fn traffic_light() -> MeshData {
    let mut b = MeshBuilder::new();
    let olive = [0.10, 0.11, 0.08];
    b.add_frustum((0., 0.), 0., 6.0, 0.14, 0.11, 8, 0., olive, olive, true, true);
    b.add_tapered_segment(v(0., 5.8, 0.), v(0., 5.8, 6.0), 0.08, 0.06, 6, olive, olive, false, true);
    b.add_box(v(0., 5.1, 5.2), v(0.42, 1.2, 0.34), [0.03, 0.03, 0.03]);
    for (k, c) in [[1.0_f32, 0.05, 0.02], [0.12, 0.08, 0.02], [0.02, 0.10, 0.06]].iter().enumerate() {
        let y = 5.48 - k as f32 * 0.38;
        b.glow_box_pub(v(0., y, 5.38), v(0.24, 0.24, 0.04), *c);
        b.glow_box_pub(v(0., y, 5.02), v(0.24, 0.24, 0.04), *c);
    }
    b.finish()
}

/// Red glass grandstand (9 m wide, 8 m deep, 3.2 m tall) rising toward +Z, risers glowing.
pub(super) fn city_stairs() -> MeshData {
    let mut b = MeshBuilder::new();
    let steps = 9;
    let (w, depth, h) = (9.0_f32, 8.0_f32, 3.2_f32);
    let tread = [0.06, 0.03, 0.035];
    for k in 0..steps {
        let z0 = -depth * 0.5 + k as f32 * depth / steps as f32;
        let y1 = (k + 1) as f32 * h / steps as f32;
        b.add_box_ao(v(0., y1 * 0.5, (z0 + depth * 0.5) * 0.5), v(w, y1, depth * 0.5 - z0), tread, 1.0, 0.8);
        b.glow_quad(
            [v(-w * 0.5, y1 - h / steps as f32, z0 - 0.01), v(w * 0.5, y1 - h / steps as f32, z0 - 0.01), v(w * 0.5, y1, z0 - 0.01), v(-w * 0.5, y1, z0 - 0.01)],
            [1.0, 0.10, 0.08],
            -Vec3::Z,
        );
    }
    // Glass side panels
    for s in [-1.0_f32, 1.0] {
        b.add_box(v(s * (w * 0.5 + 0.05), h * 0.55, 0.), v(0.1, h * 1.1, depth), [0.20, 0.03, 0.04]);
    }
    b.finish()
}

/// Police sawhorse barrier, 2.4 m wide.
pub(super) fn barrier() -> MeshData {
    let mut b = MeshBuilder::new();
    for s in [-1.0_f32, 1.0] {
        for f in [-1.0_f32, 1.0] {
            b.add_tapered_segment(v(s * 1.05, 1.0, 0.), v(s * 1.05, 0.0, f * 0.35), 0.04, 0.04, 4, [0.25, 0.2, 0.12], [0.2, 0.16, 0.1], false, false);
        }
    }
    for k in 0..8 {
        let x0 = -1.2 + k as f32 * 0.3;
        let c = if k % 2 == 0 { [0.85, 0.42, 0.04] } else { [0.85, 0.85, 0.82] };
        b.add_box(v(x0 + 0.15, 0.9, 0.), v(0.3, 0.22, 0.05), c);
        b.add_box(v(x0 + 0.15, 0.55, 0.), v(0.3, 0.16, 0.05), c);
    }
    b.finish()
}

// ---------------------------------------------------------------------------
// BLACKSTORM battlefield
// ---------------------------------------------------------------------------

/// Destroyed main battle tank: hull, tracks, tilted turret, drooping barrel (forward +Z).
pub(super) fn tank_wreck() -> MeshData {
    let mut b = MeshBuilder::new();
    let olive = srgb(0.30, 0.31, 0.24);
    let burnt = srgb(0.10, 0.09, 0.08);
    let track = [0.03, 0.03, 0.03];
    b.add_box_ao(v(0., 1.0, 0.), v(3.4, 0.9, 7.0), olive, 1.05, 0.6);
    b.add_tapered_box((0., 2.9), 0.55, 1.45, 3.4, 1.2, 3.2, 0.2, olive, burnt);
    for s in [-1.0_f32, 1.0] {
        b.add_box_ao(v(s * 1.75, 0.55, 0.), v(0.7, 1.1, 7.4), track, 1.0, 0.8);
        for k in 0..6 {
            let z = -2.9 + k as f32 * 1.16;
            b.add_tapered_segment(v(s * 1.42, 0.5, z), v(s * 2.12, 0.5, z), 0.42, 0.42, 8, burnt, burnt, true, true);
        }
    }
    let rot = Quat::from_rotation_y(0.6) * Quat::from_rotation_z(0.12);
    b.add_box_transformed(v(0.2, 1.85, -0.4), v(2.6, 0.75, 3.2), rot, mul_rgb(olive, 0.8), 1.1, 0.6);
    let muzzle = v(0.2, 1.9, -0.4) + rot * v(0., 0., 1.6);
    b.add_tapered_segment(muzzle, muzzle + rot * v(0., -0.9, 4.2), 0.16, 0.12, 8, burnt, burnt, true, true);
    b.add_box(v(0.6, 2.35, -1.0), v(0.7, 0.4, 0.7), burnt);
    b.finish()
}

/// Strategic bomber silhouette (forward +Z): long fuselage, swept wings, four engines.
pub(super) fn bomber() -> MeshData {
    let mut b = MeshBuilder::new();
    let grey = srgb(0.28, 0.30, 0.32);
    let dark = srgb(0.10, 0.10, 0.11);
    b.add_tapered_segment(v(0., 0., -14.0), v(0., 0., 10.0), 0.9, 1.25, 10, dark, grey, true, false);
    b.add_tapered_segment(v(0., 0., 10.0), v(0., -0.2, 15.0), 1.25, 0.15, 10, grey, dark, false, false);
    for s in [-1.0_f32, 1.0] {
        let root_f = v(s * 1.0, 0.0, 4.0);
        let root_b = v(s * 1.0, 0.0, -5.0);
        let tip_b = v(s * 19.0, -0.4, -10.0);
        let tip_f = v(s * 19.0, -0.4, -7.0);
        b.quad_flat(root_f, tip_f, tip_b, root_b, grey, Vec3::Y);
        b.quad_flat(root_f, root_b, tip_b, tip_f, dark, -Vec3::Y);
        for e in [5.5_f32, 11.0] {
            let p = root_f.lerp(tip_f, e / 19.0) + v(0., -0.7, 1.0);
            b.add_tapered_segment(p + v(0., 0., -2.2), p + v(0., 0., 1.4), 0.42, 0.5, 8, dark, grey, true, true);
            b.glow_box_pub(p + v(0., 0., -2.25), v(0.5, 0.5, 0.05), [1.0, 0.45, 0.12]);
        }
        b.quad_flat(v(0., 0.4, -12.0), v(s * 6.0, 0.6, -15.0), v(s * 6.0, 0.6, -13.6), v(0., 0.4, -9.5), grey, Vec3::Y);
    }
    b.quad_flat(v(0., 0.8, -10.0), v(0., 0.8, -14.0), v(0., 5.0, -15.2), v(0., 5.0, -13.4), grey, Vec3::X);
    b.quad_flat(v(0., 0.8, -10.0), v(0., 5.0, -13.4), v(0., 5.0, -15.2), v(0., 0.8, -14.0), grey, -Vec3::X);
    b.finish()
}

/// Machine-city spire: stacked black monoliths with glowing red seams (base y = 0, ~60 m tall).
pub(super) fn machine_spire() -> MeshData {
    let mut b = MeshBuilder::new();
    let black = srgb(0.06, 0.06, 0.07);
    let edge = srgb(0.14, 0.14, 0.16);
    let red = [1.0, 0.08, 0.03];
    let mut y = 0.0;
    let mut r = 9.0_f32;
    for k in 0..7 {
        let h = 6.0 + (k % 3) as f32 * 3.0;
        b.add_frustum((0., 0.), y, y + h, r, r * 0.86, 6, k as f32 * 0.4, black, edge, k == 0, true);
        b.set_glow(true);
        b.add_frustum((0., 0.), y + h * 0.92, y + h, r * 0.88, r * 0.865, 6, k as f32 * 0.4, red, red, false, false);
        b.set_glow(false);
        y += h;
        r *= 0.78;
    }
    b.add_tapered_segment(v(0., y, 0.), v(0., y + 14.0, 0.), r * 0.5, 0.05, 6, edge, black, false, false);
    for k in 0..3 {
        let a = k as f32 * std::f32::consts::TAU / 3.0;
        b.add_tapered_segment(v(a.cos() * 7.0, 0., a.sin() * 7.0), v(a.cos() * 2.0, 26.0, a.sin() * 2.0), 1.6, 0.4, 6, black, edge, false, false);
    }
    b.finish()
}

/// Lumpy cumulus puff (~2 m radius, unit-ish). Tinted per instance from ash grey to black.
pub(super) fn storm_cloud() -> MeshData {
    let mut b = MeshBuilder::new();
    for (c, r) in [
        (v(0., 0., 0.), v(1.6, 0.9, 1.4)),
        (v(1.2, 0.2, 0.3), v(1.1, 0.8, 1.0)),
        (v(-1.1, 0.25, -0.2), v(1.2, 0.85, 1.1)),
        (v(0.2, 0.55, -0.6), v(1.0, 0.8, 0.9)),
        (v(-0.3, 0.45, 0.8), v(0.9, 0.7, 0.8)),
    ] {
        b.ellipsoid(c, r, Quat::IDENTITY, 5, 8, |u| {
            let k = 0.55 + 0.45 * (u.y * 0.5 + 0.5);
            [k, k, k * 1.02]
        });
    }
    b.finish()
}
