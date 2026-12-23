//! FORTRESS ISLAND: a beach, a hill with an old fort full of soldiers and anti-aircraft guns, and
//! the carrier of the landing force on the horizon.
use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Quat, Vec2, Vec3};

use super::{push_prop, push_visual, SpillLight, StaticProp, World};
use crate::game::flak::{Gun, BATTERIES};
use crate::game::ids::{MapId, MeshId};
use crate::game::models::carrier::DECK_H;
use crate::game::models::fortress::{shore, BARRACKS, CARRIER_AT, FORT, TOWER, WALL, YARD_H};
use crate::game::models::terrain_height;

pub const ARENA: f32 = 185.0;
const WALK: f32 = 172.0;
/// Where the player lands.
pub const BEACH: Vec2 = Vec2::new(0.0, -144.0);
/// Landing points of the tiltrotors in the yard.
pub const YARD_PADS: [Vec2; 3] = [Vec2::new(-27.0, 0.0), Vec2::new(0.0, 0.0), Vec2::new(27.0, 0.0)];

pub(super) fn generate() -> World {
    let mut props: Vec<StaticProp> = Vec::with_capacity(420);
    let big = |props: &mut Vec<StaticProp>, mesh, pos: Vec3, radius: f32| {
        push_visual(props, mesh, pos, Quat::IDENTITY, Vec3::ONE, [1.0; 4]);
        if let Some(p) = props.last_mut() {
            p.radius = radius;
        }
    };
    big(&mut props, MeshId::FortressIsle, Vec3::ZERO, 330.0);
    big(&mut props, MeshId::Seabed, Vec3::ZERO, 2400.0);
    big(&mut props, MeshId::Carrier, Vec3::new(CARRIER_AT.x, 0.0, CARRIER_AT.y), 150.0);

    for (x, z, yaw) in [(-16.0, 84.0, 1.05), (-16.0, 98.0, 1.05), (17.0, 84.0, -1.05), (17.0, 98.0, -1.05), (-16.0, -50.0, 1.05), (34.0, -70.0, -1.2), (34.0, -56.0, -1.2)] {
        push_visual(&mut props, MeshId::Jet, Vec3::new(CARRIER_AT.x + x, DECK_H, CARRIER_AT.y + z), Quat::from_rotation_y(yaw), Vec3::ONE, [1.0; 4]);
        if let Some(p) = props.last_mut() {
            p.radius = 9.0;
        }
    }

    // 1. Walls: each side has its towers, and a breach in the west and east ones
    let solid = Vec3::new(WALL.x / 0.88, WALL.y, WALL.z / 0.88);
    let mut wall = |c: Vec2, yaw: f32, stretch: f32| {
        push_prop(&mut props, MeshId::FortWall, c, yaw, Vec3::new(stretch, 1.0, 1.0), [1.0; 4], Some(Vec3::new(solid.x * stretch, solid.y, solid.z)), true);
        if let Some(p) = props.last_mut() {
            p.radius = 7.8;
        }
    };
    for k in 0..7 {
        let at = (k as f32 - 3.0) * (88.0 / 7.0);
        let stretch = 88.0 / 7.0 / WALL.x;
        wall(Vec2::new(at, FORT), 0.0, stretch);
        if k != 3 {
            wall(Vec2::new(FORT, at), FRAC_PI_2, stretch);
            wall(Vec2::new(-FORT, at), -FRAC_PI_2, stretch);
        }
    }
    for s in [-1.0f32, 1.0] {
        for k in 0..3 {
            wall(Vec2::new(s * (13.0 + (k as f32 + 0.5) * (31.0 / 3.0)), -FORT), PI, 31.0 / 3.0 / WALL.x);
        }
    }
    for (x, z) in [(-FORT, -FORT), (FORT, -FORT), (-FORT, FORT), (FORT, FORT), (-9.0, -FORT), (9.0, -FORT)] {
        push_prop(&mut props, MeshId::FortTower, Vec2::new(x, z), 0.0, Vec3::ONE, [1.0; 4], Some(Vec3::new(TOWER.x / 0.88, TOWER.y, TOWER.x / 0.88)), true);
        if let Some(p) = props.last_mut() {
            p.radius = 8.4;
        }
    }
    push_visual(&mut props, MeshId::FortGate, Vec3::new(0.0, YARD_H, -FORT), Quat::from_rotation_y(PI), Vec3::ONE, [1.0; 4]);
    if let Some(p) = props.last_mut() {
        p.center.y += 5.0;
        p.radius = 8.0;
    }
    for s in [-1.0f32, 1.0] {
        for k in 0..7 {
            let p = Vec2::new(s * (FORT - 3.0 + (k % 3) as f32 * 2.6), -4.5 + k as f32 * 1.5);
            push_visual(&mut props, MeshId::Rubble, Vec3::new(p.x, terrain_height(p.x, p.y), p.y), Quat::from_rotation_y(k as f32 * 1.3), Vec3::splat(1.4), [1.15, 1.02, 0.80, 1.0]);
        }
    }

    // 2. Yard: barracks at the back, stores and cover away from the landing points
    for x in [-30.0f32, 0.0, 30.0] {
        push_prop(&mut props, MeshId::FortBarracks, Vec2::new(x, 38.5), PI, Vec3::ONE, [1.0; 4], Some(BARRACKS / Vec3::new(0.88, 1.0, 0.88)), true);
        if let Some(p) = props.last_mut() {
            p.radius = 11.5;
        }
    }
    let crate_box = Some(Vec3::new(1.4, 1.2, 1.4));
    for (x, z, yaw) in [(-16.0, 29.0, 0.2), (-14.4, 29.6, -0.3), (15.0, 29.0, 0.5), (-42.0, -24.0, 0.1), (-42.0, -22.3, 0.0), (42.0, 22.0, 0.4), (41.0, -26.0, 0.8), (12.0, -34.0, 0.3), (-13.0, -33.0, 1.0)] {
        push_prop(&mut props, MeshId::Crate, Vec2::new(x, z), yaw, Vec3::ONE, [0.62, 0.72, 0.46, 1.0], crate_box, true);
    }
    for (x, z) in [(-41.0, 27.0), (-40.2, 27.8), (-41.2, 28.4), (17.5, 30.4), (18.3, 29.8), (40.0, -22.0)] {
        push_prop(&mut props, MeshId::Barrel, Vec2::new(x, z), 0.0, Vec3::new(0.68, 1.0, 0.68), [0.30, 0.36, 0.20, 1.0], Some(Vec3::new(0.68, 1.0, 0.68)), true);
    }
    let bags = Some(Vec3::new(2.3, 1.0, 0.82));
    for (x, z, yaw) in [(-13.5, 20.0, 0.0), (13.5, 20.0, 0.0), (0.0, 25.0, 0.0), (-40.0, 14.0, 0.6), (40.0, 14.0, -0.6), (-14.0, -22.0, 0.0), (14.0, -22.0, 0.0)] {
        push_prop(&mut props, MeshId::Sandbag, Vec2::new(x, z), yaw, Vec3::ONE, [1.0, 0.98, 0.9, 1.0], bags, false);
    }

    // Anti-aircraft guns in rings of sandbags. `Flak` draws the parts that aim.
    for (gun, p, heading) in BATTERIES {
        let (size, ring) = match gun {
            Gun::Twin => (Vec3::new(2.4, 1.5, 2.4), 3.4),
            Gun::Heavy => (Vec3::new(4.0, 2.0, 4.0), 5.2),
            Gun::Rockets => (Vec3::new(2.6, 3.0, 8.4), 0.0),
        };
        push_prop(&mut props, gun.base(), p, heading, Vec3::ONE, [1.0; 4], Some(size), true);
        if let Some(prop) = props.last_mut() {
            prop.radius = 5.4;
        }
        for k in 0..if ring > 0.0 { 6 } else { 0 } {
            // Open at the back
            let a = (k as f32 - 2.5) * 0.76;
            let d = Quat::from_rotation_y(heading + a) * Vec3::Z;
            push_prop(&mut props, MeshId::Sandbag, p + Vec2::new(d.x, d.z) * ring, heading + a, Vec3::ONE, [1.0, 0.98, 0.86, 1.0], bags, false);
        }
    }

    // 3. Trenches of sandbags between the fort and the beach
    for (x, z) in [(-46.0f32, -84.0f32), (-20.0, -90.0), (20.0, -90.0), (46.0, -84.0), (-32.0, -112.0), (33.0, -113.0), (0.0, -104.0), (-70.0, -92.0), (70.0, -92.0)] {
        for k in -1..=1 {
            let yaw = PI + k as f32 * 0.32;
            push_prop(&mut props, MeshId::Sandbag, Vec2::new(x + k as f32 * 2.2, z + (k as f32).abs() * 0.5), yaw, Vec3::new(1.05, 1.1, 1.05), [1.05, 1.0, 0.88, 1.0], Some(Vec3::new(2.3, 1.1, 0.9)), false);
        }
    }
    // 4. Obstacles near the water, with lanes to land and advance
    for k in 0..26 {
        let x = -86.0 + k as f32 * 6.9;
        let lane = [-34.0f32, 0.0, 34.0].iter().any(|l| (x - l).abs() < 9.5);
        if lane {
            continue;
        }
        let z = -shore(Vec2::new(x, -150.0)) * (1.0 - (x / 165.0).powi(2)).max(0.1).sqrt() + 13.0 + (k * 5 % 3) as f32 * 2.0;
        push_prop(&mut props, MeshId::Hedgehog, Vec2::new(x, z), k as f32 * 0.9, Vec3::ONE, [1.0; 4], Some(Vec3::new(1.5, 1.4, 1.5)), false);
    }
    for (x, z, yaw) in [(-60.0, -122.0, 0.1), (-54.5, -121.4, 0.0), (58.0, -122.0, -0.1), (63.5, -122.8, 0.0)] {
        let y = terrain_height(x, z);
        push_visual(&mut props, MeshId::BarbedWire, Vec3::new(x, y, z), Quat::from_rotation_y(yaw), Vec3::ONE, [1.0; 4]);
        if let Some(p) = props.last_mut() {
            p.radius = 4.0;
        }
    }

    // 5. Palms, ferns and rocks around the hill; the fields of fire stay open
    for k in 0..230 {
        let a = k as f32 * 2.399;
        let r = 84.0 + 56.0 * ((k as f32 + 0.5) / 230.0).sqrt();
        let p = Vec2::from_angle(a) * r;
        let front = p.y < -40.0 && p.x.abs() < 62.0;
        let guns = p.x.abs() > 66.0 && p.y.abs() < 24.0 || p.y > 58.0 && p.x.abs() < 52.0;
        if BATTERIES.iter().any(|b| b.1.distance(p) < 9.0) || front || guns || shore(p) - r < 9.0 {
            continue;
        }
        let s = 0.8 + (k * 7 % 5) as f32 * 0.14;
        match k % 5 {
            0 => push_prop(&mut props, MeshId::Rock, p, a, Vec3::splat(s * 1.4), [0.95, 0.92, 0.86, 1.0], Some(Vec3::new(1.6, 1.2, 1.6) * s * 1.4), true),
            1 | 3 => push_prop(&mut props, MeshId::Fern, p, a, Vec3::splat(s * 1.5), [1.0; 4], None, false),
            _ => {
                push_prop(&mut props, MeshId::Palm, p, a, Vec3::splat(s * 1.2), [1.05, 1.05, 0.95, 1.0], Some(Vec3::new(0.5, 5.0, 0.5)), true);
                if let Some(prop) = props.last_mut() {
                    prop.center.y = prop.transform.position.y + 4.8 * s;
                    prop.radius = 6.2 * s;
                }
            }
        }
    }

    let mut world = World::finalize(props, ARENA, MapId::Fortress, [1.0; 4]);
    world.walk_half = WALK;
    for (x, z) in [(-30.0, 32.0), (0.0, 32.0), (30.0, 32.0), (0.0, -42.0)] {
        world.spill_lights.push(SpillLight { pos: Vec3::new(x, YARD_H + 4.2, z), color: [1.0, 0.72, 0.38], radius: 19.0, intensity: 1.7 });
    }
    // Out of the barracks, through the breaches and from the trenches
    world.spawn_points = vec![
        Vec2::new(0.0, 28.0), Vec2::new(-30.0, 28.0), Vec2::new(30.0, 28.0), Vec2::new(-62.0, 0.0), Vec2::new(62.0, 0.0),
        Vec2::new(-46.0, -80.0), Vec2::new(46.0, -80.0), Vec2::new(-20.0, -86.0), Vec2::new(20.0, -86.0), Vec2::new(0.0, -70.0),
    ];
    world
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::{set_ground_profile, GroundProfile};
    use crate::game::nav::Nav;

    #[test]
    fn the_garrison_reaches_the_beach_and_the_pads_are_clear() {
        set_ground_profile(GroundProfile::Fortress);
        let world = World::generate(MapId::Fortress);
        let mut nav = Nav::new(&world);
        for from in &world.spawn_points {
            let mut p = world.resolve_circle(*from, 0.75);
            for _ in 0..3200 {
                p = world.resolve_circle(p + nav.steer(p, BEACH) * 0.1, 0.42);
            }
            assert!(p.distance(BEACH) < 2.0, "from {from}: stuck at {p}");
        }
        for pad in YARD_PADS {
            for k in 0..16 {
                let p = pad + Vec2::from_angle(k as f32 * 0.3927) * 12.0;
                assert!(world.resolve_circle(p, 1.0).distance(p) < 1e-3, "{p} is taken");
            }
        }
    }
}
