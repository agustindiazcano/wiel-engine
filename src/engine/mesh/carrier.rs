//! Aircraft carrier, its aircraft and the sea. The bow points to +Z and the sea level is y = 0.
//! The layout constants also shape the ground (`terrain_height`) and the props of `world/carrier.rs`.

use glam::{Quat, Vec2, Vec3};

use super::builder::*;
use crate::engine::types::*;

pub const DECK_H: f32 = 9.0;
/// Walkable flight deck: the main one and the angled extension to port, as (x0, x1, z0, z1).
pub const DECK: [[f32; 4]; 2] = [[-17.0, 17.0, -84.0, 84.0], [8.0, 26.0, -52.0, 34.0]];
/// Footprint and height above the deck of the control tower.
pub const TOWER: [f32; 4] = [-16.0, -9.5, -12.0, 14.0];
pub const TOWER_H: f32 = 13.0;
/// Small island to land on: center and radius of its shore.
pub const ISLET: (Vec2, f32) = (Vec2::new(92.0, 58.0), 26.0);
pub const SEA_SIZE: f32 = 1800.0;

pub fn height(x: f32, z: f32) -> f32 {
    if DECK.iter().any(|d| x >= d[0] && x <= d[1] && z >= d[2] && z <= d[3]) {
        return DECK_H;
    }
    let r = Vec2::new(x, z).distance(ISLET.0) / ISLET.1;
    if r >= 1.0 {
        return 0.0;
    }
    let k = 1.0 - r * r;
    k * (2.2 + 0.7 * (x * 0.21).sin() * (z * 0.17).cos()) * smooth(0.0, 0.25, k)
}

/// Closest point to `p` where somebody on foot can stand, `margin` meters inside the edges.
pub fn footing(p: Vec2, margin: f32) -> Vec2 {
    let on_deck = DECK.map(|d| p.clamp(Vec2::new(d[0] + margin, d[2] + margin), Vec2::new(d[1] - margin, d[3] - margin)));
    let ashore = ISLET.0 + (p - ISLET.0).clamp_length_max(ISLET.1 - 1.6 - margin);
    let near = |a: Vec2, b: Vec2| if a.distance_squared(p) <= b.distance_squared(p) { a } else { b };
    near(near(on_deck[0], on_deck[1]), ashore)
}

/// Hull, flight deck with its markings and the control tower.
pub fn ship() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let hull = srgb(0.42, 0.46, 0.49);
    let low = srgb(0.30, 0.13, 0.11);
    let deck = srgb(0.25, 0.26, 0.27);
    let white = srgb(0.84, 0.84, 0.80);
    let yellow = srgb(0.80, 0.62, 0.12);
    let glass = srgb(0.08, 0.11, 0.14);

    // Hull sections from stern to bow: half beam at the waterline and under the deck
    let sections: [(f32, f32, f32); 8] = [(-82.0, 10.5, 15.0), (-70.0, 12.5, 16.4), (-30.0, 13.5, 16.6), (20.0, 13.0, 16.6), (48.0, 9.5, 16.0), (66.0, 5.0, 13.5), (78.0, 1.6, 10.0), (83.5, 0.3, 8.0)];
    let ring = |s: (f32, f32, f32)| {
        let (z, w, t) = s;
        [v3(-w * 0.9, -1.5, z), v3(-w, 0.7, z), v3(-lerp(w, t, 0.45), 4.6, z), v3(-t, DECK_H - 0.9, z)]
    };
    for pair in sections.windows(2) {
        let (a, c) = (ring(pair[0]), ring(pair[1]));
        for k in 0..3 {
            let col = if k == 0 { low } else { hull };
            for s in [1.0f32, -1.0] {
                let m = |p: Vec3| v3(p.x * s, p.y, p.z);
                b.quad([m(a[k]), m(c[k]), m(c[k + 1]), m(a[k + 1])], col, v3(-s, 0.0, 0.0));
            }
        }
    }
    let stern = ring(sections[0]);
    for k in 0..3 {
        let (p, q) = (stern[k], stern[k + 1]);
        b.quad([p, v3(-p.x, p.y, p.z), v3(-q.x, q.y, q.z), q], if k == 0 { low } else { hull }, v3(0.0, 0.0, -1.0));
    }

    // Deck slabs. Their tops are the walkable ground.
    b.mat(MAT_CONCRETE);
    for (i, d) in DECK.iter().enumerate() {
        let (c, s) = (v3((d[0] + d[1]) * 0.5, DECK_H - 0.45 - i as f32 * 0.004, (d[2] + d[3]) * 0.5), v3(d[1] - d[0], 0.9, d[3] - d[2]));
        b.bx(c, s, deck);
    }
    b.mat(MAT_PLAIN);
    // Brackets under the port extension
    for k in 0..11 {
        let z = -48.0 + k as f32 * 7.8;
        b.quad([v3(15.5, 3.6, z), v3(26.0, DECK_H - 0.9, z), v3(15.5, DECK_H - 0.9, z), v3(15.5, 3.6, z)], hull, v3(0.0, 0.0, 1.0));
        b.quad([v3(15.5, 3.6, z), v3(26.0, DECK_H - 0.9, z), v3(15.5, DECK_H - 0.9, z), v3(15.5, 3.6, z)], hull, v3(0.0, 0.0, -1.0));
        b.quad([v3(15.5, 3.6, z - 0.4), v3(15.5, 3.6, z + 0.4), v3(26.0, DECK_H - 0.9, z + 0.4), v3(26.0, DECK_H - 0.9, z - 0.4)], hull, v3(1.0, -1.0, 0.0));
    }

    // Markings
    let y = DECK_H + 0.03;
    let stripe = |b: &mut MeshBuilder, p: Vec2, q: Vec2, w: f32, col: Rgb| {
        let n = (q - p).perp().normalize() * w * 0.5;
        let at = |v: Vec2| v3(v.x, y, v.y);
        b.quad([at(p - n), at(p + n), at(q + n), at(q - n)], col, Vec3::Y);
    };
    let p2 = Vec2::new;
    // Angled landing lane
    let (lane_a, lane_b) = (p2(-1.0, -80.0), p2(20.5, 31.0));
    let across = (lane_b - lane_a).perp().normalize();
    stripe(&mut b, lane_a + across * 6.0, lane_b + across * 4.4, 0.35, white);
    stripe(&mut b, lane_a - across * 7.0, lane_b - across * 5.0, 0.35, white);
    for k in 0..16 {
        let (t0, t1) = (k as f32 / 16.0, (k as f32 + 0.55) / 16.0);
        stripe(&mut b, lane_a.lerp(lane_b, t0), lane_a.lerp(lane_b, t1), 0.30, yellow);
    }
    // Arresting wires
    for k in 0..4 {
        let c = lane_a.lerp(lane_b, 0.12 + k as f32 * 0.07);
        stripe(&mut b, c - across * 7.5, c + across * 7.0, 0.09, srgb(0.08, 0.08, 0.08));
    }
    // Catapults on the bow
    for x in [-6.5f32, 5.5] {
        stripe(&mut b, p2(x - 0.45, 36.0), p2(x - 0.45, 82.0), 0.14, white);
        stripe(&mut b, p2(x + 0.45, 36.0), p2(x + 0.45, 82.0), 0.14, white);
        stripe(&mut b, p2(x, 36.0), p2(x, 82.0), 0.30, srgb(0.12, 0.12, 0.12));
    }
    // Helicopter spots
    for c in HELI_SPOTS {
        for k in 0..24 {
            let (a0, a1) = (k as f32 / 24.0 * std::f32::consts::TAU, (k + 1) as f32 / 24.0 * std::f32::consts::TAU);
            stripe(&mut b, c + Vec2::from_angle(a0) * 7.0, c + Vec2::from_angle(a1) * 7.0, 0.35, yellow);
        }
        for s in [-1.0f32, 1.0] {
            stripe(&mut b, c + p2(s * 1.5, -2.2), c + p2(s * 1.5, 2.2), 0.5, white);
        }
        stripe(&mut b, c - p2(1.3, 0.0), c + p2(1.3, 0.0), 0.5, white);
    }
    for s in [-1.0f32, 1.0] {
        stripe(&mut b, p2(s * 16.6, -83.5), p2(s * 16.6, 83.5), 0.22, white);
    }

    // Control tower
    let c = v3((TOWER[0] + TOWER[1]) * 0.5, 0.0, (TOWER[2] + TOWER[3]) * 0.5);
    let (w, l) = (TOWER[1] - TOWER[0], TOWER[3] - TOWER[2]);
    let at = |x: f32, y: f32, z: f32| c + v3(x, DECK_H + y, z);
    b.rbox(at(0.0, 2.9, 0.0), v3(w, 5.8, l), 0.25, hull);
    b.rbox(at(0.2, 7.4, 2.0), v3(w - 0.8, 3.4, l * 0.62), 0.20, hull);
    b.bx(at(0.2, 7.9, 2.0), v3(w - 0.5, 1.05, l * 0.62 + 0.3), glass);
    b.rbox(at(0.0, 10.8, 3.4), v3(w - 1.6, 3.4, l * 0.36), 0.20, hull);
    b.bx(at(0.0, 11.4, 3.4), v3(w - 1.3, 0.95, l * 0.36 + 0.3), glass);
    b.bx(at(0.2, 5.95, 0.0), v3(w + 1.0, 0.16, l + 0.6), mul_rgb(hull, 0.8));
    b.bx(at(0.0, 9.2, 2.0), v3(w + 0.2, 0.16, l * 0.66), mul_rgb(hull, 0.8));
    // Hull number on both sides
    for s in [-1.0f32, 1.0] {
        for (k, z) in [(0, -7.4f32), (1, -4.6)] {
            let x = s * (w * 0.5 + 0.03);
            let bar = |b: &mut MeshBuilder, z: f32, y: f32, l: f32, h: f32| b.bx(at(x, y, z), v3(0.05, h, l), white);
            bar(&mut b, z, 4.4, 1.7, 0.35);
            bar(&mut b, z + if s > 0.0 { -0.7 } else { 0.7 }, 3.2, 0.35, 2.6);
            if k == 1 {
                bar(&mut b, z, 3.2, 1.7, 0.35);
            }
        }
    }
    b.mat(MAT_GUNMETAL);
    b.cyl(at(0.0, 12.4, 3.0), at(0.0, 23.0, 3.0), 0.35, 0.12, 8, hull);
    for (y, r) in [(15.0f32, 2.6f32), (18.0, 1.9), (20.4, 1.1)] {
        b.bx(at(0.0, y, 3.0), v3(r * 2.0, 0.14, 0.14), hull);
        b.bx(at(0.0, y, 3.0), v3(0.14, 0.14, r * 2.0), hull);
    }
    b.rbox_rot(at(0.4, 16.4, 3.4), v3(4.4, 1.3, 0.25), Quat::from_rotation_y(0.7), 0.05, srgb(0.55, 0.57, 0.58));
    b.mat(MAT_PLAIN);
    b.blob(at(0.0, 13.4, -1.0), v3(1.3, 1.4, 1.3), 2.0, Quat::IDENTITY, 12, white);
    b.cyl(at(0.0, 5.8, -7.2), at(0.0, 9.6, -7.9), 1.7, 1.3, 14, hull);
    b.cyl(at(0.0, 9.6, -7.9), at(0.0, 9.8, -7.94), 1.35, 1.30, 14, srgb(0.06, 0.06, 0.06));
    b.mat(MAT_GLOW);
    b.bx(at(0.0, 23.1, 3.0), v3(0.35, 0.35, 0.35), [1.0, 0.06, 0.04]);
    for s in [-1.0f32, 1.0] {
        for k in 0..21 {
            let z = -80.0 + k as f32 * 8.0;
            if s < 0.0 || !(-52.0..=34.0).contains(&z) {
                b.bx(v3(s * 16.85, DECK_H + 0.05, z), v3(0.14, 0.08, 0.30), [0.35, 0.75, 1.0]);
            }
        }
    }
    b.finish_raw()
}

/// Where the helicopters park.
pub const HELI_SPOTS: [Vec2; 2] = [Vec2::new(2.0, 14.0), Vec2::new(2.0, -22.0)];

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Twin-tailed naval fighter, 15 m long, wings folded.
pub fn jet() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let grey = srgb(0.50, 0.54, 0.58);
    let dark = srgb(0.30, 0.33, 0.36);
    let soot = srgb(0.09, 0.09, 0.09);
    b.loft(
        &[
            rz(0.0, 2.05, -6.4, 1.25, 0.52, grey).p(3.0),
            rz(0.0, 2.05, -2.0, 1.45, 0.68, grey).p(3.0),
            rz(0.0, 2.05, 1.6, 1.25, 0.72, grey).p(2.6),
            rz(0.0, 2.02, 4.4, 0.62, 0.62, grey),
            rz(0.0, 1.92, 6.6, 0.34, 0.34, grey),
            rz(0.0, 1.86, 8.2, 0.04, 0.04, dark),
        ],
        20,
        true,
        true,
    );
    b.mat(MAT_GUNMETAL);
    b.blob(v3(0.0, 2.62, 3.4), v3(0.42, 0.48, 1.65), 2.0, Quat::from_rotation_x(0.10), 14, srgb(0.10, 0.14, 0.17));
    b.mat(MAT_PAINT);
    for s in [-1.0f32, 1.0] {
        // Wing root and the folded outer panel
        b.rbox(v3(s * 2.2, 2.08, -1.6), v3(2.2, 0.16, 3.4), 0.06, grey);
        b.rbox_rot(v3(s * 3.05, 3.12, -1.9), v3(0.14, 2.1, 2.5), Quat::from_rotation_z(s * 0.18), 0.05, grey);
        b.rbox(v3(s * 0.95, 2.16, 1.9), v3(0.8, 0.10, 3.2), 0.04, grey);
        b.rbox_rot(v3(s * 1.25, 3.55, -5.0), v3(0.12, 2.5, 1.9), Quat::from_rotation_z(-s * 0.32) * Quat::from_rotation_x(-0.30), 0.05, grey);
        b.rbox(v3(s * 2.1, 1.98, -6.3), v3(2.0, 0.10, 1.5), 0.04, dark);
        b.rbox(v3(s * 1.05, 1.80, 0.6), v3(0.62, 0.78, 2.2), 0.08, dark);
        b.cyl(v3(s * 0.58, 2.02, -6.2), v3(s * 0.58, 2.02, -7.3), 0.52, 0.42, 14, dark);
        b.cyl(v3(s * 0.58, 2.02, -7.28), v3(s * 0.58, 2.02, -7.34), 0.36, 0.36, 14, soot);
        b.cyl(v3(s * 1.15, 1.6, -2.4), v3(s * 1.45, 0.45, -2.6), 0.07, 0.06, 8, dark);
        b.cyl(v3(s * 1.32, 0.40, -2.6), v3(s * 1.58, 0.40, -2.6), 0.40, 0.40, 14, soot);
    }
    b.cyl(v3(0.0, 1.6, 4.4), v3(0.0, 0.4, 4.6), 0.07, 0.06, 8, dark);
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(s * 0.08, 0.28, 4.6), v3(s * 0.22, 0.28, 4.6), 0.28, 0.28, 12, soot);
    }
    b.finish()
}

/// Open sea around everything; the waves are drawn by the shader.
pub fn sea() -> MeshData {
    const N: usize = 24;
    let mut b = MeshBuilder::new(MAT_WATER);
    let step = SEA_SIZE / N as f32;
    let at = |i: usize, j: usize| v3(-SEA_SIZE * 0.5 + i as f32 * step, 0.0, -SEA_SIZE * 0.5 + j as f32 * step);
    for i in 0..N {
        for j in 0..N {
            b.quad([at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)], srgb(0.10, 0.27, 0.33), Vec3::Y);
        }
    }
    b.finish_raw()
}

/// The islet, in world coordinates: wet sand, beach and grass.
pub fn islet() -> MeshData {
    let mut b = MeshBuilder::new(MAT_TERRAIN);
    let (sand, wet, grass) = (srgb(0.72, 0.64, 0.46), srgb(0.44, 0.38, 0.28), srgb(0.32, 0.38, 0.18));
    let (c, r) = ISLET;
    const N: i32 = 30;
    let at = |i: i32, j: i32| {
        let p = c + Vec2::new(i as f32, j as f32) * (r + 2.0) / N as f32;
        let out = p.distance(c) - r;
        let h = height(p.x, p.y);
        v3(p.x, if out > -0.6 { h - 0.12 - (out + 0.6).max(0.0) * 0.35 } else { h }, p.y)
    };
    for i in -N..N {
        for j in -N..N {
            let q = [at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)];
            if q.iter().all(|p| p.y < -1.0) {
                continue;
            }
            let m = (q[0] + q[2]) * 0.5;
            let n = fbm3(m * 0.35, 3);
            let mut col = lerp_rgb(wet, sand, smooth(0.10, 0.45, m.y));
            col = lerp_rgb(col, grass, smooth(1.35, 1.9, m.y + (n - 0.5) * 1.6));
            b.quad(q, mul_rgb(col, 0.8 + 0.4 * n), Vec3::Y);
        }
    }
    b.finish_raw()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn footing_is_always_on_solid_ground() {
        for i in -40..=40 {
            for j in -40..=40 {
                let p = Vec2::new(i as f32 * 3.7, j as f32 * 3.7);
                let q = footing(p, 0.4);
                assert!(height(q.x, q.y) > 0.05, "{p} -> {q}: {}", height(q.x, q.y));
                assert!(footing(q, 0.4).distance(q) < 1e-3);
            }
        }
    }
}
