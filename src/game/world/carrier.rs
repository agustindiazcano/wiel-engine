//! OPEN SEA: an aircraft carrier with two helicopters, an assault boat alongside and a small island.
//! Nobody attacks here: it is the place to fly, sail and measure performance.
use glam::{Quat, Vec2, Vec3};

use super::{push_prop, push_visual, StaticProp, World};
use crate::engine::math::Aabb;
use crate::engine::mesh::carrier::{DECK_H, ISLET, TOWER, TOWER_H};
use crate::engine::mesh::terrain_height;
use crate::engine::types::{MapId, MeshId};

/// How far the vehicles can go.
pub const ARENA: f32 = 320.0;
/// Covers the deck and the island.
const WALK: f32 = 122.0;

pub(super) fn generate() -> World {
    let mut props: Vec<StaticProp> = Vec::with_capacity(96);
    push_visual(&mut props, MeshId::Carrier, Vec3::ZERO, Quat::IDENTITY, Vec3::ONE, [1.0; 4]);
    if let Some(p) = props.last_mut() {
        p.radius = 95.0;
        // The tower is the only part that is not ground.
        p.collider = Some(Aabb { min: Vec3::new(TOWER[0], DECK_H, TOWER[2]), max: Vec3::new(TOWER[1], DECK_H + TOWER_H, TOWER[3]) });
        p.blocks_bullets = true;
    }
    push_visual(&mut props, MeshId::Islet, Vec3::ZERO, Quat::IDENTITY, Vec3::ONE, [1.0; 4]);
    if let Some(p) = props.last_mut() {
        p.center = Vec3::new(ISLET.0.x, 0.0, ISLET.0.y);
        p.radius = ISLET.1 + 3.0;
    }

    // Fighters parked along the starboard edge and on the port extension
    for (x, z, yaw) in [(-11.5, -26.0, 1.05), (-11.5, -39.0, 1.05), (-11.5, -52.0, 1.05), (-11.5, 28.0, 1.05), (21.5, -44.0, -1.2), (21.5, -31.0, -1.2)] {
        let p = Vec2::new(x, z);
        push_prop(&mut props, MeshId::Jet, p, yaw, Vec3::ONE, [1.0, 1.0, 1.0, 1.0], Some(Vec3::new(3.0, 3.6, 13.0)), true);
        if let Some(prop) = props.last_mut() {
            prop.radius = 9.0;
        }
    }
    // Stores next to the tower
    for (x, z, yaw) in [(-13.0, 18.5, 0.1), (-10.9, 18.2, -0.2), (-13.2, -15.6, 0.3), (12.5, -62.0, 0.2), (14.2, -61.0, -0.1)] {
        push_prop(&mut props, MeshId::Crate, Vec2::new(x, z), yaw, Vec3::ONE, [0.62, 0.68, 0.62, 1.0], Some(Vec3::new(1.4, 1.2, 1.4)), true);
    }
    for (x, z) in [(-10.6, -15.0), (-9.8, -15.5), (13.0, -59.4)] {
        push_prop(&mut props, MeshId::Barrel, Vec2::new(x, z), 0.0, Vec3::new(0.68, 1.0, 0.68), [0.55, 0.16, 0.12, 1.0], Some(Vec3::new(0.68, 1.0, 0.68)), true);
    }
    // The island: rocks and a few trees around a clear landing spot
    for k in 0..16 {
        let a = k as f32 * 2.399;
        let d = 14.0 + (k % 4) as f32 * 2.1;
        let p = ISLET.0 + Vec2::from_angle(a) * d;
        let s = 0.8 + (k * 7 % 5) as f32 * 0.14;
        if k % 3 == 0 {
            push_prop(&mut props, MeshId::Rock, p, a, Vec3::splat(s), [0.95, 0.92, 0.86, 1.0], Some(Vec3::new(1.6, 1.2, 1.6) * s), true);
        } else if terrain_height(p.x, p.y) > 0.7 {
            push_prop(&mut props, MeshId::Tree, p, a, Vec3::new(s, s * 1.1, s), [0.95, 1.05, 0.85, 1.0], Some(Vec3::new(0.7, 5.0, 0.7)), true);
        }
    }

    let mut world = World::finalize(props, ARENA, MapId::Carrier, [1.0; 4]);
    world.walk_half = WALK;
    world
}
