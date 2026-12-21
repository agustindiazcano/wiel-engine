//! NEON SQUARE: a midtown crossing under giant LED signs. The playable area is the cross formed by
//! the avenue (|x| < 13) and the cross street (|z| < 11); the four blocks are solid. Hostiles pour in
//! from the four street ends, past police roadblocks and abandoned ambulances.
use glam::{Quat, Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use super::{push_prop, NeonSign, Siren, SirenKind, SpillLight, StaticProp, World};
use crate::engine::math::{Aabb, Transform};
use crate::engine::mesh::city::{AVE_HALF, PLAZA_HALF_X, PLAZA_Z, SIDEWALK, STREET_HALF};
use crate::engine::mesh::terrain_height;
use crate::engine::types::{InstanceRaw, MapId, MeshId};

const FRAC_PI_2: f32 = std::f32::consts::FRAC_PI_2;
const PI: f32 = std::f32::consts::PI;

const NEON: [[f32; 3]; 8] = [
    [1.0, 0.12, 0.62],
    [0.10, 0.85, 1.0],
    [1.0, 0.72, 0.10],
    [0.35, 1.0, 0.30],
    [1.0, 0.18, 0.10],
    [0.95, 0.95, 1.0],
    [0.55, 0.25, 1.0],
    [1.0, 0.45, 0.05],
];

const FACADES: [[f32; 4]; 5] = [
    [0.62, 0.60, 0.58, 1.0],
    [0.50, 0.46, 0.43, 1.0],
    [0.58, 0.36, 0.30, 1.0],
    [0.38, 0.45, 0.55, 1.0],
    [0.76, 0.72, 0.64, 1.0],
];

/// Mesh footprints (x, height, z) used to scale towers to the requested lot.
fn tower_dims(mesh: MeshId) -> Vec3 {
    match mesh {
        MeshId::TowerTall => Vec3::new(16.0, 54.0, 16.0),
        _ => Vec3::new(14.0, 26.0, 12.0),
    }
}

fn push_raw(props: &mut Vec<StaticProp>, mesh: MeshId, pos: Vec3, rotation: Quat, scale: Vec3, color: [f32; 4], collider: Option<Aabb>, blocks: bool, radius: f32, center: Vec3) -> usize {
    let model = glam::Mat4::from_scale_rotation_translation(scale, rotation, pos);
    props.push(StaticProp {
        mesh,
        transform: Transform { position: pos, rotation, scale },
        color,
        instance: InstanceRaw { model: model.to_cols_array_2d(), color },
        center,
        radius,
        collider,
        blocks_bullets: blocks,
        dynamic: false,
    });
    props.len() - 1
}

/// Tower occupying the exact world rectangle `min..max` (xz) with height `h`.
fn push_tower(props: &mut Vec<StaticProp>, min: Vec2, max: Vec2, h: f32, color: [f32; 4]) {
    let mesh = if h > 34.0 { MeshId::TowerTall } else { MeshId::TowerBlock };
    let dims = tower_dims(mesh);
    let size = Vec3::new(max.x - min.x, h, max.y - min.y);
    let c = (min + max) * 0.5;
    let pos = Vec3::new(c.x, terrain_height(c.x, c.y), c.y);
    // Colliders are handled by the solid block volumes; towers are visual.
    push_raw(props, mesh, pos, Quat::IDENTITY, size / dims, color, None, false, size.length() * 0.5 + 6.0, pos + Vec3::Y * h * 0.5);
}

/// Invisible solid volume (scale zero is skipped by the renderer).
fn push_block(props: &mut Vec<StaticProp>, min: Vec2, max: Vec2) {
    let c = (min + max) * 0.5;
    let aabb = Aabb { min: Vec3::new(min.x, -1.0, min.y), max: Vec3::new(max.x, 60.0, max.y) };
    push_raw(props, MeshId::Box, Vec3::new(c.x, 0.0, c.y), Quat::IDENTITY, Vec3::ZERO, [0.0; 4], Some(aabb), true, 0.0, Vec3::ZERO);
}

/// Sign on a facade plane. `normal` is the outward facade direction (axis-aligned).
#[allow(clippy::too_many_arguments)]
fn push_sign(props: &mut Vec<StaticProp>, signs: &mut Vec<NeonSign>, rng: &mut StdRng, mesh: MeshId, at: Vec3, normal: Vec3, w: f32, h: f32, animate_p: f64) {
    let yaw = normal.x.atan2(normal.z);
    let pos = at + normal * 0.12;
    let a = NEON[rng.gen_range(0..NEON.len())];
    let color = [a[0], a[1], a[2], 1.0];
    let idx = push_raw(props, mesh, pos, Quat::from_rotation_y(yaw), Vec3::new(w, h, 1.0), color, None, false, w.max(h) * 0.75, pos + Vec3::Y * h * 0.5);
    if rng.gen_bool(animate_p) {
        let b = NEON[rng.gen_range(0..NEON.len())];
        props[idx].dynamic = true;
        signs.push(NeonSign { prop: idx, colors: [a, b], rate: rng.gen_range(0.15..0.6), phase: rng.gen_range(0.0..1.0) });
    }
}

/// Places a vehicle with an optional roll (pi/2 = on its side, pi = upside down).
fn push_vehicle(props: &mut Vec<StaticProp>, mesh: MeshId, xz: Vec2, yaw: f32, roll: f32, color: [f32; 4]) -> Quat {
    let (w, h, l) = if mesh == MeshId::Ambulance { (2.2, 2.8, 6.2) } else { (1.85, 1.5, 4.5) };
    let lift = if roll.abs() > 2.0 { h } else if roll.abs() > 0.5 { w * 0.5 } else { 0.0 };
    let base = terrain_height(xz.x, xz.y);
    let rot = Quat::from_rotation_y(yaw) * Quat::from_rotation_z(roll);
    let pos = Vec3::new(xz.x, base + lift, xz.y);
    let (c, s) = (yaw.cos().abs(), yaw.sin().abs());
    let hx = (w * c + l * s) * 0.45;
    let hz = (w * s + l * c) * 0.45;
    let top = if roll.abs() > 0.5 { w.max(h) } else { h };
    let aabb = Aabb { min: Vec3::new(xz.x - hx, base, xz.y - hz), max: Vec3::new(xz.x + hx, base + top, xz.y + hz) };
    push_raw(props, mesh, pos, rot, Vec3::ONE, color, Some(aabb), true, l * 0.6 + 0.5, pos + Vec3::Y * 0.8);
    rot
}

fn emergency(props: &mut Vec<StaticProp>, sirens: &mut Vec<Siren>, mesh: MeshId, xz: Vec2, yaw: f32, phase: f32) {
    let rot = push_vehicle(props, mesh, xz, yaw, 0.0, [1.0, 1.0, 1.0, 1.0]);
    let base = Vec3::new(xz.x, terrain_height(xz.x, xz.y), xz.y);
    let (local, kind) = if mesh == MeshId::Ambulance {
        (Vec3::new(0.0, 2.86, 2.0), SirenKind::Ambulance)
    } else {
        (Vec3::new(0.0, 1.60, -0.15), SirenKind::Police)
    };
    sirens.push(Siren { pos: base + rot * local, rot, kind, phase });
}

pub(super) fn generate() -> World {
    let mut rng = StdRng::seed_from_u64(0x7135_0A0E_C17E);
    let mut props: Vec<StaticProp> = Vec::with_capacity(512);
    let mut signs = Vec::with_capacity(64);
    let mut sirens = Vec::with_capacity(16);
    let arena = 52.0;
    let x0 = AVE_HALF + SIDEWALK;
    let z0 = STREET_HALF + SIDEWALK;
    let far = 72.0;

    // 1. Solid blocks + facades. Avenue-facing row, street-facing row, then skyline backfill.
    for sx in [-1.0_f32, 1.0] {
        for sz in [-1.0_f32, 1.0] {
            let lo = Vec2::new(if sx > 0.0 { x0 } else { -far }, if sz > 0.0 { z0 } else { -far });
            let hi = Vec2::new(if sx > 0.0 { far } else { -x0 }, if sz > 0.0 { far } else { -z0 });
            push_block(&mut props, lo, hi);

            let face_x = Vec3::new(-sx, 0.0, 0.0);
            let face_z = Vec3::new(0.0, 0.0, -sz);
            let mut row_depth: f32 = 0.0;
            let mut c = z0;
            let mut first = true;
            while c < far {
                let w = rng.gen_range(11.0..18.0);
                let d = rng.gen_range(13.0..19.0);
                row_depth = row_depth.max(d);
                let near = c < 38.0;
                let h = if near { rng.gen_range(34.0..58.0) } else { rng.gen_range(20.0..44.0) };
                let a = Vec2::new(sx * x0, sz * c);
                let b = Vec2::new(sx * (x0 + d), sz * (c + w));
                push_tower(&mut props, a.min(b), a.max(b), h, FACADES[rng.gen_range(0..FACADES.len())]);
                let zc = sz * (c + w * 0.5);
                if near {
                    // Stacked signs facing the avenue.
                    let mut y = rng.gen_range(4.5..7.0);
                    while y < h - 10.0 {
                        let sh = rng.gen_range(4.0..9.0);
                        let sw = (w * rng.gen_range(0.6..0.9)).min(14.0);
                        push_sign(&mut props, &mut signs, &mut rng, MeshId::Billboard, Vec3::new(sx * x0, y, zc), face_x, sw, sh, 0.45);
                        y += sh + rng.gen_range(1.5..6.0);
                    }
                    let tall_h = rng.gen_range(9.0..15.0);
                    push_sign(&mut props, &mut signs, &mut rng, MeshId::BillboardTall, Vec3::new(sx * x0, 4.0, sz * (c + 0.9)), face_x, 1.8, tall_h, 0.0);
                }
                if first {
                    // Corner tower: giant screens and a ticker over the crossing.
                    let xc = sx * (x0 + d * 0.5);
                    push_sign(&mut props, &mut signs, &mut rng, MeshId::Billboard, Vec3::new(xc, 18.0, sz * z0), face_z, d * 0.9, 12.0, 1.0);
                    push_sign(&mut props, &mut signs, &mut rng, MeshId::Billboard, Vec3::new(xc, 7.0, sz * z0), face_z, d * 0.85, 2.0, 1.0);
                    push_sign(&mut props, &mut signs, &mut rng, MeshId::Billboard, Vec3::new(xc, 31.0, sz * z0), face_z, d * 0.7, 8.0, 0.5);
                    first = false;
                }
                c += w + rng.gen_range(0.6..2.4);
            }
            let mut c = x0 + row_depth + rng.gen_range(0.6..2.0);
            while c < far {
                let w = rng.gen_range(11.0..18.0);
                let d = rng.gen_range(13.0..20.0);
                let h = if c < 36.0 { rng.gen_range(28.0..50.0) } else { rng.gen_range(18.0..40.0) };
                let a = Vec2::new(sx * c, sz * z0);
                let b = Vec2::new(sx * (c + w), sz * (z0 + d));
                push_tower(&mut props, a.min(b), a.max(b), h, FACADES[rng.gen_range(0..FACADES.len())]);
                if c < 40.0 {
                    let mut y = rng.gen_range(4.5..8.0);
                    while y < h - 12.0 {
                        let sh = rng.gen_range(4.0..8.0);
                        let sw = w * rng.gen_range(0.6..0.88);
                        push_sign(&mut props, &mut signs, &mut rng, MeshId::Billboard, Vec3::new(sx * (c + w * 0.5), y, sz * z0), face_z, sw, sh, 0.35);
                        y += sh + rng.gen_range(2.0..7.0);
                    }
                }
                c += w + rng.gen_range(0.6..2.4);
            }
            // Skyline backfill behind the frontage rows.
            for _ in 0..3 {
                let p = Vec2::new(sx * rng.gen_range(38.0..64.0), sz * rng.gen_range(34.0..64.0));
                let half = Vec2::splat(rng.gen_range(6.0..9.0));
                push_tower(&mut props, p - half, p + half, rng.gen_range(50.0..78.0), FACADES[rng.gen_range(0..FACADES.len())]);
            }
        }
    }

    // 2. Plaza: glowing red grandstand facing the crossing, flanked by planters.
    let stairs_z = PLAZA_Z.0 + 15.0;
    push_prop(&mut props, MeshId::CityStairs, Vec2::new(0.0, stairs_z), 0.0, Vec3::ONE, [1.0, 1.0, 1.0, 1.0], Some(Vec3::new(9.2, 3.3, 8.2)), true);
    for z in [PLAZA_Z.0 + 2.0, PLAZA_Z.0 + 7.0, PLAZA_Z.1 - 2.0] {
        for x in [-PLAZA_HALF_X + 0.9, PLAZA_HALF_X - 0.9] {
            push_prop(&mut props, MeshId::Box, Vec2::new(x, z), 0.0, Vec3::new(1.3, 0.7, 1.3), [0.34, 0.33, 0.31, 1.0], Some(Vec3::new(1.3, 0.7, 1.3)), false);
        }
    }

    // 3. Emergency vehicles with live light bars, roadblocks and abandoned traffic.
    let police = [
        (Vec2::new(-6.5, -27.0), FRAC_PI_2 + 0.25),
        (Vec2::new(0.4, -28.0), -FRAC_PI_2 + 0.15),
        (Vec2::new(6.8, -26.5), FRAC_PI_2 - 0.3),
        (Vec2::new(25.0, 3.6), 0.35 + FRAC_PI_2),
        (Vec2::new(-38.0, -3.5), -FRAC_PI_2 - 0.2),
        (Vec2::new(8.2, 43.0), 0.15),
        (Vec2::new(-4.0, -8.6), 2.4),
    ];
    for (k, (p, yaw)) in police.iter().enumerate() {
        emergency(&mut props, &mut sirens, MeshId::PoliceCar, *p, *yaw, k as f32 * 0.37);
    }
    for (k, (p, yaw)) in [(Vec2::new(31.0, -3.2), FRAC_PI_2 + 0.1), (Vec2::new(-7.6, 44.0), PI), (Vec2::new(-24.0, 4.2), -FRAC_PI_2 + 0.35)].iter().enumerate() {
        emergency(&mut props, &mut sirens, MeshId::Ambulance, *p, *yaw, 0.13 + k as f32 * 0.29);
    }
    // Sawhorse barriers closing the south roadblock and the east street.
    for x in [-10.5_f32, -3.2, 3.6, 10.2] {
        push_prop(&mut props, MeshId::Barrier, Vec2::new(x, -24.5), rng.gen_range(-0.2..0.2), Vec3::ONE, [1.0; 4], Some(Vec3::new(2.4, 1.1, 0.7)), false);
    }
    for z in [-8.5_f32, -1.0, 6.5] {
        push_prop(&mut props, MeshId::Barrier, Vec2::new(21.5, z), FRAC_PI_2 + rng.gen_range(-0.2..0.2), Vec3::ONE, [1.0; 4], Some(Vec3::new(2.4, 1.1, 0.7)), false);
    }
    let taxi = [1.0, 0.70, 0.06, 1.0];
    let traffic: [(MeshId, Vec2, f32, f32); 12] = [
        (MeshId::Taxi, Vec2::new(5.6, -9.4), 0.75, 0.0),
        (MeshId::Taxi, Vec2::new(7.4, 21.0), 0.05, 0.0),
        (MeshId::Taxi, Vec2::new(-7.0, 29.0), PI + 0.12, 0.0),
        (MeshId::Taxi, Vec2::new(-22.0, -3.0), 1.45, 0.0),
        (MeshId::Taxi, Vec2::new(40.0, 2.0), -1.7, FRAC_PI_2),
        (MeshId::Sedan, Vec2::new(-30.0, 1.5), 1.2, FRAC_PI_2),
        (MeshId::Sedan, Vec2::new(-6.5, -40.0), 0.1, 0.0),
        (MeshId::Sedan, Vec2::new(6.8, -45.0), 0.4, PI),
        (MeshId::Sedan, Vec2::new(16.5, -4.0), 1.9, 0.0),
        (MeshId::Sedan, Vec2::new(-46.0, 3.0), 1.6, 0.0),
        (MeshId::Sedan, Vec2::new(3.5, 49.0), PI - 0.3, 0.0),
        (MeshId::Taxi, Vec2::new(-3.0, -47.0), -0.5, 0.0),
    ];
    for (mesh, p, yaw, roll) in traffic {
        let color = if mesh == MeshId::Taxi {
            taxi
        } else {
            let pal = [[0.55, 0.06, 0.06], [0.10, 0.12, 0.30], [0.7, 0.7, 0.72], [0.08, 0.08, 0.09], [0.24, 0.30, 0.26]];
            let c = pal[rng.gen_range(0..pal.len())];
            [c[0], c[1], c[2], 1.0]
        };
        push_vehicle(&mut props, mesh, p, yaw, roll, color);
    }

    // 4. Street furniture: lamps, traffic lights, hydrants, dumpsters.
    let mut z = 15.0;
    while z < arena {
        for sz in [-1.0_f32, 1.0] {
            for sx in [-1.0_f32, 1.0] {
                let p = Vec2::new(sx * (AVE_HALF + 0.7), sz * z);
                push_prop(&mut props, MeshId::StreetLamp, p, -sx * FRAC_PI_2, Vec3::ONE, [1.0; 4], Some(Vec3::new(0.4, 7.0, 0.4)), false);
            }
        }
        z += 13.0;
    }
    let mut x = 19.0;
    while x < arena {
        for sx in [-1.0_f32, 1.0] {
            for sz in [-1.0_f32, 1.0] {
                let p = Vec2::new(sx * x, sz * (STREET_HALF + 0.7));
                let yaw = if sz > 0.0 { PI } else { 0.0 };
                push_prop(&mut props, MeshId::StreetLamp, p, yaw, Vec3::ONE, [1.0; 4], Some(Vec3::new(0.4, 7.0, 0.4)), false);
            }
        }
        x += 13.0;
    }
    for sx in [-1.0_f32, 1.0] {
        for sz in [-1.0_f32, 1.0] {
            let p = Vec2::new(sx * (AVE_HALF + 0.8), sz * (STREET_HALF + 0.8));
            push_prop(&mut props, MeshId::TrafficLight, p, -sx * FRAC_PI_2, Vec3::ONE, [1.0; 4], Some(Vec3::new(0.35, 6.0, 0.35)), false);
            let h = Vec2::new(sx * (AVE_HALF + 1.4), sz * rng.gen_range(18.0..40.0));
            push_prop(&mut props, MeshId::Cylinder, h, 0.0, Vec3::new(0.34, 0.75, 0.34), [0.72, 0.08, 0.05, 1.0], Some(Vec3::new(0.34, 0.75, 0.34)), false);
            let d = Vec2::new(sx * (x0 - 1.0), sz * rng.gen_range(20.0..46.0));
            push_prop(&mut props, MeshId::Box, d, 0.0, Vec3::new(1.1, 1.3, 2.0), [0.10, 0.22, 0.14, 1.0], Some(Vec3::new(1.1, 1.3, 2.0)), true);
        }
    }

    // 5. Neon spill on the asphalt around the crossing (static coloured point lights).
    let mut spill = Vec::with_capacity(6);
    for (p, c) in [
        (Vec3::new(-11.0, 6.0, 13.0), NEON[0]),
        (Vec3::new(11.0, 6.0, 13.0), NEON[1]),
        (Vec3::new(-11.0, 6.0, -13.0), NEON[2]),
        (Vec3::new(11.0, 6.0, -13.0), NEON[6]),
        (Vec3::new(0.0, 4.0, PLAZA_Z.0 + 10.5), [1.0, 0.12, 0.08]),
        (Vec3::new(0.0, 9.0, 0.0), [0.75, 0.62, 0.95]),
    ] {
        spill.push(SpillLight { pos: p, color: c, radius: 20.0, intensity: 1.5 });
    }

    // Overturned truck-sized debris is enough cover; keep the 7 m around the spawn clear.
    debug_assert!(props.iter().filter_map(|p| p.collider.as_ref()).all(|c| {
        let cx = c.min.x.max(0.0_f32.min(c.max.x));
        let cz = c.min.z.max(0.0_f32.min(c.max.z));
        cx * cx + cz * cz > 9.0
    }));

    let mut world = World::finalize(props, arena, MapId::NeonCity, [1.0, 1.0, 1.0, 1.0]);
    world.spawn_points = vec![
        Vec2::new(0.0, 49.0),
        Vec2::new(0.0, -49.0),
        Vec2::new(49.0, 0.0),
        Vec2::new(-49.0, 0.0),
    ];
    world.sirens = sirens;
    world.signs = signs;
    world.spill_lights = spill;
    world
}
