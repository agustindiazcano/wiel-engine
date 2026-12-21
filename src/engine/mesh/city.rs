//! NEON SQUARE (city) and BLACKSTORM (machine war) static meshes.
//! Vehicles and signs face +Z with their base on y = 0.
use super::*;
use glam::vec3 as v;

/// City street layout shared with `world.rs`: avenue along Z, cross street along X.
pub const AVE_HALF: f32 = 9.0;
pub const STREET_HALF: f32 = 7.0;
pub const SIDEWALK: f32 = 4.0;
pub const CURB_H: f32 = 0.15;
/// Pedestrian plaza island on the avenue, north of the crossing (x half-width, z range).
pub const PLAZA_HALF_X: f32 = 4.6;
pub const PLAZA_Z: (f32, f32) = (12.5, 36.0);

const ASPHALT: [f32; 3] = [0.060, 0.062, 0.068];
const CONCRETE: [f32; 3] = [0.25, 0.245, 0.23];
const PAINT_W: [f32; 3] = [0.70, 0.70, 0.66];
const PAINT_Y: [f32; 3] = [0.75, 0.52, 0.05];

/// Flat 140 m city ground: asphalt, raised sidewalk blocks, plaza island, lane paint, crosswalks.
pub(super) fn terrain_city() -> MeshData {
    let mut b = MeshBuilder::new();
    let half = 70.0_f32;
    // Asphalt base with low-frequency wear so the street does not read as a flat colour.
    let n = 28;
    let step = 2.0 * half / n as f32;
    for i in 0..n {
        for j in 0..n {
            let x0 = -half + i as f32 * step;
            let z0 = -half + j as f32 * step;
            let c = |x: f32, z: f32| {
                let h = hash2((x * 0.5) as i32, (z * 0.5) as i32);
                let stain = ((x * 0.11).sin() * (z * 0.09).cos() * 0.5 + 0.5) * 0.35;
                mul_rgb(ASPHALT, 0.85 + h * 0.3 + stain)
            };
            let (x1, z1) = (x0 + step, z0 + step);
            b.quad_flat_vc(
                v(x0, 0., z0),
                v(x0, 0., z1),
                v(x1, 0., z1),
                v(x1, 0., z0),
                c(x0, z0),
                c(x0, z1),
                c(x1, z1),
                c(x1, z0),
                Vec3::Y,
            );
        }
    }
    // Raised sidewalk / lot slabs in the four quadrants.
    let inner_x = AVE_HALF;
    let inner_z = STREET_HALF;
    for sx in [-1.0_f32, 1.0] {
        for sz in [-1.0_f32, 1.0] {
            let cx = sx * (inner_x + half) * 0.5;
            let cz = sz * (inner_z + half) * 0.5;
            b.add_box_ao(v(cx, CURB_H * 0.5, cz), v(half - inner_x, CURB_H, half - inner_z), CONCRETE, 1.0, 0.6);
            // Paving joints along the sidewalk band.
            let mut d = 1.0;
            while d < 60.0 {
                let x = sx * (inner_x + 0.02);
                let z = sz * (inner_z + d);
                b.quad_flat(v(x, CURB_H + 0.004, z - 0.03), v(x + sx * SIDEWALK, CURB_H + 0.004, z - 0.03), v(x + sx * SIDEWALK, CURB_H + 0.004, z + 0.03), v(x, CURB_H + 0.004, z + 0.03), mul_rgb(CONCRETE, 0.7), Vec3::Y);
                let z2 = sz * (inner_z + 0.02);
                let x2 = sx * (inner_x + d);
                b.quad_flat(v(x2 - 0.03, CURB_H + 0.004, z2), v(x2 + 0.03, CURB_H + 0.004, z2), v(x2 + 0.03, CURB_H + 0.004, z2 + sz * SIDEWALK), v(x2 - 0.03, CURB_H + 0.004, z2 + sz * SIDEWALK), mul_rgb(CONCRETE, 0.7), Vec3::Y);
                d += 2.0;
            }
        }
    }
    // Plaza island (pedestrian zone) with a warm paving tone.
    let (pz0, pz1) = PLAZA_Z;
    b.add_box_ao(v(0., CURB_H * 0.5, (pz0 + pz1) * 0.5), v(PLAZA_HALF_X * 2.0, CURB_H, pz1 - pz0), [0.30, 0.25, 0.22], 1.0, 0.6);
    let y = 0.006;
    let flat = |b: &mut MeshBuilder, x0: f32, z0: f32, x1: f32, z1: f32, c: [f32; 3], y: f32| {
        b.quad_flat(v(x0, y, z0), v(x0, y, z1), v(x1, y, z1), v(x1, y, z0), c, Vec3::Y);
    };
    // Avenue: double yellow centre line (south of the plaza) and dashed lane lines.
    for s in [-1.0_f32, 1.0] {
        let z_from = if s > 0.0 { pz1 } else { inner_z + SIDEWALK };
        let (a, c) = if s > 0.0 { (z_from, half) } else { (-half, -z_from) };
        flat(&mut b, -0.22, a, -0.08, c, PAINT_Y, y);
        flat(&mut b, 0.08, a, 0.22, c, PAINT_Y, y);
        let mut z = -half;
        while z < half {
            if z.abs() > inner_z + SIDEWALK {
                for x in [-4.8_f32, 4.8] {
                    flat(&mut b, x - 0.08, z, x + 0.08, z + 2.6, PAINT_W, y);
                }
            }
            z += 6.0;
        }
        let mut x = -half;
        while x < half {
            if x.abs() > inner_x + SIDEWALK {
                flat(&mut b, x, -0.22, x + 2.6, -0.08, PAINT_W, y);
                flat(&mut b, x, 0.08, x + 2.6, 0.22, PAINT_W, y);
            }
            x += 6.0;
        }
    }
    // Zebra crosswalks on all four approaches.
    for s in [-1.0_f32, 1.0] {
        let mut x = -AVE_HALF + 0.6;
        while x < AVE_HALF - 0.5 {
            let z0 = s * (inner_z + 0.8);
            let z1 = s * (inner_z + 3.4);
            flat(&mut b, x, z0.min(z1), x + 0.55, z0.max(z1), PAINT_W, y + 0.001);
            x += 1.1;
        }
        let mut z = -STREET_HALF + 0.6;
        while z < STREET_HALF - 0.5 {
            let x0 = s * (inner_x + 0.8);
            let x1 = s * (inner_x + 3.4);
            flat(&mut b, x0.min(x1), z, x0.max(x1), z + 0.55, PAINT_W, y + 0.001);
            z += 1.1;
        }
        // Stop lines
        flat(&mut b, -AVE_HALF + 0.4, s * (inner_z + 3.9) - 0.2, AVE_HALF - 0.4, s * (inner_z + 3.9) + 0.2, PAINT_W, y);
    }
    b.finish()
}

/// Facade tower with window grid. `lit` is the fraction of glowing windows.
fn tower(w: f32, d: f32, h: f32, floor_h: f32, bay: f32, lit: f32, seed: i32) -> MeshData {
    let mut b = MeshBuilder::new();
    let wall = [0.56, 0.55, 0.53];
    let frame = [0.08, 0.085, 0.09];
    b.add_box_ao(v(0., h * 0.5, 0.), v(w, h, d), wall, 1.0, 0.55);
    // Ground-floor storefront band (glowing) and a cornice on top.
    let warm = [0.85, 0.62, 0.38];
    for (axis, len, depth) in [(0, w, d), (1, d, w)] {
        for s in [-1.0_f32, 1.0] {
            let nrm = if axis == 0 { v(0., 0., s) } else { v(s, 0., 0.) };
            let off = depth * 0.5 + 0.03;
            let at = |u: f32, y: f32| if axis == 0 { v(u, y, s * off) } else { v(s * off, y, u) };
            b.set_glow(true);
            b.quad_flat(at(-len * 0.45, 0.35), at(len * 0.45, 0.35), at(len * 0.45, 2.6), at(-len * 0.45, 2.6), warm, nrm);
            b.set_glow(false);
            b.quad_flat(at(-len * 0.5, 2.6), at(len * 0.5, 2.6), at(len * 0.5, 3.3), at(-len * 0.5, 3.3), frame, nrm);
            let cols = (len / bay).floor().max(1.0) as i32;
            let rows = ((h - 4.0) / floor_h).floor().max(1.0) as i32;
            let cw = len / cols as f32;
            for r in 0..rows {
                let y0 = 3.8 + r as f32 * floor_h;
                for c in 0..cols {
                    let u0 = -len * 0.5 + c as f32 * cw + cw * 0.18;
                    let u1 = u0 + cw * 0.64;
                    let hsh = hash2(c + seed * 31 + axis * 7 + (s as i32) * 3, r + seed * 17);
                    let on = hsh < lit;
                    let col = if on {
                        if hsh < lit * 0.35 { [0.36, 0.46, 0.62] } else { [0.62, 0.46, 0.26] }
                    } else {
                        [0.03, 0.04, 0.05]
                    };
                    b.set_glow(on);
                    b.quad_flat(at(u0, y0), at(u1, y0), at(u1, y0 + floor_h * 0.58), at(u0, y0 + floor_h * 0.58), col, nrm);
                    b.set_glow(false);
                }
            }
        }
    }
    b.add_box_ao(v(0., h + 0.3, 0.), v(w + 0.4, 0.6, d + 0.4), frame, 1.0, 0.8);
    // Rooftop water tank and antenna mast with a red aviation beacon.
    b.add_frustum((w * 0.22, -d * 0.18), h + 0.6, h + 3.2, 1.2, 1.2, 8, 0., [0.22, 0.17, 0.12], [0.26, 0.20, 0.14], false, true);
    b.add_frustum((w * 0.22, -d * 0.18), h + 3.2, h + 4.2, 1.25, 0.0, 8, 0., [0.18, 0.15, 0.12], [0.18, 0.15, 0.12], false, false);
    b.add_tapered_segment(v(-w * 0.25, h + 0.6, d * 0.2), v(-w * 0.25, h + 9.0, d * 0.2), 0.12, 0.04, 5, frame, frame, false, false);
    b.glow_box_pub(v(-w * 0.25, h + 9.1, d * 0.2), Vec3::splat(0.3), [1.0, 0.05, 0.03]);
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

pub(super) fn tower_tall() -> MeshData {
    tower(16.0, 16.0, 54.0, 3.4, 2.0, 0.30, 1)
}

pub(super) fn tower_block() -> MeshData {
    tower(14.0, 12.0, 26.0, 3.3, 2.3, 0.38, 2)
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

pub(super) fn terrain_waste() -> MeshData {
    build_terrain_palette([
        srgb(0.25, 0.235, 0.215),
        srgb(0.33, 0.30, 0.26),
        srgb(0.20, 0.18, 0.16),
        srgb(0.09, 0.085, 0.08),
        srgb(0.29, 0.27, 0.24),
    ])
}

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
