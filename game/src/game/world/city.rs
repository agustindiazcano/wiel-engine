//! NEON SQUARE: a night city of nine blocks. Three avenues and three streets cross under giant LED
//! signs; the block north-east of the main crossing is an open square. The squad lands on the wide
//! avenue and hostiles come from the ends of every street and from the outer crossings.
use glam::{Quat, Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use super::{push_prop, NeonSign, Siren, SirenKind, SpillLight, StaticProp, World};
use toaster_engine::math::{Aabb, Transform};
use crate::game::models::city::{AVE_HALF, BLOCKS_X, BLOCKS_Z, CITY_HALF, SIDEWALK, SIDE_AVE, SIDE_HALF, SIDE_STREET, STREET_HALF, TOWER_BLOCK, TOWER_GLASS, TOWER_TALL};
use crate::game::models::terrain_height;
use toaster_engine::types::InstanceRaw;
use crate::game::ids::{MapId, MeshId};
use crate::game::insertion::Insertion;

const FRAC_PI_2: f32 = std::f32::consts::FRAC_PI_2;
const PI: f32 = std::f32::consts::PI;
pub const ARENA: f32 = 96.0;
/// Cars are drawn larger than life, in proportion to the wide streets.
const CAR: f32 = 1.22;
/// Middle of the open square.
const SQUARE: Vec2 = Vec2::new((BLOCKS_X[0].0 + BLOCKS_X[0].1) * 0.5, (BLOCKS_Z[0].0 + BLOCKS_Z[0].1) * 0.5);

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

fn push_raw(props: &mut Vec<StaticProp>, mesh: MeshId, pos: Vec3, rotation: Quat, scale: Vec3, color: [f32; 4], collider: Option<Aabb>, blocks: bool, radius: f32, center: Vec3) -> usize {
    let model = glam::Mat4::from_scale_rotation_translation(scale, rotation, pos);
    props.push(StaticProp {
        mesh,
        transform: Transform { position: pos, rotation, scale },
        color,
        instance: InstanceRaw::new(model, color),
        center,
        radius,
        collider,
        blocks_bullets: blocks,
        dynamic: false,
    });
    props.len() - 1
}

/// Tower filling the lot `min..max` (xz), `stretch` times its natural height.
fn push_tower(props: &mut Vec<StaticProp>, mesh: MeshId, min: Vec2, max: Vec2, stretch: f32, color: [f32; 4]) -> f32 {
    let dims = match mesh {
        MeshId::TowerTall => TOWER_TALL,
        MeshId::TowerGlass => TOWER_GLASS,
        _ => TOWER_BLOCK,
    };
    let h = dims.y * stretch;
    let c = (min + max) * 0.5;
    let pos = Vec3::new(c.x, terrain_height(c.x, c.y), c.y);
    let size = Vec3::new(max.x - min.x, h, max.y - min.y);
    // Colliders are handled by the solid block volumes; towers are visual.
    push_raw(props, mesh, pos, Quat::IDENTITY, size / dims, color, None, false, size.length() * 0.5 + 10.0, pos + Vec3::Y * h * 0.5);
    h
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

/// Width, height and length of a vehicle as drawn.
fn vehicle_size(mesh: MeshId) -> (Vec3, f32) {
    match mesh {
        MeshId::Bus => (Vec3::new(3.0, 3.6, 12.5), 1.0),
        MeshId::FireTruck => (Vec3::new(2.9, 3.3, 10.5), 1.0),
        MeshId::Ambulance => (Vec3::new(2.2, 2.8, 6.2) * CAR, CAR),
        _ => (Vec3::new(1.85, 1.5, 4.5) * CAR, CAR),
    }
}

/// Places a vehicle with an optional roll (pi/2 = on its side, pi = upside down).
fn push_vehicle(props: &mut Vec<StaticProp>, mesh: MeshId, xz: Vec2, yaw: f32, roll: f32, color: [f32; 4]) -> Quat {
    let (Vec3 { x: w, y: h, z: l }, scale) = vehicle_size(mesh);
    let lift = if roll.abs() > 2.0 { h } else if roll.abs() > 0.5 { w * 0.5 } else { 0.0 };
    let base = terrain_height(xz.x, xz.y);
    let rot = Quat::from_rotation_y(yaw) * Quat::from_rotation_z(roll);
    let pos = Vec3::new(xz.x, base + lift, xz.y);
    let (c, s) = (yaw.cos().abs(), yaw.sin().abs());
    let hx = (w * c + l * s) * 0.47;
    let hz = (w * s + l * c) * 0.47;
    let top = if roll.abs() > 0.5 { w.max(h) } else { h };
    let aabb = Aabb { min: Vec3::new(xz.x - hx, base, xz.y - hz), max: Vec3::new(xz.x + hx, base + top, xz.y + hz) };
    push_raw(props, mesh, pos, rot, Vec3::splat(scale), color, Some(aabb), true, l * 0.6 + 0.6, pos + Vec3::Y * h * 0.5);
    rot
}

fn emergency(props: &mut Vec<StaticProp>, sirens: &mut Vec<Siren>, mesh: MeshId, xz: Vec2, yaw: f32, phase: f32) {
    let rot = push_vehicle(props, mesh, xz, yaw, 0.0, [1.0, 1.0, 1.0, 1.0]);
    let base = Vec3::new(xz.x, terrain_height(xz.x, xz.y), xz.y);
    let (local, kind) = match mesh {
        MeshId::Ambulance => (Vec3::new(0.0, 2.86, 2.0) * CAR, SirenKind::Ambulance),
        MeshId::FireTruck => (Vec3::new(0.0, 3.10, 4.5), SirenKind::Ambulance),
        _ => (Vec3::new(0.0, 1.60, -0.15) * CAR, SirenKind::Police),
    };
    sirens.push(Siren { pos: base + rot * local, rot, kind, phase });
}

/// Signs stacked over the shop front of a facade `w` wide around `at` (xz).
fn sign_stack(props: &mut Vec<StaticProp>, signs: &mut Vec<NeonSign>, rng: &mut StdRng, at: Vec2, normal: Vec3, w: f32, top: f32, animate: f64) {
    let mut y = rng.gen_range(8.0..10.5);
    while y < top {
        let sh = rng.gen_range(6.0..13.0);
        let sw = (w * rng.gen_range(0.55..0.9)).min(sh * 2.3);
        push_sign(props, signs, rng, MeshId::Billboard, Vec3::new(at.x, y, at.y), normal, sw, sh, animate);
        y += sh + rng.gen_range(2.5..9.0);
    }
}

/// Buildings of the lot `lo..hi`, side by side along its longer axis. `glow` faces get the signs.
fn fill_lot(props: &mut Vec<StaticProp>, signs: &mut Vec<NeonSign>, rng: &mut StdRng, lo: Vec2, hi: Vec2, glow: &[Vec2]) {
    let size = hi - lo;
    let along = if size.x >= size.y { Vec2::X } else { Vec2::Y };
    let len = size.dot(along);
    let n = (len / 25.0).round().max(1.0) as usize;
    for k in 0..n {
        let a = lo + along * (len * k as f32 / n as f32 + 0.4);
        let b = lo + along * (len * (k + 1) as f32 / n as f32 - 0.4) + size * (Vec2::ONE - along);
        let mesh = [MeshId::TowerTall, MeshId::TowerBlock, MeshId::TowerGlass][rng.gen_range(0..3)];
        let h = push_tower(props, mesh, a, b, rng.gen_range(0.85..1.2), FACADES[rng.gen_range(0..FACADES.len())]);
        let (c, half) = ((a + b) * 0.5, (b - a) * 0.5);
        for &n in glow {
            // Only the buildings at that edge of the lot.
            if n.dot(along) != 0.0 && k != if n.dot(along) > 0.0 { (len / 25.0).round().max(1.0) as usize - 1 } else { 0 } {
                continue;
            }
            let w = if n.x != 0.0 { half.y } else { half.x } * 2.0;
            let normal = Vec3::new(n.x, 0.0, n.y);
            sign_stack(props, signs, rng, c + n * (half + 0.35), normal, w, (h * 0.5).min(44.0), 0.4);
            let edge = Vec2::new(n.y, n.x) * (w * 0.5 - 1.4);
            let tall = rng.gen_range(13.0..20.0);
            let at = c + n * (half + 0.4) + edge;
            push_sign(props, signs, rng, MeshId::BillboardTall, Vec3::new(at.x, 7.5, at.y), normal, 2.4, tall, 0.0);
        }
    }
}

/// The open square: grandstand, screens on a pylon, trees in planters and kiosks.
fn square(props: &mut Vec<StaticProp>, signs: &mut Vec<NeonSign>, rng: &mut StdRng) {
    let stand = SQUARE + Vec2::new(3.0, 6.0);
    push_prop(props, MeshId::CityStairs, stand, 0.0, Vec3::splat(1.7), [1.0; 4], Some(Vec3::new(17.5, 5.6, 15.5)), true);
    let pylon = SQUARE + Vec2::new(-9.0, -7.0);
    push_prop(props, MeshId::Box, pylon, 0.0, Vec3::new(1.8, 14.0, 1.8), [0.10, 0.10, 0.12, 1.0], Some(Vec3::new(1.8, 14.0, 1.8)), true);
    // `push_prop` centers unit boxes half a meter up, whatever their height.
    let base = terrain_height(pylon.x, pylon.y);
    for n in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
        push_sign(props, signs, rng, MeshId::Billboard, Vec3::new(pylon.x, base + 7.0, pylon.y) + n * 3.6, n, 7.4, 6.2, 1.0);
    }
    for (x, z) in [(-14.0, 12.0), (-14.0, 4.0), (-1.5, -11.0), (6.5, -11.0), (14.0, -11.0), (-13.0, -13.0)] {
        let p = SQUARE + Vec2::new(x, z);
        push_prop(props, MeshId::Box, p, 0.0, Vec3::new(2.6, 0.9, 2.6), [0.34, 0.33, 0.31, 1.0], Some(Vec3::new(2.8, 0.9, 2.8)), true);
        let s = rng.gen_range(1.0..1.25);
        push_prop(props, MeshId::Tree, p, rng.gen_range(0.0..6.0), Vec3::new(s, s * 1.2, s), [0.95, 1.0, 0.95, 1.0], None, false);
    }
    for (x, z, yaw) in [(14.5, -4.0, 0.0), (-6.0, 13.5, FRAC_PI_2)] {
        let p = SQUARE + Vec2::new(x, z);
        push_prop(props, MeshId::Container, p, yaw, Vec3::ONE, [0.85, 0.32, 0.24, 1.0], Some(Vec3::new(6.4, 2.6, 2.6)), true);
    }
}

pub(super) fn generate() -> World {
    let mut rng = StdRng::seed_from_u64(0x7135_0A0E_C17E);
    let mut props: Vec<StaticProp> = Vec::with_capacity(900);
    let mut signs = Vec::with_capacity(160);
    let mut sirens = Vec::with_capacity(24);

    // 1. Blocks
    for sx in [-1.0_f32, 1.0] {
        for sz in [-1.0_f32, 1.0] {
            let signed = |s: f32, a: f32, b: f32| if s > 0.0 { (a, b) } else { (-b, -a) };
            let lot = |x: (f32, f32), z: (f32, f32)| {
                let (x, z) = (signed(sx, x.0, x.1), signed(sz, z.0, z.1));
                (Vec2::new(x.0, z.0), Vec2::new(x.1, z.1))
            };
            let near = |b: (f32, f32)| (b.0 + SIDEWALK, b.1 - SIDEWALK);
            // Frontage of the outer blocks: one row of buildings; what is behind is never seen.
            let row = |b: (f32, f32)| (b.0 + SIDEWALK, b.0 + SIDEWALK + 25.0);
            let (to_x, to_z) = (Vec2::new(-sx, 0.0), Vec2::new(0.0, -sz));

            // Inner block, on the main crossing
            if sx > 0.0 && sz > 0.0 {
                square(&mut props, &mut signs, &mut rng);
            } else {
                let (lo, hi) = lot(near(BLOCKS_X[0]), near(BLOCKS_Z[0]));
                push_block(&mut props, lo, hi);
                fill_lot(&mut props, &mut signs, &mut rng, lo, hi, &[to_x, to_z, -to_x]);
            }
            // Across the outer street, and across the outer avenue
            let (lo, hi) = lot(near(BLOCKS_X[0]), (BLOCKS_Z[1].0 + SIDEWALK, CITY_HALF));
            push_block(&mut props, lo, hi);
            let (lo, hi) = lot(near(BLOCKS_X[0]), row(BLOCKS_Z[1]));
            fill_lot(&mut props, &mut signs, &mut rng, lo, hi, &[to_z, to_x]);
            let (lo, hi) = lot((BLOCKS_X[1].0 + SIDEWALK, CITY_HALF), near(BLOCKS_Z[0]));
            push_block(&mut props, lo, hi);
            let (lo, hi) = lot(row(BLOCKS_X[1]), near(BLOCKS_Z[0]));
            fill_lot(&mut props, &mut signs, &mut rng, lo, hi, &[to_x, to_z]);
            // Corner
            let (lo, hi) = lot((BLOCKS_X[1].0 + SIDEWALK, CITY_HALF), (BLOCKS_Z[1].0 + SIDEWALK, CITY_HALF));
            push_block(&mut props, lo, hi);
            let (lo, hi) = lot(row(BLOCKS_X[1]), (BLOCKS_Z[1].0 + SIDEWALK, BLOCKS_Z[1].0 + SIDEWALK + 52.0));
            fill_lot(&mut props, &mut signs, &mut rng, lo, hi, &[to_x, to_z]);
            let (lo, hi) = lot((BLOCKS_X[1].0 + SIDEWALK + 26.0, BLOCKS_X[1].0 + SIDEWALK + 52.0), row(BLOCKS_Z[1]));
            fill_lot(&mut props, &mut signs, &mut rng, lo, hi, &[to_z]);
        }
    }

    // 2. Emergency services: a roadblock at each end of the avenue and crews around the crossings
    let mut parked: Vec<(Vec2, f32)> = Vec::with_capacity(96);
    let quarter = FRAC_PI_2;
    for (k, (x, z, yaw)) in [
        (-9.0, -37.0, quarter + 0.25), (-1.0, -38.5, -quarter + 0.15), (8.0, -36.5, quarter - 0.3),
        (-8.0, 64.0, -quarter + 0.2), (7.0, 65.0, quarter + 0.2),
        (36.0, 5.0, quarter + 0.35), (-40.0, -5.0, -quarter - 0.2),
        (-57.0, 16.0, 0.4), (60.0, -16.0, 2.6), (24.0, -52.0, quarter), (-30.0, 50.0, -1.2),
    ]
    .into_iter()
    .enumerate()
    {
        emergency(&mut props, &mut sirens, MeshId::PoliceCar, Vec2::new(x, z), yaw, k as f32 * 0.37);
        parked.push((Vec2::new(x, z), 3.6));
    }
    for (k, (x, z, yaw)) in [(44.0, -5.0, quarter + 0.1), (-10.0, 74.0, PI), (-33.0, 6.5, -quarter + 0.35), (55.0, 40.0, 0.2)].into_iter().enumerate() {
        emergency(&mut props, &mut sirens, MeshId::Ambulance, Vec2::new(x, z), yaw, 0.13 + k as f32 * 0.29);
        parked.push((Vec2::new(x, z), 4.6));
    }
    for (k, (x, z, yaw)) in [(24.0, -7.0, quarter), (-61.0, -30.0, 0.1), (9.0, 82.0, PI + 0.15)].into_iter().enumerate() {
        emergency(&mut props, &mut sirens, MeshId::FireTruck, Vec2::new(x, z), yaw, 0.21 + k as f32 * 0.31);
        parked.push((Vec2::new(x, z), 6.4));
    }
    for (x, z, yaw) in [
        (-11.0, -33.0, 0.1), (-5.0, -33.4, -0.1), (4.0, -33.2, 0.05), (10.5, -33.0, -0.15),
        (-10.0, 60.5, 0.1), (-2.0, 60.8, 0.0), (5.0, 60.4, -0.1),
        (30.0, -3.0, quarter), (30.0, 3.0, quarter + 0.1), (30.0, 8.5, quarter - 0.1),
    ] {
        push_prop(&mut props, MeshId::Barrier, Vec2::new(x, z), yaw, Vec3::splat(1.15), [1.0; 4], Some(Vec3::new(2.8, 1.2, 0.8)), false);
        parked.push((Vec2::new(x, z), 1.6));
    }

    // 3. Abandoned traffic along every road, clear of the landing points and of the crossings
    let pads = Insertion::pads(MapId::NeonCity);
    let roads: [(bool, f32, &[f32]); 6] = [
        (true, 0.0, &[-10.7, -6.4, 6.4, 10.7]),
        (true, -SIDE_AVE, &[-6.0, -2.0, 2.0, 6.0]),
        (true, SIDE_AVE, &[-6.0, -2.0, 2.0, 6.0]),
        (false, 0.0, &[-8.6, -4.2, 4.2, 8.6]),
        (false, -SIDE_STREET, &[-6.0, -2.0, 2.0, 6.0]),
        (false, SIDE_STREET, &[-6.0, -2.0, 2.0, 6.0]),
    ];
    for (along_z, center, lanes) in roads {
        let mut u = -92.0;
        while u < 92.0 {
            u += rng.gen_range(6.0..13.0);
            let lane = lanes[rng.gen_range(0..lanes.len())];
            let p = if along_z { Vec2::new(center + lane, u) } else { Vec2::new(u, center + lane) };
            let mesh = match rng.gen_range(0..12) {
                0 | 1 => MeshId::Bus,
                2..=5 => MeshId::Taxi,
                _ => MeshId::Sedan,
            };
            let reach = vehicle_size(mesh).0.z * 0.5 + 0.8;
            let crossing = [(0.0, AVE_HALF), (-SIDE_AVE, SIDE_HALF), (SIDE_AVE, SIDE_HALF)].iter().any(|c| (p.x - c.0).abs() < c.1 + 2.0)
                && [(0.0, STREET_HALF), (-SIDE_STREET, SIDE_HALF), (SIDE_STREET, SIDE_HALF)].iter().any(|c| (p.y - c.0).abs() < c.1 + 2.0);
            let busy = pads.iter().any(|q| p.distance(*q) < 13.0 + reach) || parked.iter().any(|(q, r)| p.distance(*q) < r + reach + 1.4);
            if crossing || busy {
                continue;
            }
            let forward = if lane > 0.0 { PI } else { 0.0 } + if along_z { 0.0 } else { -FRAC_PI_2 };
            let crashed = mesh != MeshId::Bus && rng.gen_bool(0.3);
            let yaw = forward + if crashed { rng.gen_range(-1.1..1.1) } else { rng.gen_range(-0.06..0.06) };
            let roll = if crashed && rng.gen_bool(0.3) { [FRAC_PI_2, PI][rng.gen_range(0..2)] } else { 0.0 };
            let color = match mesh {
                MeshId::Taxi => [1.0, 0.70, 0.06],
                MeshId::Bus => [[0.16, 0.34, 0.75], [0.85, 0.85, 0.86], [0.70, 0.12, 0.10]][rng.gen_range(0..3)],
                _ => [[0.55, 0.06, 0.06], [0.10, 0.12, 0.30], [0.7, 0.7, 0.72], [0.08, 0.08, 0.09], [0.24, 0.30, 0.26]][rng.gen_range(0..5)],
            };
            push_vehicle(&mut props, mesh, p, yaw, roll, [color[0], color[1], color[2], 1.0]);
            parked.push((p, reach));
        }
    }

    // 4. Street furniture: lamps, traffic lights, hydrants and dumpsters
    let lamp = |props: &mut Vec<StaticProp>, p: Vec2, yaw: f32| push_prop(props, MeshId::StreetLamp, p, yaw, Vec3::splat(1.35), [1.0; 4], Some(Vec3::new(0.5, 9.0, 0.5)), false);
    for s in [-1.0_f32, 1.0] {
        for (k, d) in [19.0, 36.0, 68.0, 86.0].into_iter().enumerate() {
            for sz in [-1.0_f32, 1.0] {
                lamp(&mut props, Vec2::new(s * (AVE_HALF + 0.8), sz * d), -s * FRAC_PI_2);
                // The outer roads have lamps on one side, alternating
                let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                lamp(&mut props, Vec2::new(s * SIDE_AVE + side * (SIDE_HALF + 0.8), sz * d), -side * FRAC_PI_2);
            }
        }
        for (k, d) in [22.0, 41.0, 74.0, 90.0].into_iter().enumerate() {
            for sx in [-1.0_f32, 1.0] {
                lamp(&mut props, Vec2::new(sx * d, s * (STREET_HALF + 0.8)), if s > 0.0 { PI } else { 0.0 });
                let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                lamp(&mut props, Vec2::new(sx * d, s * SIDE_STREET + side * (SIDE_HALF + 0.8)), if side > 0.0 { PI } else { 0.0 });
            }
        }
        for sz in [-1.0_f32, 1.0] {
            push_prop(&mut props, MeshId::TrafficLight, Vec2::new(s * (AVE_HALF + 0.9), sz * (STREET_HALF + 0.9)), -s * FRAC_PI_2, Vec3::splat(1.3), [1.0; 4], Some(Vec3::new(0.45, 7.8, 0.45)), false);
            push_prop(&mut props, MeshId::TrafficLight, Vec2::new(s * (SIDE_AVE + SIDE_HALF + 0.9), sz * (SIDE_STREET + SIDE_HALF + 0.9)), -s * FRAC_PI_2, Vec3::splat(1.2), [1.0; 4], Some(Vec3::new(0.45, 7.2, 0.45)), false);
            let h = Vec2::new(s * (AVE_HALF + 1.6), sz * rng.gen_range(21.0..34.0));
            push_prop(&mut props, MeshId::Cylinder, h, 0.0, Vec3::new(0.42, 0.95, 0.42), [0.72, 0.08, 0.05, 1.0], Some(Vec3::new(0.42, 0.95, 0.42)), false);
            let d = Vec2::new(s * (AVE_HALF + SIDEWALK - 1.0), sz * rng.gen_range(66.0..84.0));
            push_prop(&mut props, MeshId::Box, d, 0.0, Vec3::new(1.5, 1.6, 2.6), [0.10, 0.22, 0.14, 1.0], Some(Vec3::new(1.5, 1.6, 2.6)), true);
        }
    }

    // 5. Neon spill on the asphalt; the renderer keeps the lights closest to the player
    let mut spill = Vec::with_capacity(32);
    for (i, x) in [-SIDE_AVE, 0.0, SIDE_AVE].into_iter().enumerate() {
        for (j, z) in [-SIDE_STREET, 0.0, SIDE_STREET].into_iter().enumerate() {
            for (k, s) in [-1.0_f32, 1.0].into_iter().enumerate() {
                let (rx, rz) = (if x == 0.0 { AVE_HALF } else { SIDE_HALF }, if z == 0.0 { STREET_HALF } else { SIDE_HALF });
                spill.push(SpillLight { pos: Vec3::new(x + s * rx, 7.0, z + rz + 5.0), color: NEON[(i * 3 + j * 5 + k * 2) % NEON.len()], radius: 26.0, intensity: 1.7 });
            }
        }
    }
    for (x, z, c) in [(-12.0, 28.0, NEON[0]), (-12.0, -26.0, NEON[1]), (12.0, -26.0, NEON[6]), (SQUARE.x, SQUARE.y - 2.0, [1.0, 0.12, 0.08]), (0.0, 0.0, [0.75, 0.62, 0.95])] {
        spill.push(SpillLight { pos: Vec3::new(x, 7.0, z), color: c, radius: 26.0, intensity: 1.7 });
    }

    let mut world = World::finalize(props, ARENA, MapId::NeonCity, [1.0, 1.0, 1.0, 1.0]);
    let end = ARENA - 3.0;
    for a in [-SIDE_AVE, 0.0, SIDE_AVE] {
        world.spawn_points.extend([Vec2::new(a, end), Vec2::new(a, -end)]);
    }
    for z in [-SIDE_STREET, 0.0, SIDE_STREET] {
        world.spawn_points.extend([Vec2::new(end, z), Vec2::new(-end, z)]);
        world.spawn_points.extend([Vec2::new(SIDE_AVE, z), Vec2::new(-SIDE_AVE, z)]);
    }
    world.spawn_points.extend([Vec2::new(0.0, SIDE_STREET), Vec2::new(0.0, -SIDE_STREET)]);
    world.sirens = sirens;
    world.signs = signs;
    world.spill_lights = spill;
    world
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::nav::Nav;

    #[test]
    fn every_entry_reaches_the_landing_points() {
        let world = World::generate(MapId::NeonCity);
        let mut nav = Nav::new(&world);
        for pad in Insertion::pads(MapId::NeonCity) {
            let free = |c: &Aabb| {
                let d = Vec2::new(pad.x.clamp(c.min.x, c.max.x), pad.y.clamp(c.min.z, c.max.z)).distance(*pad);
                d > 9.0
            };
            assert!(world.props.iter().filter_map(|p| p.collider.as_ref()).all(free), "{pad} is not clear");
        }
        for &from in &world.spawn_points {
            let mut p = world.resolve_circle(from, 0.75);
            for _ in 0..4000 {
                p = world.resolve_circle(p + nav.steer(p, Vec2::ZERO) * 0.1, 0.42);
            }
            assert!(p.distance(Vec2::ZERO) < 2.0, "from {from}: stuck at {p}");
        }
    }
}
