//! LOST VALLEY: a clearing in the jungle, a river to wade and a temple. Dinosaurs come from the trees.
use glam::{Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use super::{push_prop, push_visual, StaticProp, World};
use crate::engine::mesh::jungle::{river, SIZE, TEMPLE};
use crate::engine::types::{MapId, MeshId};
use crate::game::insertion::Insertion;

const ARENA: f32 = 84.0;
const TEMPLE_AT: Vec2 = Vec2::new(-36.0, 34.0);

pub(super) fn generate() -> World {
    let mut rng = StdRng::seed_from_u64(0x0D14_05A0_12E5);
    let tau = std::f32::consts::TAU;
    let mut props: Vec<StaticProp> = Vec::with_capacity(900);
    let clear = |p: Vec2, r: f32| {
        // The opening is filmed from behind the first ship.
        let camera = p.x.abs() < 15.0 && p.y > -38.0 && p.y < 0.0 && r > 0.0;
        !camera && Insertion::pads(MapId::Jungle).iter().all(|q| q.distance(p) > 14.0 + r) && (p - TEMPLE_AT).abs().max_element() > TEMPLE.0 * 0.5 + 3.5 + r
    };

    push_visual(&mut props, MeshId::RiverWater, Vec3::ZERO, glam::Quat::IDENTITY, Vec3::ONE, [1.0; 4]);
    if let Some(p) = props.last_mut() {
        p.center = Vec3::new(27.0, 0.0, 0.0);
        p.radius = SIZE * 0.55;
    }
    push_prop(&mut props, MeshId::Temple, TEMPLE_AT, 0.0, Vec3::ONE, [1.0; 4], Some(Vec3::new(TEMPLE.0, TEMPLE.1 * TEMPLE.2 as f32, TEMPLE.0)), true);
    if let Some(p) = props.last_mut() {
        p.radius = 18.0;
    }

    // Trees: spaced on a jittered grid, so paths of several meters stay open between the trunks.
    let half = SIZE * 0.5 - 4.0;
    let step = 8.6;
    let n = (half * 2.0 / step) as i32;
    for i in 0..n {
        for j in 0..n {
            let p = Vec2::new(-half + (i as f32 + rng.gen_range(0.15..0.85)) * step, -half + (j as f32 + rng.gen_range(0.15..0.85)) * step);
            let (s, tint, yaw) = (rng.gen_range(0.8..1.25), rng.gen_range(0.85..1.15), rng.gen_range(0.0..tau));
            let inside = p.abs().max_element() < ARENA + 2.0;
            if !clear(p, 2.0) || river(p.x, p.y) < 6.5 || inside && rng.gen_bool(0.22) {
                continue;
            }
            let palm = river(p.x, p.y) < 15.0 || rng.gen_bool(0.25);
            let (mesh, trunk) = if palm { (MeshId::Palm, 0.5) } else { (MeshId::JungleTree, 0.95) };
            push_prop(&mut props, mesh, p, yaw, Vec3::splat(s), [tint, tint, tint * 0.94, 1.0], inside.then_some(Vec3::new(trunk * s, 6.0, trunk * s)), inside);
            if let Some(prop) = props.last_mut() {
                let (mid, r) = if palm { (4.0, 5.2) } else { (7.0, 8.2) };
                prop.center.y = prop.transform.position.y + mid * s;
                prop.radius = r * s;
            }
        }
    }
    // Undergrowth
    for _ in 0..950 {
        let p = Vec2::new(rng.gen_range(-ARENA..ARENA), rng.gen_range(-ARENA..ARENA));
        if p.length() < 7.0 || !clear(p, -7.0) || river(p.x, p.y) < 5.5 {
            continue;
        }
        let (s, tint) = (rng.gen_range(0.8..1.7), rng.gen_range(0.8..1.2));
        push_prop(&mut props, MeshId::Fern, p, rng.gen_range(0.0..tau), Vec3::splat(s), [tint, tint, tint, 1.0], None, false);
    }
    // Rocks and fallen walls: cover around the clearing
    for k in 0..34 {
        let p = Vec2::from_angle(k as f32 * 2.399) * rng.gen_range(18.0..74.0);
        let s = rng.gen_range(0.9..1.7);
        if clear(p, 1.5) && river(p.x, p.y) > 3.0 {
            push_prop(&mut props, MeshId::Rock, p, rng.gen_range(0.0..tau), Vec3::splat(s), [0.72, 0.80, 0.62, 1.0], Some(Vec3::new(1.6, 1.2, 1.6) * s), true);
        }
    }
    for (x, z, yaw) in [(-18.0, 20.0, 0.3), (-22.0, 14.0, 1.4), (-20.0, 47.0, -0.2), (-50.0, 18.0, 0.1), (13.0, 20.0, 1.2), (-17.0, -18.0, 0.7)] {
        push_prop(&mut props, MeshId::RuinWall, Vec2::new(x, z), yaw, Vec3::ONE, [0.72, 0.78, 0.62, 1.0], Some(Vec3::new(3.6, 2.4, 1.2)), true);
    }
    // What is left of an expedition
    for (x, z, yaw) in [(-9.0, 12.5, 0.2), (-10.6, 11.4, -0.4), (10.0, -14.5, 0.8)] {
        push_prop(&mut props, MeshId::Crate, Vec2::new(x, z), yaw, Vec3::ONE, [0.80, 0.84, 0.62, 1.0], Some(Vec3::new(1.4, 1.2, 1.4)), true);
    }

    World::finalize(props, ARENA, MapId::Jungle, [1.0; 4])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::mesh::{set_ground_profile, GroundProfile};

    #[test]
    fn dinosaurs_reach_the_clearing_from_every_side() {
        set_ground_profile(GroundProfile::Jungle);
        super::super::assert_reachable(&World::generate(MapId::Jungle));
    }
}
