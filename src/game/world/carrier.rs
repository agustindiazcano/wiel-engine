//! OPEN SEA: an aircraft carrier with three aircraft, an assault boat alongside and three islands.
//! Nobody attacks here: it is the place to fly, sail and measure performance.
use glam::{Quat, Vec2, Vec3};

use super::{push_prop, push_visual, StaticProp, World};
use crate::engine::math::Aabb;
use crate::engine::mesh::carrier::{DECK_H, ISLETS, TOWER, TOWER_H};
use crate::engine::mesh::terrain_height;
use crate::engine::types::{MapId, MeshId};

/// How far the vehicles can go.
pub const ARENA: f32 = 620.0;
/// Covers the deck and the islands.
const WALK: f32 = 240.0;

pub(super) fn generate() -> World {
    let mut props: Vec<StaticProp> = Vec::with_capacity(220);
    push_visual(&mut props, MeshId::Carrier, Vec3::ZERO, Quat::IDENTITY, Vec3::ONE, [1.0; 4]);
    if let Some(p) = props.last_mut() {
        p.radius = 150.0;
        // The tower is the only part that is not ground.
        p.collider = Some(Aabb { min: Vec3::new(TOWER[0], DECK_H, TOWER[2]), max: Vec3::new(TOWER[1], DECK_H + TOWER_H, TOWER[3]) });
        p.blocks_bullets = true;
    }
    push_visual(&mut props, MeshId::Seabed, Vec3::ZERO, Quat::IDENTITY, Vec3::ONE, [1.0; 4]);
    if let Some(p) = props.last_mut() {
        p.radius = 2400.0;
    }
    for (c, s) in ISLETS {
        push_visual(&mut props, MeshId::Islet, Vec3::new(c.x, 0.0, c.y), Quat::IDENTITY, Vec3::splat(s), [1.0; 4]);
        if let Some(p) = props.last_mut() {
            p.radius = 106.0 * s;
        }
    }

    // Fighters parked along the starboard edge, on the port extension and by the bow
    let parked = [
        (-16.0, -36.0, 1.05), (-16.0, -50.0, 1.05), (-16.0, -64.0, 1.05), (-16.0, -78.0, 1.05), (-16.0, -120.0, 1.05),
        (-16.0, 70.0, 1.05), (-16.0, 84.0, 1.05), (-16.0, 98.0, 1.05), (34.0, -84.0, -1.2), (34.0, -70.0, -1.2), (34.0, -56.0, -1.2), (17.0, 84.0, -1.05), (17.0, 98.0, -1.05),
    ];
    for (x, z, yaw) in parked {
        push_prop(&mut props, MeshId::Jet, Vec2::new(x, z), yaw, Vec3::ONE, [1.0; 4], Some(Vec3::new(3.0, 3.6, 13.0)), true);
        if let Some(prop) = props.last_mut() {
            prop.radius = 9.0;
        }
    }
    // Stores next to the tower
    for (x, z, yaw) in [(-18.0, 24.0, 0.1), (-15.9, 23.7, -0.2), (-16.4, 26.0, 0.5), (-18.4, -24.0, 0.3), (18.5, -104.0, 0.2), (20.2, -103.0, -0.1), (19.0, 70.0, 0.0)] {
        push_prop(&mut props, MeshId::Crate, Vec2::new(x, z), yaw, Vec3::ONE, [0.62, 0.68, 0.62, 1.0], Some(Vec3::new(1.4, 1.2, 1.4)), true);
    }
    for (x, z) in [(-15.0, -23.4), (-14.2, -24.0), (-15.1, -24.6), (19.0, -101.2), (-20.6, 23.6)] {
        push_prop(&mut props, MeshId::Barrel, Vec2::new(x, z), 0.0, Vec3::new(0.68, 1.0, 0.68), [0.55, 0.16, 0.12, 1.0], Some(Vec3::new(0.68, 1.0, 0.68)), true);
    }
    // The islands: palms and rocks around a clear landing spot
    for (n, (c, scale)) in ISLETS.into_iter().enumerate() {
        for k in 0..(34.0 * scale) as i32 {
            let a = k as f32 * 2.399 + n as f32;
            let p = c + Vec2::from_angle(a) * (25.5 + (k * 5 % 7) as f32 * 1.1) * scale;
            let s = 0.8 + (k * 7 % 5) as f32 * 0.12;
            if k % 4 == 0 {
                push_prop(&mut props, MeshId::Rock, p, a, Vec3::splat(s), [0.95, 0.92, 0.86, 1.0], Some(Vec3::new(1.6, 1.2, 1.6) * s), true);
            } else if terrain_height(p.x, p.y) > 0.5 {
                push_prop(&mut props, MeshId::Palm, p, a, Vec3::splat(s), [1.05, 1.05, 0.95, 1.0], Some(Vec3::new(0.5, 5.0, 0.5)), true);
                if let Some(prop) = props.last_mut() {
                    prop.center.y = prop.transform.position.y + 4.0 * s;
                    prop.radius = 5.2 * s;
                }
            }
        }
        for k in 0..(26.0 * scale) as i32 {
            let a = k as f32 * 2.399 + 0.7;
            let p = c + Vec2::from_angle(a) * (19.0 + (k * 3 % 8) as f32 * 1.3) * scale;
            if terrain_height(p.x, p.y) > 1.4 {
                push_prop(&mut props, MeshId::Fern, p, a, Vec3::splat(1.0 + (k % 3) as f32 * 0.3), [1.0; 4], None, false);
            }
        }
    }

    let mut world = World::finalize(props, ARENA, MapId::Carrier, [1.0; 4]);
    world.walk_half = WALK;
    world
}
