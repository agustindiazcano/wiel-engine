//! Fortress island: the ground, an old stone fort on its hill and the obstacles of the beach.
//! The fort is a square around the origin with its gate towards the beach, at -Z.

use glam::{Quat, Vec2, Vec3};

use crate::game::models::carrier;
use toaster_engine::mesh::builder::*;
use toaster_engine::mesh::grid::grid;
use toaster_engine::types::*;

/// Side of the terrain mesh, deep under the sea at its edges.
const SIZE: f32 = 500.0;
/// Half side of the fort, at the middle of its walls.
pub const FORT: f32 = 48.0;
/// Ground level inside the fort.
pub const YARD_H: f32 = 8.5;
/// Upper bound of `height`.
pub const MAX_HEIGHT: f32 = carrier::DECK_H;
/// The carrier of the landing force, bow to the island.
pub const CARRIER_AT: Vec2 = Vec2::new(0.0, -640.0);
/// Length, height and thickness of a wall segment.
pub const WALL: Vec3 = Vec3::new(12.0, 6.5, 1.8);
/// Side and height of a tower.
pub const TOWER: Vec2 = Vec2::new(8.0, 9.5);
/// Footprint and height of a barracks.
pub const BARRACKS: Vec3 = Vec3::new(18.0, 5.2, 9.0);

/// Distance from the center of the island to the water, towards `d`.
pub fn shore(d: Vec2) -> f32 {
    let a = d.y.atan2(d.x);
    150.0 * (1.0 + 0.07 * (3.0 * a + 0.6).sin() + 0.04 * (5.0 * a + 1.0).cos())
}

/// Ground of the island, the slope under the water included.
fn land(x: f32, z: f32) -> f32 {
    let p = Vec2::new(x, z);
    let (r, edge) = (p.length(), shore(p));
    let inland = edge - r;
    if inland < 0.0 {
        return -19.0 * (-inland / 70.0).powf(1.25);
    }
    let hill = 1.0 - smooth(72.0, 112.0, r);
    let dunes = 0.55 + 0.45 * (x * 0.075 + 0.4).sin() * (z * 0.068).cos() + 0.25 * (x * 0.13 - z * 0.11).sin();
    1.9 * smooth(0.0, 30.0, inland) + (YARD_H - 1.9) * hill + dunes * smooth(12.0, 36.0, inland) * (1.0 - hill)
}

pub fn height(x: f32, z: f32) -> f32 {
    let deck = carrier::DECK.iter().any(|d| {
        let (lx, lz) = (x - CARRIER_AT.x, z - CARRIER_AT.y);
        lx >= d[0] && lx <= d[1] && lz >= d[2] && lz <= d[3]
    });
    if deck { carrier::DECK_H } else { land(x, z).max(0.0) }
}

/// Closest point of the island to `p` where somebody can stand, `margin` meters from the water.
pub fn footing(p: Vec2, margin: f32) -> Vec2 {
    p.clamp_length_max(shore(p) - 1.5 - margin)
}

pub fn terrain() -> MeshData {
    let (sand, wet, grass, dry) = (srgb(0.80, 0.72, 0.54), srgb(0.55, 0.47, 0.34), srgb(0.31, 0.39, 0.17), srgb(0.52, 0.50, 0.28));
    let (reef, rock, dirt) = (srgb(0.30, 0.33, 0.22), srgb(0.42, 0.40, 0.36), srgb(0.50, 0.41, 0.30));
    grid(SIZE, MAT_TERRAIN, land, |x, y, z, n| {
        let p = Vec3::new(x, y, z);
        let n1 = fbm3(p * 0.07 + Vec3::splat(5.0), 4);
        let n2 = fbm3(p * 0.45, 3);
        let r = Vec2::new(x, z).length();
        let mut c = lerp_rgb(wet, sand, smooth(0.05, 0.40, y));
        let green = lerp_rgb(grass, dry, smooth(0.42, 0.62, n1));
        c = lerp_rgb(c, green, smooth(1.9, 2.8, y + (n2 - 0.5) * 1.8));
        c = lerp_rgb(c, rock, smooth(0.95, 0.88, n.y) * smooth(1.0, 2.0, y));
        // Trampled yard and the road from the gate to the beach
        let yard = smooth(56.0, 46.0, x.abs().max(z.abs()) + (n2 - 0.5) * 6.0);
        let road = smooth(5.5, 3.0, (x + 5.0 * (z * 0.05).sin() * smooth(-52.0, -80.0, z)).abs() + (n2 - 0.5) * 2.0) * smooth(-40.0, -50.0, z) * smooth(-150.0, -128.0, z);
        c = lerp_rgb(c, dirt, yard.max(road) * 0.85);
        // Scorched ground in front of the fort
        for (cx, cz, cr) in [(-34.0f32, -78.0f32, 4.5f32), (27.0, -92.0, 5.0), (-14.0, -112.0, 4.0), (48.0, -118.0, 4.5), (-58.0, -108.0, 5.0), (14.0, -66.0, 3.6)] {
            let d = Vec2::new(x - cx, z - cz).length() / cr + (n2 - 0.5) * 0.7;
            c = lerp_rgb(c, srgb(0.15, 0.14, 0.13), smooth(1.2, 0.4, d) * 0.8);
        }
        let under = smooth(-0.15, -1.0, y);
        c = lerp_rgb(c, lerp_rgb(sand, reef, smooth(0.50, 0.60, n1) * smooth(-0.8, -2.0, y)), under);
        mul_rgb(c, (0.80 + 0.40 * n2) * (1.0 - 0.10 * smooth(100.0, 70.0, r)))
    })
}

const STONE: [f32; 3] = [0.66, 0.58, 0.45];

fn stone(k: f32) -> Rgb {
    mul_rgb(srgb(STONE[0], STONE[1], STONE[2]), k)
}

/// Wall along X with a walkway and battlements. The outside is +Z.
pub fn wall() -> MeshData {
    let mut b = MeshBuilder::new(MAT_STONE);
    let (l, h, t) = (WALL.x, WALL.y, WALL.z);
    // Sloped foot, body and the edge under the battlements
    b.quad([v3(-l * 0.5, 0.0, t * 0.5 + 0.9), v3(l * 0.5, 0.0, t * 0.5 + 0.9), v3(l * 0.5, 2.4, t * 0.5), v3(-l * 0.5, 2.4, t * 0.5)], stone(0.86), v3(0.0, 0.4, 1.0));
    b.bx(v3(0.0, h * 0.5 - 0.5, 0.0), v3(l, h + 1.0, t), stone(1.0));
    b.rbox(v3(0.0, h - 0.55, t * 0.5 + 0.1), v3(l, 0.35, 0.35), 0.08, stone(0.92));
    for k in 0..6 {
        let x = -l * 0.5 + 1.0 + k as f32 * 2.0;
        b.rbox(v3(x, h + 0.45, t * 0.5 - 0.3), v3(1.15, 1.0, 0.6), 0.08, stone(0.95 + 0.10 * hash2(k, 3)));
    }
    // Patches of newer concrete and a drain
    b.mat(MAT_CONCRETE);
    b.bx(v3(-2.6, 3.6, t * 0.5 + 0.02), v3(2.2, 1.3, 0.06), srgb(0.55, 0.54, 0.50));
    b.bx(v3(3.4, 2.9, -t * 0.5 - 0.02), v3(1.6, 1.0, 0.06), srgb(0.55, 0.54, 0.50));
    b.finish()
}

/// Square tower with firing slits and a parapet.
pub fn tower() -> MeshData {
    let mut b = MeshBuilder::new(MAT_STONE);
    let (s, h) = (TOWER.x, TOWER.y);
    b.rbox(v3(0.0, 0.7, 0.0), v3(s + 1.2, 2.4, s + 1.2), 0.3, stone(0.85));
    b.bx(v3(0.0, h * 0.5 - 0.5, 0.0), v3(s, h + 1.0, s), stone(1.0));
    b.rbox(v3(0.0, h - 0.1, 0.0), v3(s + 0.8, 0.45, s + 0.8), 0.1, stone(0.90));
    for side in 0..4 {
        let q = Quat::from_rotation_y(side as f32 * std::f32::consts::FRAC_PI_2);
        for k in 0..4 {
            b.bx_rot(q * v3(-s * 0.5 + 1.0 + k as f32 * 2.0, h + 0.6, s * 0.5 + 0.1), v3(1.1, 1.0, 0.55), q, stone(0.95 + 0.1 * hash2(k, side)));
        }
        for x in [-1.8f32, 1.8] {
            b.bx_rot(q * v3(x, h * 0.62, s * 0.5 + 0.02), v3(0.35, 1.5, 0.08), q, srgb(0.05, 0.05, 0.05));
            b.bx_rot(q * v3(x, h * 0.62 + 0.9, s * 0.5 + 0.06), v3(0.9, 0.25, 0.16), q, stone(0.85));
        }
    }
    b.finish()
}

/// Arch over the gate, 10 m wide, between two towers. The outside is +Z.
pub fn gate() -> MeshData {
    let mut b = MeshBuilder::new(MAT_STONE);
    b.rbox(v3(0.0, 7.4, 0.0), v3(10.6, 2.2, 3.0), 0.12, stone(1.0));
    for k in 0..5 {
        b.rbox(v3(-4.0 + k as f32 * 2.0, 8.95, 1.1), v3(1.1, 0.95, 0.6), 0.08, stone(0.98));
    }
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 4.7, 3.1, 0.0), v3(0.9, 6.6, 2.4), 0.1, stone(0.88));
        // Door leaf blown open
        b.mat(MAT_WOOD);
        b.bx_rot(v3(s * 3.9, 2.4, -2.2), v3(0.22, 4.8, 3.6), Quat::from_rotation_y(-s * 0.22), srgb(0.30, 0.21, 0.13));
        b.mat(MAT_STONE);
    }
    b.mat(MAT_PAINT);
    b.bx(v3(0.0, 7.4, 1.56), v3(4.6, 1.2, 0.08), srgb(0.46, 0.12, 0.09));
    b.finish()
}

/// Concrete barracks with its door on +Z.
pub fn barracks() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let (w, h, d) = (BARRACKS.x, BARRACKS.y, BARRACKS.z);
    let (skin, trim, dark) = (srgb(0.60, 0.60, 0.48), srgb(0.40, 0.44, 0.33), srgb(0.06, 0.07, 0.07));
    b.bx(v3(0.0, h * 0.5 - 0.5, 0.0), v3(w, h + 1.0, d), skin);
    b.rbox(v3(0.0, h + 0.12, 0.0), v3(w + 0.9, 0.35, d + 0.9), 0.08, trim);
    b.bx(v3(0.0, 0.55, d * 0.5 + 0.02), v3(w, 1.1, 0.08), trim);
    b.bx(v3(0.0, 1.35, d * 0.5 + 0.04), v3(2.2, 2.7, 0.10), dark);
    b.rbox(v3(0.0, 2.95, d * 0.5 + 0.7), v3(3.4, 0.2, 1.5), 0.05, trim);
    for x in [-7.0f32, -4.4, 4.4, 7.0] {
        for s in [-1.0f32, 1.0] {
            b.bx(v3(x, 2.7, s * (d * 0.5 + 0.02)), v3(1.4, 1.2, 0.08), dark);
            b.bx(v3(x, 2.05, s * (d * 0.5 + 0.10)), v3(1.7, 0.14, 0.22), trim);
        }
    }
    // Sandbags, a water tank and an antenna on the roof
    b.mat(MAT_CLOTH);
    for k in 0..9 {
        b.blob(v3(-6.0 + k as f32 * 0.8, h + 0.5, d * 0.5 - 0.5), v3(0.45, 0.22, 0.28), 2.6, Quat::IDENTITY, 8, srgb(0.52, 0.46, 0.32));
        b.blob(v3(-5.6 + k as f32 * 0.8, h + 0.85, d * 0.5 - 0.5), v3(0.45, 0.20, 0.28), 2.6, Quat::IDENTITY, 8, srgb(0.50, 0.44, 0.30));
    }
    b.mat(MAT_PAINT);
    b.cyl(v3(5.6, h + 0.3, -1.6), v3(5.6, h + 2.2, -1.6), 1.1, 1.1, 14, srgb(0.36, 0.42, 0.32));
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(2.4, h, -2.4), v3(2.4, h + 6.5, -2.4), 0.08, 0.04, 6, srgb(0.30, 0.31, 0.30));
    for y in [3.4f32, 4.8, 6.0] {
        b.bx(v3(2.4, h + y, -2.4), v3(1.8 - y * 0.18, 0.05, 0.05), srgb(0.30, 0.31, 0.30));
    }
    b.finish()
}

/// Steel beach obstacle, 1.5 m high.
pub fn hedgehog() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let rust = srgb(0.38, 0.22, 0.14);
    for (k, dir) in [v3(0.75, 0.62, 0.30), v3(-0.72, 0.62, 0.38), v3(0.02, 0.62, -0.80)].into_iter().enumerate() {
        let q = Quat::from_rotation_arc(Vec3::Z, dir.normalize());
        for y in [-0.09f32, 0.09] {
            b.bx_rot(v3(0.0, 0.68, 0.0) + q * v3(0.0, y, 0.0), v3(0.20, 0.03, 2.3), q, mul_rgb(rust, 0.9 + 0.1 * k as f32));
        }
        b.bx_rot(v3(0.0, 0.68, 0.0), v3(0.03, 0.18, 2.3), q, rust);
    }
    b.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_island_is_level_in_the_fort_and_dry_where_people_walk() {
        for i in -60..=60 {
            for j in -60..=60 {
                let p = Vec2::new(i as f32 * 3.4, j as f32 * 3.4);
                let q = footing(p, 0.4);
                assert!(land(q.x, q.y) > 0.0, "{p} -> {q}");
                assert!(footing(q, 0.4).distance(q) < 1e-3);
                assert!(height(p.x, p.y) <= MAX_HEIGHT);
                if p.abs().max_element() < FORT + 2.0 {
                    assert!((land(p.x, p.y) - YARD_H).abs() < 0.02, "{p}: {}", land(p.x, p.y));
                }
            }
        }
        // The edge of the mesh hides under the bottom of the sea.
        for k in -25..=25 {
            assert!(land(k as f32 * 10.0, SIZE * 0.5) < -17.0 && land(SIZE * 0.5, k as f32 * 10.0) < -17.0);
        }
    }
}
