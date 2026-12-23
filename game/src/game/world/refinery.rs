//! LV-2 REFINERY: landing pad, process units and a warehouse full of containers inside a crater.
//! The sets of the opening (hangar and colony) are far away in the same world.

use glam::{Quat, Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use super::{Siren, SirenKind, SpillLight, StaticProp, World};
use toaster_engine::math::{Aabb, Transform};
use crate::game::models::refinery::{HALL, HALL_H, WALL, WALLS};
use crate::game::models::terrain_height;
use toaster_engine::types::InstanceRaw;
use crate::game::ids::{MapId, MeshId};

/// Pad of our dropship (nose to -Z, ramp toward the warehouse) and end of its ramp.
pub const PAD: Vec2 = Vec2::new(0.0, -34.0);
pub const RAMP: Vec2 = Vec2::new(0.0, -25.8);
/// Center of the warehouse.
pub const WAREHOUSE: Vec2 = Vec2::new(0.0, 20.0);
/// Doors of the two shelters next to the pad.
pub const HABITAT_DOORS: [Vec2; 2] = [Vec2::new(-24.0, -26.0), Vec2::new(24.0, -24.0)];
/// Spawn points that are containers of the warehouse (the first ones of the list).
pub const BREACHES: usize = 4;

/// Sets of the opening.
pub const HANGAR_AT: Vec3 = Vec3::new(0.0, 600.0, 0.0);
pub const COLONY_AT: Vec3 = Vec3::new(600.0, 0.0, 0.0);
pub const COLONY_PAD: Vec3 = Vec3::new(626.0, 0.0, -2.0);

/// Whether a point is inside the warehouse.
pub fn inside(p: Vec2) -> bool {
    let d = (p - WAREHOUSE).abs();
    d.x < HALL.0 && d.y < HALL.1
}

struct Set {
    props: Vec<StaticProp>,
}

impl Set {
    /// Model standing at `pos`, culled by a sphere of `radius` around its middle at `mid` meters.
    fn put(&mut self, mesh: MeshId, pos: Vec3, yaw: f32, tint: [f32; 3], mid: f32, radius: f32) -> &mut StaticProp {
        let rotation = Quat::from_rotation_y(yaw);
        let color = [tint[0], tint[1], tint[2], 1.0];
        self.props.push(StaticProp {
            mesh,
            transform: Transform { position: pos, rotation, scale: Vec3::ONE },
            color,
            instance: InstanceRaw::new(glam::Mat4::from_rotation_translation(rotation, pos), color),
            center: pos + Vec3::Y * mid,
            radius,
            collider: None,
            blocks_bullets: false,
            dynamic: false,
        });
        self.props.last_mut().expect("just pushed")
    }

    fn at(&mut self, mesh: MeshId, p: Vec2, yaw: f32, tint: [f32; 3], mid: f32, radius: f32) -> &mut StaticProp {
        self.put(mesh, Vec3::new(p.x, terrain_height(p.x, p.y), p.y), yaw, tint, mid, radius)
    }

    /// Obstacle without a model: `size` is (x, height, z).
    fn block(&mut self, p: Vec2, size: Vec3) {
        let half = Vec3::new(size.x * 0.5, 0.0, size.z * 0.5);
        let c = Vec3::new(p.x, 0.0, p.y);
        let prop = self.at(MeshId::Box, p, 0.0, [1.0; 3], 0.0, 0.0);
        prop.transform.scale = Vec3::ZERO;
        prop.blocks_bullets = true;
        prop.collider = Some(Aabb { min: c - half, max: c + half + Vec3::Y * size.y });
    }

    fn solid(&mut self, mesh: MeshId, p: Vec2, yaw: f32, tint: [f32; 3], size: Vec3) {
        let turned = yaw.sin().abs() > 0.7;
        let size = if turned { Vec3::new(size.z, size.y, size.x) } else { size };
        self.at(mesh, p, yaw, tint, size.y * 0.5, size.length() * 0.55 + 0.4);
        self.block(p, size);
    }

    fn container(&mut self, p: Vec2, yaw: f32, tint: [f32; 3], levels: usize) {
        for k in 0..levels {
            let y = terrain_height(p.x, p.y) + 2.6 * k as f32;
            self.put(MeshId::Container, Vec3::new(p.x, y, p.y), yaw + if k % 2 == 1 { std::f32::consts::PI } else { 0.0 }, if k == 0 { tint } else { [0.80, 0.83, 0.84] }, 1.3, 3.7);
        }
        let (long, short) = (6.1, 2.44);
        let turned = yaw.sin().abs() > 0.7;
        self.block(p, Vec3::new(if turned { short } else { long }, 2.6 * levels as f32, if turned { long } else { short }));
    }
}

pub(super) fn generate() -> World {
    let mut rng = StdRng::seed_from_u64(0x0150_7EF1);
    let mut s = Set { props: Vec::with_capacity(420) };
    let quarter = std::f32::consts::FRAC_PI_2;
    let half = std::f32::consts::PI;
    let (red, blue, green, sand, gray) = ([0.95, 0.30, 0.20], [0.26, 0.50, 0.85], [0.36, 0.66, 0.42], [1.0, 0.78, 0.45], [0.85, 0.88, 0.90]);
    let w = WAREHOUSE;

    // Warehouse
    s.at(MeshId::HallBase, w, 0.0, [1.0; 3], 1.5, 25.0);
    let roof = s.props.len();
    s.at(MeshId::HallTop, w, 0.0, [1.0; 3], 6.5, 25.5);
    for [x0, z0, x1, z1] in WALLS {
        s.block(w + Vec2::new(x0 + x1, z0 + z1) * 0.5, Vec3::new((x1 - x0).max(WALL), HALL_H, (z1 - z0).max(WALL)));
    }
    // Containers: stacks along the walls, islands in the middle, wide aisles
    for (x, z, yaw, tint, n) in [
        (-16.0, -11.6, 0.0, blue, 2),
        (-9.2, -11.6, 0.0, red, 1),
        (16.0, -11.6, 0.0, green, 2),
        (9.2, -11.6, 0.0, sand, 1),
        (-18.2, 4.6, quarter, sand, 2),
        (18.2, 9.0, quarter, blue, 2),
        (-8.4, -4.4, 0.0, gray, 1),
        (8.6, -4.0, 0.0, blue, 2),
        (-8.2, 5.2, 0.0, green, 2),
        (8.4, 5.4, 0.0, red, 1),
        (0.6, 12.2, 0.0, sand, 2),
    ] {
        s.container(w + Vec2::new(x, z), yaw, tint, n);
    }
    // These four hold what comes out later: torn doors face the aisles.
    let mut breaches = Vec::new();
    let mut spawn_points = Vec::new();
    for (x, z, yaw, tint) in [(-15.6, -2.6, 0.0, gray), (15.6, 0.0, half, gray), (-9.6, 12.2, half, red), (10.4, 12.2, 0.0, green)] {
        let p = w + Vec2::new(x, z);
        breaches.push((s.props.len(), s.props.len() + 1));
        s.at(MeshId::Container, p, yaw, tint, 1.3, 3.7);
        s.at(MeshId::ContainerBurst, p, yaw, tint, 1.3, 4.4).transform.scale = Vec3::ZERO;
        s.block(p, Vec3::new(6.1, 2.6, 2.44));
        spawn_points.push(p + Vec2::new(yaw.cos(), -yaw.sin()) * 4.4);
    }
    for (x, z, yaw) in [(-14.0, 0.6, 0.0), (-10.6, 0.6, 0.0), (14.0, -6.8, half), (4.4, 8.6, 0.0), (-3.6, 8.6, 0.0), (13.4, 4.0, half)] {
        s.solid(MeshId::LabStation, w + Vec2::new(x, z), yaw, [1.0; 3], Vec3::new(2.4, 1.1, 0.9));
    }
    for (x, z) in [(-4.4, -8.6), (-12.6, -8.6), (12.4, -8.4), (18.0, -5.0), (-18.4, 10.6), (4.4, 1.0), (-4.2, 0.8)] {
        let p = w + Vec2::new(x, z);
        s.solid(MeshId::Crate, p, 0.0, [0.92; 3], Vec3::new(1.4, 1.2, 1.4));
        s.at(MeshId::Barrel, p + Vec2::new(1.3, 0.4), 0.0, [1.0, 0.8, 0.5], 0.5, 1.0).transform.scale = Vec3::ONE;
    }

    // Process units
    for (x, z) in [(-38.0, -14.0), (-38.0, 0.0), (-38.0, 14.0), (39.0, 30.0)] {
        s.solid(MeshId::StorageTank, Vec2::new(x, z), 0.0, [1.0; 3], Vec3::new(9.4, 8.5, 9.4));
    }
    for (x, z, yaw) in [(32.0, -16.0, 0.0), (40.0, -8.0, 2.1), (33.0, 0.0, 4.0), (-34.0, 32.0, 1.0)] {
        s.at(MeshId::Column, Vec2::new(x, z), yaw, [1.0; 3], 11.5, 13.0);
        s.block(Vec2::new(x, z), Vec3::new(4.4, 20.0, 4.4));
    }
    for (x, z) in [(44.0, -38.0), (-46.0, 42.0)] {
        s.at(MeshId::Flare, Vec2::new(x, z), 0.0, [1.0; 3], 14.0, 16.0);
        s.block(Vec2::new(x, z), Vec3::new(1.2, 20.0, 1.2));
    }
    for (x, z, yaw) in [(14.0, -13.0, 0.0), (26.0, -9.0, 0.0), (-13.5, -13.0, 0.0), (-25.6, -13.0, 0.0), (28.0, 14.0, quarter), (-28.0, 12.0, quarter), (28.0, 27.0, quarter)] {
        let p = Vec2::new(x, z);
        s.at(MeshId::PipeRack, p, yaw, [1.0; 3], 2.6, 7.2);
        for along in [-5.6f32, 0.0, 5.6] {
            for side in [-1.25f32, 1.25] {
                let o = if yaw == 0.0 { Vec2::new(along, side) } else { Vec2::new(side, along) };
                s.block(p + o, Vec3::new(0.4, 5.0, 0.4));
            }
        }
    }
    s.at(MeshId::LandingPad, PAD, 0.0, [1.0; 3], 0.0, 11.5);
    s.block(PAD - Vec2::Y * 0.4, Vec3::new(4.2, 4.5, 11.0));
    for x in [-5.1f32, 5.1] {
        s.block(PAD + Vec2::new(x, 0.6), Vec3::new(1.9, 4.0, 5.4));
    }
    for (x, z, yaw) in [(-24.0, -32.0, half), (24.0, -30.0, half), (-24.0, -43.0, half)] {
        s.solid(MeshId::Habitat, Vec2::new(x, z), yaw, [1.0; 3], Vec3::new(12.0, 4.2, 7.0));
    }
    for (x, z, yaw, tint, n) in [
        (-13.0, -19.0, 0.0, red, 1),
        (12.5, -20.0, quarter, green, 1),
        (-9.5, -2.0, quarter, blue, 1),
        (10.0, -3.0, 0.3, gray, 1),
        (-24.5, 0.0, quarter, sand, 2),
        (18.0, -36.0, quarter, blue, 1),
        (-16.0, 40.0, 0.0, green, 2),
        (6.0, 41.0, 0.0, red, 1),
        (24.0, 41.0, 0.0, gray, 2),
    ] {
        s.container(Vec2::new(x, z), yaw, tint, n);
    }
    for _ in 0..26 {
        let p = Vec2::new(rng.gen_range(-46.0..46.0), rng.gen_range(-46.0..46.0));
        // Keep the lane from the pad to the gate, the pad and the warehouse clear.
        if p.x.abs() < 6.5 || p.distance(PAD) < 14.0 || inside(p) || (p - w).abs().cmplt(Vec2::new(HALL.0 + 3.0, HALL.1 + 3.0)).all() {
            continue;
        }
        let yaw = rng.gen_range(0..4) as f32 * quarter;
        match rng.gen_range(0..3) {
            0 => s.solid(MeshId::Crate, p, yaw, [0.95; 3], Vec3::new(1.4, 1.2, 1.4)),
            1 => s.solid(MeshId::Barrel, p, yaw, [1.0, 0.75, 0.45], Vec3::new(0.7, 1.0, 0.7)),
            _ => s.solid(MeshId::Sandbag, p, yaw, [0.95; 3], Vec3::new(2.2, 1.0, 0.8)),
        }
    }
    for k in 0..40 {
        let a = k as f32 / 40.0 * std::f32::consts::TAU + rng.gen_range(-0.06..0.06);
        let p = Vec2::from_angle(a) * rng.gen_range(56.0..67.0);
        s.at(MeshId::Rock, p, rng.gen_range(0.0..6.0), [0.95, 0.80, 0.66], 0.6, 2.4);
    }

    // Opening: hangar of the mothership
    s.put(MeshId::Hangar, HANGAR_AT, 0.0, [1.0; 3], 6.0, 38.0);
    // Colony
    let mut colony = |mesh, x: f32, z: f32, yaw: f32, mid: f32, radius: f32| {
        s.put(mesh, COLONY_AT + Vec3::new(x, 0.0, z), yaw, [1.0; 3], mid, radius);
    };
    colony(MeshId::ColonyGround, 0.0, 0.0, 0.0, 0.0, 190.0);
    for (x, z) in [(-14.0, 2.0), (-30.0, 2.0), (-14.0, 22.0), (-30.0, 22.0), (14.0, 22.0), (30.0, 22.0), (-14.0, -36.0), (-30.0, -36.0), (14.0, -36.0), (30.0, -36.0), (-14.0, -16.0), (-46.0, 22.0), (46.0, 22.0), (-46.0, 2.0), (46.0, -36.0), (14.0, 40.0), (-14.0, 40.0)] {
        colony(MeshId::Habitat, x, z, if z > 0.0 { 0.0 } else { half }, 2.2, 7.6);
    }
    for (x, z) in [(-34.0, -16.0), (34.0, 42.0), (-36.0, 44.0)] {
        colony(MeshId::Dome, x, z, 0.0, 4.0, 11.0);
    }
    for (x, z) in [(52.0, 4.0), (52.0, -10.0)] {
        colony(MeshId::StorageTank, x, z, 0.0, 4.5, 8.5);
    }
    colony(MeshId::Column, 48.0, 40.0, 0.0, 11.5, 13.0);
    colony(MeshId::Column, -54.0, -30.0, 1.0, 11.5, 13.0);
    colony(MeshId::LandingPad, COLONY_PAD.x - COLONY_AT.x, COLONY_PAD.z, 0.0, 0.0, 11.5);
    for k in 0..12 {
        let z = -44.0 + k as f32 * 8.0;
        colony(MeshId::StreetLamp, if k % 2 == 0 { -5.4 } else { 5.4 }, z, if k % 2 == 0 { quarter } else { -quarter }, 3.0, 4.5);
    }
    for (x, z) in [(-6.0, -28.0), (7.0, 12.0), (38.0, 11.0)] {
        colony(MeshId::Truck, x, z, 0.4, 1.2, 4.0);
    }
    for (x, z) in [(12.0, -2.0), (12.0, 1.2), (40.0, -14.0), (22.0, -20.0)] {
        colony(MeshId::Container, x, z, 0.0, 1.3, 3.7);
    }

    let mut world = World::finalize(s.props, 52.0, MapId::Refinery, [1.0; 4]);
    spawn_points.extend([Vec2::new(-47.0, 34.0), Vec2::new(47.0, 12.0), Vec2::new(-10.0, 49.0), Vec2::new(16.0, 49.0), Vec2::new(-47.0, -30.0), Vec2::new(48.0, -24.0)]);
    world.spawn_points = spawn_points;
    world.breaches = breaches;
    world.roof = Some(roof);
    let lamp = |x: f32, y: f32, z: f32, color, radius, intensity| SpillLight { pos: Vec3::new(w.x + x, y, w.y + z), color, radius, intensity };
    let warm = [1.0, 0.84, 0.62];
    world.spill_lights = vec![
        lamp(-13.0, 5.6, -6.5, warm, 15.0, 2.0),
        lamp(0.0, 5.6, -5.0, warm, 15.0, 2.0),
        lamp(13.0, 5.6, -6.5, warm, 15.0, 2.0),
        lamp(-13.0, 5.6, 7.5, warm, 15.0, 2.0),
        lamp(0.0, 5.6, 7.0, warm, 15.0, 2.0),
        lamp(13.0, 5.6, 7.5, warm, 15.0, 2.0),
        lamp(0.0, 5.5, -17.0, [1.0, 0.70, 0.40], 13.0, 1.8),
        lamp(0.0, 4.0, -53.0, [0.7, 0.88, 1.0], 14.0, 1.4),
    ];
    // Beacons on top of the lower wall, so they also show with the roof hidden
    let (hx, hz) = (HALL.0 - 0.5, HALL.1 - 0.5);
    for (k, (x, z)) in [(-hx, -9.0), (-hx, 7.0), (hx, -9.0), (hx, 9.0), (-7.0, hz), (7.0, hz), (-5.0, -hz), (5.0, -hz), (-4.6, -HALL.1 - 0.5), (4.6, -HALL.1 - 0.5)].into_iter().enumerate() {
        let pos = Vec3::new(w.x + x, 3.35, w.y + z);
        world.sirens.push(Siren { pos, rot: Quat::IDENTITY, kind: if k % 2 == 0 { SirenKind::Red } else { SirenKind::Orange }, phase: k as f32 * 0.37 });
    }
    world
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::nav::Nav;

    #[test]
    fn every_container_and_the_ramp_reach_the_player() {
        let world = World::generate(MapId::Refinery);
        let mut nav = Nav::new(&world);
        assert!(inside(WAREHOUSE) && !inside(RAMP));
        for &from in world.spawn_points.iter().chain([&(RAMP + Vec2::Y)]) {
            assert!(!nav.is_blocked(from), "{from} is inside a wall");
            for goal in [RAMP, WAREHOUSE + Vec2::new(0.0, -7.0), WAREHOUSE + Vec2::new(-12.0, 9.0)] {
                let mut p = from;
                for _ in 0..1600 {
                    p = world.resolve_circle(p + nav.steer(p, goal) * 0.1, 0.42);
                }
                assert!(p.distance(goal) < 2.0, "from {from} to {goal}: stuck at {p}");
            }
        }
    }
}
