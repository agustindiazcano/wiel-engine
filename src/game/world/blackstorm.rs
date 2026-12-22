//! BLACKSTORM FRONT: the last human line on a scorched plain, facing the machine city to the north.
//! Wrecked armour burns in the dark after the sky is blotted out; machines advance from the north arc.
use glam::{Quat, Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use super::{push_prop, push_visual, NeonSign, SpillLight, StaticProp, World};
use crate::engine::mesh::terrain_height;
use crate::engine::types::{MapId, MeshId};

/// Machine-city skyline position (north), also used by the cinematic camera.
pub const MACHINE_CITY_Z: f32 = 118.0;

pub(super) fn generate() -> World {
    let mut rng = StdRng::seed_from_u64(0xB1AC_5708_3099);
    let mut props: Vec<StaticProp> = Vec::with_capacity(320);
    let mut signs = Vec::with_capacity(16);
    let mut spill = Vec::with_capacity(12);
    let arena = 52.0;
    let tau = std::f32::consts::TAU;

    // 1. Human trench line north of the spawn, with gaps every few bags for counter-attacks.
    for row in [5.5_f32, -9.0] {
        let mut x = -17.0;
        let mut k = 0;
        while x <= 17.0 {
            if k % 4 != 2 {
                let tint = rng.gen_range(0.62..0.78);
                push_prop(&mut props, MeshId::Sandbag, Vec2::new(x, row + (x * 0.21).sin() * 0.6), rng.gen_range(-0.08..0.08), Vec3::ONE, [tint, tint * 0.96, tint * 0.9, 1.0], Some(Vec3::new(2.3, 1.0, 0.82)), false);
            }
            x += 2.35;
            k += 1;
        }
    }
    for (p, yaw) in [(Vec2::new(-5.5, -2.5), 0.3_f32), (Vec2::new(6.0, -3.0), -0.2)] {
        push_prop(&mut props, MeshId::Crate, p, yaw, Vec3::ONE, [0.55, 0.58, 0.50, 1.0], Some(Vec3::new(1.4, 1.2, 1.4)), true);
    }

    // 2. Burning armour: wrecked tanks of the failed assault, each with a flickering fire + spill light.
    let tanks = [
        (Vec2::new(-14.0, 18.0), 0.4_f32),
        (Vec2::new(12.0, 24.0), -0.6),
        (Vec2::new(26.0, 6.0), 1.9),
        (Vec2::new(-28.0, -6.0), -1.2),
        (Vec2::new(2.0, 34.0), 2.8),
        (Vec2::new(-20.0, 36.0), 0.9),
        (Vec2::new(32.0, 30.0), -2.2),
        (Vec2::new(18.0, -24.0), 0.2),
    ];
    for (p, yaw) in tanks {
        push_prop(&mut props, MeshId::TankWreck, p, yaw, Vec3::ONE, [0.85, 0.85, 0.82, 1.0], Some(Vec3::new(3.6, 2.2, 7.0)), true);
        let y = terrain_height(p.x, p.y);
        let fire = Vec3::new(p.x + rng.gen_range(-0.8..0.8), y + 2.6, p.y + rng.gen_range(-0.8..0.8));
        for (k, h) in [(0, 2.4_f32), (1, 1.4)] {
            let pos = fire + Vec3::new(k as f32 * 0.6 - 0.3, h * 0.3, 0.0);
            push_visual(&mut props, MeshId::Particle, pos, Quat::from_rotation_y(rng.gen_range(0.0..tau)), Vec3::new(1.0, h, 1.0), [1.0, 0.42, 0.08, 3.2]);
            let idx = props.len() - 1;
            props[idx].dynamic = true;
            signs.push(NeonSign { prop: idx, colors: [[1.0, 0.30, 0.04], [1.0, 0.70, 0.20]], rate: rng.gen_range(2.2..3.6), phase: rng.gen_range(0.0..1.0) });
        }
        spill.push(SpillLight { pos: fire + Vec3::Y * 1.5, color: [1.0, 0.45, 0.12], radius: 14.0, intensity: 2.2 });
    }

    // 3. Craters (flat scorched discs) and shattered concrete.
    for _ in 0..26 {
        let a = rng.gen_range(0.0..tau);
        let d = rng.gen_range(9.0..48.0);
        let p = Vec2::new(a.cos() * d, a.sin() * d);
        let r = rng.gen_range(2.5..6.5);
        let y = terrain_height(p.x, p.y);
        push_visual(&mut props, MeshId::Cylinder, Vec3::new(p.x, y + 0.02, p.y), Quat::IDENTITY, Vec3::new(r, 0.04, r), [0.05, 0.045, 0.04, 1.0]);
        push_visual(&mut props, MeshId::Cylinder, Vec3::new(p.x, y + 0.035, p.y), Quat::IDENTITY, Vec3::new(r * 0.55, 0.04, r * 0.55), [0.02, 0.018, 0.016, 1.0]);
    }
    for i in 0..9 {
        let a = i as f32 / 9.0 * tau + 0.4;
        let d = rng.gen_range(20.0..34.0);
        let p = Vec2::new(a.cos() * d, a.sin() * d);
        push_prop(&mut props, MeshId::RuinWall, p, a + rng.gen_range(-0.5..0.5), Vec3::new(rng.gen_range(1.0..1.4), rng.gen_range(0.9..1.3), 1.0), [0.42, 0.40, 0.38, 1.0], Some(Vec3::new(4.4, 2.6, 0.72)), true);
    }

    // 4. Dead tree line framing the arena (inner ring collides).
    for i in 0..44 {
        let a = i as f32 / 44.0 * tau + rng.gen_range(-0.04..0.04);
        let d = rng.gen_range(45.0..56.0);
        let p = Vec2::new(a.cos() * d, a.sin() * d);
        let inside = p.x.abs() < arena + 1.0 && p.y.abs() < arena + 1.0;
        let s = rng.gen_range(0.9..1.4);
        let col = inside.then_some(Vec3::new(0.8, 5.5, 0.8));
        push_prop(&mut props, MeshId::Tree, p, rng.gen_range(0.0..tau), Vec3::splat(s), [0.55, 0.52, 0.50, 1.0], col, inside);
    }

    // 5. The machine city on the northern horizon (no colliders, beyond the arena).
    for i in 0..11 {
        let x = -84.0 + i as f32 * 16.8 + rng.gen_range(-4.0..4.0);
        let z = MACHINE_CITY_Z + rng.gen_range(-8.0..16.0) + (x.abs() * 0.12);
        let s = rng.gen_range(0.7..1.35) * if x.abs() < 20.0 { 1.4 } else { 1.0 };
        push_visual(&mut props, MeshId::MachineSpire, Vec3::new(x, terrain_height(x, z) - 1.0, z), Quat::from_rotation_y(rng.gen_range(0.0..tau)), Vec3::new(0.62 * s, s, 0.62 * s), [0.9, 0.9, 0.95, 1.0]);
        let idx = props.len() - 1;
        props[idx].radius = 60.0 * s;
        props[idx].center += Vec3::Y * 30.0 * s;
    }

    let mut world = World::finalize(props, arena, MapId::Blackstorm, [1.0, 1.0, 1.0, 1.0]);
    // The machines come from the north arc and the flanks.
    world.spawn_points = vec![
        Vec2::new(-40.0, 46.0),
        Vec2::new(-20.0, 49.0),
        Vec2::new(0.0, 49.0),
        Vec2::new(20.0, 49.0),
        Vec2::new(40.0, 46.0),
        Vec2::new(49.0, 22.0),
        Vec2::new(-49.0, 22.0),
    ];
    world.signs = signs;
    world.spill_lights = spill;
    world
}
