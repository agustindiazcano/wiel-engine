//! Aircraft carrier, its aircraft and the sea. The bow points to +Z and the sea level is y = 0.
//! The layout constants also shape the ground (`terrain_height`) and the props of `world/carrier.rs`.

use glam::{Quat, Vec2, Vec3};

use toaster_engine::mesh::builder::*;
use toaster_engine::types::*;

pub const DECK_H: f32 = 13.0;
/// Walkable flight deck: the main one and the angled extension to port, as (x0, x1, z0, z1).
pub const DECK: [[f32; 4]; 2] = [[-24.0, 24.0, -140.0, 140.0], [12.0, 40.0, -92.0, 62.0]];
/// Footprint and height above the deck of the control tower.
pub const TOWER: [f32; 4] = [-23.0, -13.0, -20.0, 20.0];
pub const TOWER_H: f32 = 19.0;
/// Islands: center and scale.
pub const ISLETS: [(Vec2, f32); 3] = [(Vec2::new(172.0, 110.0), 1.5), (Vec2::new(-185.0, -60.0), 1.2), (Vec2::new(-120.0, 185.0), 1.0)];
/// Mean radius of an island of scale 1.
const ISLET_R: f32 = 36.0;
pub const SEA_SIZE: f32 = 3200.0;
const SEABED_Y: f32 = -17.0;

/// Distance from the center of an island of scale 1 to its shore, towards `d`.
fn shore(d: Vec2) -> f32 {
    let a = d.y.atan2(d.x);
    ISLET_R * (1.0 + 0.10 * (3.0 * a + 1.0).sin() + 0.05 * (5.0 * a).cos())
}

/// Ground of an island of scale 1, the slope under the water included.
fn islet_height(p: Vec2) -> f32 {
    let (r, edge) = (p.length(), shore(p));
    if r < edge {
        let k = 1.0 - (r / edge).powi(2);
        return k * (3.6 + 0.9 * (p.x * 0.16).sin() * (p.y * 0.13).cos()) * (0.35 + 0.65 * smooth(0.0, 0.32, k));
    }
    let t = (r - edge) / 62.0;
    // Ends just under the bottom of the sea.
    -19.0 * t.powf(1.4)
}

pub fn height(x: f32, z: f32) -> f32 {
    if DECK.iter().any(|d| x >= d[0] && x <= d[1] && z >= d[2] && z <= d[3]) {
        return DECK_H;
    }
    let p = Vec2::new(x, z);
    ISLETS.iter().map(|&(c, s)| islet_height((p - c) / s) * s).fold(0.0, f32::max)
}

/// Closest point to `p` where somebody on foot can stand, `margin` meters inside the edges.
pub fn footing(p: Vec2, margin: f32) -> Vec2 {
    let near = |a: Vec2, b: Vec2| if a.distance_squared(p) <= b.distance_squared(p) { a } else { b };
    let on_deck = DECK.map(|d| p.clamp(Vec2::new(d[0] + margin, d[2] + margin), Vec2::new(d[1] - margin, d[3] - margin)));
    let ashore = ISLETS.map(|(c, s)| c + (p - c).clamp_length_max(shore(p - c) * s - 1.8 - margin));
    ashore.into_iter().fold(near(on_deck[0], on_deck[1]), near)
}

/// Moves `p` off the beaches, `margin` meters into the water.
pub fn off_shore(p: Vec2, margin: f32) -> Vec2 {
    for (c, s) in ISLETS {
        let (d, reach) = (p - c, shore(p - c) * s - 1.0 + margin);
        if d.length() < reach {
            return c + d.normalize_or(Vec2::X) * reach;
        }
    }
    p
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

    // Hull sections from stern to bow: half beam at the waterline and under the deck, and draft.
    // The water is clear, so the hull goes on below it.
    let sections: [(f32, f32, f32, f32); 9] = [
        (-137.0, 14.0, 21.0, 4.0), (-122.0, 17.0, 23.0, 7.5), (-70.0, 19.0, 23.4, 9.5), (10.0, 19.0, 23.4, 9.5), (60.0, 16.5, 23.2, 9.5),
        (92.0, 11.0, 21.5, 9.2), (116.0, 5.5, 18.0, 8.8), (131.0, 1.8, 14.0, 8.0), (139.0, 0.3, 11.0, 6.5),
    ];
    let ring = |s: (f32, f32, f32, f32)| {
        let (z, w, t, d) = s;
        [v3(0.0, -d, z), v3(-w * 0.62, -d * 0.96, z), v3(-w * 0.95, -d * 0.55, z), v3(-w, 0.9, z), v3(-lerp(w, t, 0.45), 6.8, z), v3(-t, DECK_H - 1.2, z)]
    };
    let below = |k: usize| k < 3;
    for pair in sections.windows(2) {
        let (a, c) = (ring(pair[0]), ring(pair[1]));
        for k in 0..5 {
            let col = if below(k) { low } else { hull };
            for s in [1.0f32, -1.0] {
                let m = |p: Vec3| v3(p.x * s, p.y, p.z);
                b.quad([m(a[k]), m(c[k]), m(c[k + 1]), m(a[k + 1])], col, if k == 0 { v3(-s * 0.2, -1.0, 0.0) } else { v3(-s, 0.0, 0.0) });
            }
        }
    }
    let stern = ring(sections[0]);
    for k in 0..5 {
        let (p, q) = (stern[k], stern[k + 1]);
        b.quad([p, v3(-p.x, p.y, p.z), v3(-q.x, q.y, q.z), q], if below(k) { low } else { hull }, v3(0.0, 0.0, -1.0));
    }
    // Black band at the waterline
    for pair in sections.windows(2) {
        for s in [1.0f32, -1.0] {
            let at = |q: (f32, f32, f32, f32), y: f32| v3(-s * (q.1 + 0.05 + (y - 0.9).max(0.0) * 0.05), y, q.0);
            b.quad([at(pair[0], 0.5), at(pair[1], 0.5), at(pair[1], 1.3), at(pair[0], 1.3)], srgb(0.07, 0.07, 0.08), v3(-s, 0.0, 0.0));
        }
    }
    // Bulb under the bow, rudders and propellers
    b.blob(v3(0.0, -6.0, 134.0), v3(2.1, 2.3, 8.0), 2.0, Quat::IDENTITY, 14, low);
    for x in [-9.0f32, 9.0] {
        b.rbox(v3(x, -4.6, -133.5), v3(0.7, 5.2, 4.2), 0.2, low);
        for i in [-1.0f32, 1.0] {
            let c = v3(x + i * 3.2, -5.4, -126.0);
            b.cyl(c, c + v3(0.0, 0.8, 9.0), 0.45, 0.45, 8, low);
            for k in 0..5 {
                b.bx_rot(c + Quat::from_rotation_z(k as f32 * 1.2566) * v3(0.0, 1.35, 0.0), v3(0.8, 2.5, 0.12), Quat::from_rotation_z(k as f32 * 1.2566) * Quat::from_rotation_y(0.5), srgb(0.62, 0.48, 0.22));
            }
        }
    }

    // Deck slabs. Their tops are the walkable ground.
    b.mat(MAT_CONCRETE);
    for (i, d) in DECK.iter().enumerate() {
        let (c, s) = (v3((d[0] + d[1]) * 0.5, DECK_H - 0.6 - i as f32 * 0.004, (d[2] + d[3]) * 0.5), v3(d[1] - d[0], 1.2, d[3] - d[2]));
        b.bx(c, s, deck);
    }
    b.mat(MAT_PLAIN);
    // Brackets under the port extension
    for k in 0..19 {
        let z = -88.0 + k as f32 * 8.1;
        let (foot, tip, root) = (v3(21.0, 5.6, z), v3(40.0, DECK_H - 1.2, z), v3(21.0, DECK_H - 1.2, z));
        b.quad([foot, tip, root, foot], hull, v3(0.0, 0.0, 1.0));
        b.quad([foot, tip, root, foot], hull, v3(0.0, 0.0, -1.0));
        let w = v3(0.0, 0.0, 0.5);
        b.quad([foot - w, foot + w, tip + w, tip - w], hull, v3(1.0, -1.0, 0.0));
    }
    // Hangar doors, the elevators beside them and the safety nets
    for z in [-96.0f32, 48.0] {
        b.bx(v3(-23.1, 8.4, z), v3(0.5, 5.4, 17.0), srgb(0.10, 0.11, 0.12));
        for k in 0..6 {
            b.bx(v3(-23.4, 8.4, z - 8.0 + k as f32 * 3.2), v3(0.2, 5.4, 0.25), hull);
        }
    }
    for s in [-1.0f32, 1.0] {
        for k in 0..34 {
            let z = -134.0 + k as f32 * 8.0;
            let x = if s > 0.0 && (-92.0..=62.0).contains(&z) { 40.0 } else { s * 24.0 };
            b.quad([v3(x, DECK_H - 0.5, z), v3(x, DECK_H - 0.5, z + 7.0), v3(x + s * 1.3, DECK_H - 0.1, z + 7.0), v3(x + s * 1.3, DECK_H - 0.1, z)], mul_rgb(hull, 0.55), Vec3::Y);
            b.quad([v3(x, DECK_H - 0.54, z), v3(x, DECK_H - 0.54, z + 7.0), v3(x + s * 1.3, DECK_H - 0.14, z + 7.0), v3(x + s * 1.3, DECK_H - 0.14, z)], mul_rgb(hull, 0.45), Vec3::NEG_Y);
        }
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
    let (lane_a, lane_b) = (p2(-3.0, -134.0), p2(31.5, 57.0));
    let across = (lane_b - lane_a).perp().normalize();
    stripe(&mut b, lane_a + across * 9.0, lane_b + across * 7.0, 0.45, white);
    stripe(&mut b, lane_a - across * 9.5, lane_b - across * 7.5, 0.45, white);
    for k in 0..26 {
        let (t0, t1) = (k as f32 / 26.0, (k as f32 + 0.55) / 26.0);
        stripe(&mut b, lane_a.lerp(lane_b, t0), lane_a.lerp(lane_b, t1), 0.30, yellow);
    }
    // Arresting wires
    for k in 0..4 {
        let c = lane_a.lerp(lane_b, 0.12 + k as f32 * 0.07);
        stripe(&mut b, c - across * 11.0, c + across * 10.5, 0.10, srgb(0.08, 0.08, 0.08));
    }
    // Catapults on the bow
    for x in [-9.0f32, 8.0] {
        stripe(&mut b, p2(x - 0.45, 62.0), p2(x - 0.45, 138.0), 0.14, white);
        stripe(&mut b, p2(x + 0.45, 62.0), p2(x + 0.45, 138.0), 0.14, white);
        stripe(&mut b, p2(x, 62.0), p2(x, 138.0), 0.30, srgb(0.12, 0.12, 0.12));
    }
    // Helicopter spots
    for (c, r) in HELI_SPOTS {
        for k in 0..24 {
            let (a0, a1) = (k as f32 / 24.0 * std::f32::consts::TAU, (k + 1) as f32 / 24.0 * std::f32::consts::TAU);
            stripe(&mut b, c + Vec2::from_angle(a0) * r, c + Vec2::from_angle(a1) * r, 0.35, yellow);
        }
        for s in [-1.0f32, 1.0] {
            stripe(&mut b, c + p2(s * 1.5, -2.2), c + p2(s * 1.5, 2.2), 0.5, white);
        }
        stripe(&mut b, c - p2(1.3, 0.0), c + p2(1.3, 0.0), 0.5, white);
    }
    for s in [-1.0f32, 1.0] {
        stripe(&mut b, p2(s * 23.5, -139.0), p2(s * 23.5, 139.0), 0.25, white);
    }
    stripe(&mut b, p2(39.5, -91.0), p2(39.5, 61.0), 0.25, white);
    // Elevators and the raised blast deflectors behind the catapults
    for z in [-96.0f32, 48.0] {
        let (x0, x1, z0, z1) = (-23.2, -9.0, z - 9.0, z + 9.0);
        for (p, q) in [(p2(x0, z0), p2(x1, z0)), (p2(x1, z0), p2(x1, z1)), (p2(x1, z1), p2(x0, z1))] {
            stripe(&mut b, p, q, 0.5, yellow);
            stripe(&mut b, p, q, 0.16, srgb(0.10, 0.10, 0.10));
        }
    }
    // Bow number, readable from the air
    for x in [-3.4f32, 3.4] {
        stripe(&mut b, p2(x - 2.0, 128.0), p2(x + 2.0, 128.0), 1.1, white);
        stripe(&mut b, p2(x + 1.7, 128.0), p2(x - 0.6, 116.0), 1.1, white);
    }

    // Control tower: hull-colored blocks, each with its band of windows and a walkway
    let c = v3((TOWER[0] + TOWER[1]) * 0.5, 0.0, (TOWER[2] + TOWER[3]) * 0.5);
    let (w, l) = (TOWER[1] - TOWER[0], TOWER[3] - TOWER[2]);
    let at = |x: f32, y: f32, z: f32| c + v3(x, DECK_H + y, z);
    b.rbox(at(0.0, 3.6, 0.0), v3(w, 7.2, l), 0.30, hull);
    for (y, h, len, z, inset) in [(9.6f32, 4.8f32, 27.0f32, 2.5f32, 1.0f32), (14.2, 4.4, 20.0, 5.0, 2.2), (17.8, 2.8, 9.0, 8.5, 3.6)] {
        b.rbox(at(0.2, y, z), v3(w - inset, h, len), 0.25, hull);
        b.bx(at(0.2, y + h * 0.16, z), v3(w - inset + 0.25, 1.15, len + 0.25), glass);
        for k in 0..(len / 2.2) as i32 {
            b.bx(at(0.2, y + h * 0.16, z - len * 0.5 + 1.1 + k as f32 * 2.2), v3(w - inset + 0.32, 1.2, 0.18), hull);
        }
        b.bx(at(0.2, y - h * 0.5, z), v3(w - inset + 2.0, 0.18, len + 2.0), mul_rgb(hull, 0.75));
    }
    // Hull number on both sides
    for s in [-1.0f32, 1.0] {
        for (k, z) in [(0, -13.5f32), (1, -9.0)] {
            let x = s * (w * 0.5 + 0.04);
            let bar = |b: &mut MeshBuilder, z: f32, y: f32, l: f32, h: f32| b.bx(at(x, y, z), v3(0.06, h, l), white);
            bar(&mut b, z, 5.8, 2.9, 0.6);
            bar(&mut b, z + if s > 0.0 { -1.15 } else { 1.15 }, 3.8, 0.6, 4.4);
            if k == 1 {
                bar(&mut b, z, 3.8, 2.9, 0.6);
            }
        }
        // Doors, ladders and pipes that give the wall a scale
        for z in [2.0f32, 12.0] {
            b.rbox(at(s * w * 0.5, 1.15, z), v3(0.14, 2.1, 1.1), 0.04, mul_rgb(hull, 0.6));
        }
        b.bx(at(s * w * 0.5, 4.9, 7.0), v3(0.5, 0.25, 22.0), mul_rgb(hull, 0.8));
    }
    b.mat(MAT_GUNMETAL);
    b.cyl(at(0.0, 18.5, 4.0), at(0.0, 35.0, 4.0), 0.55, 0.16, 10, hull);
    for (y, r) in [(22.0f32, 3.8f32), (26.5, 2.8), (30.5, 1.7)] {
        b.bx(at(0.0, y, 4.0), v3(r * 2.0, 0.2, 0.2), hull);
        b.bx(at(0.0, y, 4.0), v3(0.2, 0.2, r * 2.0), hull);
        b.cyl(at(r, y, 4.0), at(r, y + 1.6, 4.0), 0.05, 0.03, 5, hull);
        b.cyl(at(-r, y, 4.0), at(-r, y + 1.6, 4.0), 0.05, 0.03, 5, hull);
    }
    b.rbox_rot(at(0.4, 24.2, 4.8), v3(6.4, 1.9, 0.35), Quat::from_rotation_y(0.7), 0.06, srgb(0.55, 0.57, 0.58));
    b.mat(MAT_PLAIN);
    b.blob(at(0.0, 14.0, -8.0), v3(2.2, 2.4, 2.2), 2.0, Quat::IDENTITY, 14, white);
    b.blob(at(2.6, 8.4, -14.5), v3(1.3, 1.4, 1.3), 2.0, Quat::IDENTITY, 12, white);
    b.cyl(at(-0.6, 7.2, -12.0), at(-0.6, 14.5, -13.4), 2.5, 1.9, 16, hull);
    b.cyl(at(-0.6, 14.5, -13.4), at(-0.6, 14.8, -13.46), 1.95, 1.9, 16, srgb(0.06, 0.06, 0.06));
    // Point defense guns on platforms at the corners of the deck
    for (x, z) in [(26.0f32, 84.0f32), (-26.0, 100.0), (26.0, -112.0), (-26.0, -128.0)] {
        let p = v3(x, DECK_H - 2.6, z);
        b.rbox(p, v3(5.0, 0.6, 5.0), 0.1, hull);
        b.cyl(p + v3(0.0, 0.3, 0.0), p + v3(0.0, 1.5, 0.0), 1.0, 0.8, 12, hull);
        b.blob(p + v3(0.0, 3.0, 0.0), v3(0.75, 1.3, 0.75), 2.0, Quat::IDENTITY, 12, white);
        b.cyl(p + v3(x.signum() * 0.4, 1.9, 0.0), p + v3(x.signum() * 2.6, 2.3, 0.0), 0.16, 0.14, 8, srgb(0.10, 0.10, 0.11));
    }
    b.mat(MAT_GLOW);
    b.bx(at(0.0, 35.1, 4.0), v3(0.5, 0.5, 0.5), [1.0, 0.06, 0.04]);
    for s in [-1.0f32, 1.0] {
        for k in 0..28 {
            let z = -135.0 + k as f32 * 10.0;
            if s < 0.0 || !(-92.0..=62.0).contains(&z) {
                b.bx(v3(s * 23.8, DECK_H + 0.05, z), v3(0.16, 0.09, 0.34), [0.35, 0.75, 1.0]);
            }
        }
    }
    b.finish_raw()
}

/// Landing circles of the deck: center and radius. The aircraft start on them.
pub const HELI_SPOTS: [(Vec2, f32); 3] = [(Vec2::new(4.0, 22.0), 8.5), (Vec2::new(2.0, 48.0), 5.5), (Vec2::new(4.0, -14.0), 13.0)];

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

fn plane(mat: u8, y: f32, col: Rgb) -> MeshData {
    const N: usize = 24;
    let mut b = MeshBuilder::new(mat);
    let step = SEA_SIZE / N as f32;
    let at = |i: usize, j: usize| v3(-SEA_SIZE * 0.5 + i as f32 * step, y, -SEA_SIZE * 0.5 + j as f32 * step);
    for i in 0..N {
        for j in 0..N {
            b.quad([at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)], col, Vec3::Y);
        }
    }
    b.finish_raw()
}

/// Surface of the open sea; the waves are drawn by the shader.
pub fn sea() -> MeshData {
    plane(MAT_WATER, 0.0, srgb(0.10, 0.27, 0.33))
}

pub fn seabed() -> MeshData {
    plane(MAT_SEABED, SEABED_Y, [0.4; 3])
}

/// Island of scale 1 around the origin: hills, beach and the slope that goes on under the water.
pub fn islet() -> MeshData {
    let mut b = MeshBuilder::new(MAT_TERRAIN);
    let (sand, wet, grass) = (srgb(0.80, 0.72, 0.54), srgb(0.55, 0.47, 0.34), srgb(0.30, 0.38, 0.17));
    let (reef, rock) = (srgb(0.30, 0.33, 0.22), srgb(0.42, 0.40, 0.36));
    const SIDES: usize = 112;
    // Rings close together at the shore, where the ground changes fastest.
    let rows: Vec<Vec<Vec3>> = (0..=44)
        .map(|i| {
            (0..SIDES)
                .map(|k| {
                    let d = Vec2::from_angle(k as f32 / SIDES as f32 * std::f32::consts::TAU);
                    let edge = shore(d);
                    let r = if i <= 20 { edge * (i as f32 / 20.0).max(0.004).powf(0.8) } else { edge + 62.0 * ((i - 20) as f32 / 24.0).powf(1.5) };
                    let p = d * r;
                    v3(p.x, islet_height(p), p.y)
                })
                .collect()
        })
        .collect();
    let m = b.mark();
    b.skin(&rows, true, false, sand);
    b.paint(m, |p, n, _| {
        let n1 = fbm3(p * 0.14 + Vec3::splat(5.0), 4);
        let n2 = fbm3(p * 0.7, 3);
        let mut c = lerp_rgb(wet, sand, smooth(0.05, 0.40, p.y));
        c = lerp_rgb(c, grass, smooth(1.2, 1.9, p.y + (n2 - 0.5) * 1.6));
        c = lerp_rgb(c, rock, smooth(0.93, 0.84, n.y) * smooth(0.5, 1.5, p.y));
        // Pale sand and dark reefs under the water
        let under = smooth(-0.15, -1.0, p.y);
        c = lerp_rgb(c, lerp_rgb(sand, reef, smooth(0.50, 0.60, n1) * smooth(-0.8, -2.0, p.y)), under);
        mul_rgb(c, 0.78 + 0.44 * n2)
    });
    b.finish_raw()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn footing_is_always_on_solid_ground() {
        for i in -70..=70 {
            for j in -70..=70 {
                let p = Vec2::new(i as f32 * 3.7, j as f32 * 3.7);
                let q = footing(p, 0.4);
                assert!(height(q.x, q.y) > 0.05, "{p} -> {q}: {}", height(q.x, q.y));
                assert!(footing(q, 0.4).distance(q) < 1e-3);
                let w = off_shore(p, 3.0);
                assert!(ISLETS.iter().all(|&(c, s)| islet_height((w - c) / s) < 0.0), "{p} -> {w}");
            }
        }
    }
}
