//! ANTARCTICA: a research station that stopped answering, between dunes, seracs and a frozen lake.
use glam::{Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use super::{push_prop, SpillLight, StaticProp, World};
use crate::engine::mesh::antarctica::{lake, MODULE};
use crate::engine::mesh::terrain_height;
use crate::engine::types::{MapId, MeshId};
use crate::game::insertion::Insertion;

const ARENA: f32 = 84.0;
const STATION: Vec2 = Vec2::new(-26.0, 38.0);

pub(super) fn generate() -> World {
    let mut rng = StdRng::seed_from_u64(0xA27A_2C71_CA00);
    let tau = std::f32::consts::TAU;
    let quarter = std::f32::consts::FRAC_PI_2;
    let mut props: Vec<StaticProp> = Vec::with_capacity(360);
    let mut spill = Vec::with_capacity(8);
    let clear = |p: Vec2| {
        let camera = p.x.abs() < 14.0 && p.y > -38.0 && p.y < 0.0;
        !camera && Insertion::pads(MapId::Antarctica).iter().all(|q| q.distance(p) > 15.0) && p.distance(STATION) > 25.0
    };

    // 1. Station: four modules around a yard, the dome, tanks and stores
    for (x, z, turned) in [(-11.0, 0.0, false), (11.0, 2.0, false), (0.0, 14.0, true), (-1.0, -13.0, true)] {
        let p = STATION + Vec2::new(x, z);
        let size = if turned { Vec3::new(MODULE.z, MODULE.y, MODULE.x) } else { MODULE };
        let yaw = match (turned, x > 0.0) {
            (true, _) => if z > 0.0 { -quarter } else { quarter },
            (false, right) => if right { std::f32::consts::PI } else { 0.0 },
        };
        push_prop(&mut props, MeshId::IceModule, p, yaw, Vec3::ONE, [1.0; 4], Some(size), true);
        if let Some(prop) = props.last_mut() {
            prop.radius = 9.0;
        }
        spill.push(SpillLight { pos: Vec3::new(p.x, terrain_height(p.x, p.y) + 3.0, p.y) + Vec3::new(-x, 0.0, -z).normalize_or_zero() * 4.5, color: [1.0, 0.70, 0.36], radius: 15.0, intensity: 1.5 });
    }
    push_prop(&mut props, MeshId::Radome, STATION + Vec2::new(16.0, 17.0), 0.0, Vec3::ONE, [1.0; 4], Some(Vec3::new(4.8, 7.0, 4.8)), true);
    if let Some(prop) = props.last_mut() {
        prop.radius = 7.6;
    }
    for (x, z, yaw, tint) in [(-20.0, -10.0, 0.0, [0.86, 0.36, 0.20, 1.0]), (-20.0, -6.5, 0.0, [0.30, 0.46, 0.66, 1.0]), (19.0, -10.0, 0.0, [0.84, 0.84, 0.80, 1.0])] {
        push_prop(&mut props, MeshId::Container, STATION + Vec2::new(x, z), yaw, Vec3::ONE, tint, Some(Vec3::new(6.4, 2.6, 2.6)), true);
    }
    for k in 0..9 {
        let p = STATION + Vec2::new(-4.0 + (k % 5) as f32 * 0.95, 4.0 + (k / 5) as f32);
        push_prop(&mut props, MeshId::Barrel, p, 0.0, Vec3::new(0.68, 1.0, 0.68), [0.72, 0.24, 0.12, 1.0], Some(Vec3::new(0.68, 1.0, 0.68)), true);
    }
    for (x, z, yaw) in [(5.0, -4.0, 0.3), (6.6, -3.2, -0.2), (4.0, 6.5, 0.9), (-5.0, -5.5, 0.1)] {
        push_prop(&mut props, MeshId::Crate, STATION + Vec2::new(x, z), yaw, Vec3::ONE, [0.95, 0.96, 1.0, 1.0], Some(Vec3::new(1.4, 1.2, 1.4)), true);
    }

    // 2. Cover near the landing area
    for (x, z, yaw) in [(-13.0, 8.0, 0.9), (13.0, 5.0, -0.8), (15.0, -14.0, 0.7), (-15.5, -12.0, -0.6)] {
        push_prop(&mut props, MeshId::Sandbag, Vec2::new(x, z), yaw, Vec3::ONE, [1.25, 1.32, 1.42, 1.0], Some(Vec3::new(2.3, 1.0, 1.6)), false);
    }
    // 3. Seracs and frozen rocks, never on the lake
    for k in 0..64 {
        let p = Vec2::from_angle(k as f32 * 2.399) * (22.0 + 58.0 * ((k as f32 + 0.5) / 64.0).sqrt());
        if !clear(p) || lake(p.x, p.y) < 1.15 {
            continue;
        }
        let s = rng.gen_range(0.6..1.25);
        if k % 5 < 2 {
            push_prop(&mut props, MeshId::Rock, p, rng.gen_range(0.0..tau), Vec3::splat(s * 1.5), [0.62, 0.68, 0.76, 1.0], Some(Vec3::new(1.6, 1.2, 1.6) * s * 1.5), true);
        } else {
            push_prop(&mut props, MeshId::Serac, p, rng.gen_range(0.0..tau), Vec3::splat(s), [1.0; 4], Some(Vec3::new(3.0 * s, 5.0 * s, 2.6 * s)), true);
            if let Some(prop) = props.last_mut() {
                prop.radius = 5.4 * s;
            }
        }
    }
    // 4. Ice wall on the horizon
    for k in 0..90 {
        let a = k as f32 / 90.0 * tau;
        let p = Vec2::from_angle(a) * rng.gen_range(92.0..108.0);
        let s = Vec3::new(rng.gen_range(1.8..3.2), rng.gen_range(1.4..3.0), rng.gen_range(1.8..3.2));
        push_prop(&mut props, MeshId::Serac, p, rng.gen_range(0.0..tau), s, [0.96, 0.98, 1.0, 1.0], None, false);
        if let Some(prop) = props.last_mut() {
            prop.radius = 5.4 * s.max_element();
        }
    }

    let mut world = World::finalize(props, ARENA, MapId::Antarctica, [1.0; 4]);
    world.spill_lights = spill;
    world
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::mesh::{set_ground_profile, GroundProfile};

    #[test]
    fn the_infected_reach_the_landing_from_every_side() {
        set_ground_profile(GroundProfile::Antarctica);
        super::super::assert_reachable(&World::generate(MapId::Antarctica));
    }
}
