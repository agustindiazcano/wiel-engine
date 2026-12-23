use glam::{Quat, Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use toaster_engine::math::{Aabb, Transform};
use crate::game::models::{grass_cover, terrain_height};
use toaster_engine::renderer::Renderer;
use toaster_engine::spatial::SpatialGrid;
use toaster_engine::types::InstanceRaw;
use crate::game::ids::{MapId, MeshId};

mod blackstorm;
mod carrier;
pub mod fortress;
mod antarctica;
mod jungle;
mod city;
pub mod refinery;

pub use blackstorm::MACHINE_CITY_Z;

#[derive(Clone, Debug)]
pub struct StaticProp {
    pub mesh: MeshId,
    pub transform: Transform,
    pub color: [f32; 4],
    pub instance: InstanceRaw,
    pub center: Vec3,
    pub radius: f32,
    pub collider: Option<Aabb>,
    pub blocks_bullets: bool,
    /// Re-submitted every frame with an animated colour (neon signs); skipped by the static loop.
    pub dynamic: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SirenKind {
    Police,
    Ambulance,
    /// Rotating warning lights, dark until `World::alarm`.
    Red,
    Orange,
}

/// Flashing light bar on an emergency vehicle: two emissive lamps plus one point light.
#[derive(Copy, Clone, Debug)]
pub struct Siren {
    pub pos: Vec3,
    pub rot: Quat,
    pub kind: SirenKind,
    pub phase: f32,
}

/// Animated neon sign: the prop colour blends between two hues.
#[derive(Copy, Clone, Debug)]
pub struct NeonSign {
    pub prop: usize,
    pub colors: [[f32; 3]; 2],
    pub rate: f32,
    pub phase: f32,
}

/// Static coloured point light (neon spill on the street).
#[derive(Copy, Clone, Debug)]
pub struct SpillLight {
    pub pos: Vec3,
    pub color: [f32; 3],
    pub radius: f32,
    pub intensity: f32,
}

/// What stopped a bullet.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Surface {
    Wall,
    Ground,
}

pub struct World {
    pub props: Vec<StaticProp>,
    /// Grass patches (visual only), drawn within a short radius around the camera.
    grass: Vec<InstanceRaw>,
    pub arena_half_size: f32,
    /// Half side of the square that units on foot can reach.
    pub walk_half: f32,
    pub map_id: MapId,
    /// Per-map terrain albedo multiplier (keeps a single shared terrain mesh / VBO).
    pub terrain_tint: [f32; 4],
    /// Map-specific hostile entry points (empty = ring around the arena).
    pub spawn_points: Vec<Vec2>,
    pub sirens: Vec<Siren>,
    pub signs: Vec<NeonSign>,
    pub spill_lights: Vec<SpillLight>,
    /// Turns the warning beacons on.
    pub alarm: bool,
    /// Props that swap when the containers burst: (closed, torn open).
    breaches: Vec<(usize, usize)>,
    /// Roof and upper walls, hidden when the camera looks inside from above.
    roof: Option<usize>,
    pub roof_hidden: bool,
    collider_grid: SpatialGrid,
}

/// Landing pad of the dropship on LV-426 (ship nose points to -Z, ramp opens toward +Z / the hive).
pub const DROPSHIP_PAD: Vec2 = Vec2::new(0.0, -17.0);
pub const DROPSHIP_YAW: f32 = std::f32::consts::PI;

impl World {
    /// Generates an atmospheric ~100x100m tactical battlefield with:
    /// - A central sandbag outpost with wide kiting lanes
    /// - Mid-ring ruined walls, crate clusters, and barrels
    /// - A dense perimeter low-poly forest framing the arena
    pub fn generate(map: MapId) -> Self {
        match map {
            MapId::EarthOutpost => Self::generate_earth(),
            MapId::AlienHive => Self::generate_alien_hive(),
            MapId::NeonCity => city::generate(),
            MapId::Blackstorm => blackstorm::generate(),
            MapId::Refinery => refinery::generate(),
            MapId::Carrier => carrier::generate(),
            MapId::Antarctica => antarctica::generate(),
            MapId::Jungle => jungle::generate(),
            MapId::Fortress => fortress::generate(),
        }
    }

    fn generate_earth() -> Self {
        let mut rng = StdRng::seed_from_u64(0x507A_B1E5_CAFE);
        let mut props = Vec::with_capacity(320);
        let arena_half_size = 52.0;

        // ------------------------------------------------------------------
        // 1. Central defensive outpost (clear spawn at (0,0) and N/S/E/W lanes)
        // ------------------------------------------------------------------
        let bunker_corners = [
            (Vec2::new(8.5, 8.5), -std::f32::consts::FRAC_PI_4),
            (Vec2::new(-8.5, 8.5), std::f32::consts::FRAC_PI_4),
            (Vec2::new(8.5, -8.5), -3.0 * std::f32::consts::FRAC_PI_4),
            (Vec2::new(-8.5, -8.5), 3.0 * std::f32::consts::FRAC_PI_4),
        ];

        for (corner, yaw) in bunker_corners {
            let dir = Vec2::new(yaw.sin(), yaw.cos());
            let right = Vec2::new(dir.y, -dir.x);

            // Front sandbag wall arc (low cover: blocks movement, bullets pass over)
            for offset in [-1.55_f32, 0.0, 1.55] {
                let p = corner + right * offset + dir * (if offset.abs() > 0.5 { -0.45 } else { 0.0 });
                let seg_yaw = yaw + offset * 0.16;
                let tint = rng.gen_range(0.90..1.10);
                push_prop(
                    &mut props,
                    MeshId::Sandbag,
                    p,
                    seg_yaw,
                    Vec3::new(1.0, 1.0, 1.0),
                    [tint, tint * 0.98, tint * 0.95, 1.0],
                    Some(Vec3::new(2.3, 1.0, 0.82)),
                    false,
                );
            }

            // Side supply crate tucked behind each bunker corner
            let crate_pos = corner - dir * 1.95 + right * (if corner.x > 0.0 { -1.25 } else { 1.25 });
            let crate_tint = rng.gen_range(0.88..1.12);
            push_prop(
                &mut props,
                MeshId::Crate,
                crate_pos,
                yaw + rng.gen_range(-0.25..0.25),
                Vec3::new(1.05, 1.05, 1.05),
                [crate_tint, crate_tint * 0.97, crate_tint * 0.92, 1.0],
                Some(Vec3::new(1.47, 1.26, 1.47)),
                true,
            );

            // Tactical fuel barrel near corner
            let barrel_pos = corner - dir * 2.1 + right * (if corner.x > 0.0 { 1.3 } else { -1.3 });
            push_prop(
                &mut props,
                MeshId::Barrel,
                barrel_pos,
                0.0,
                Vec3::new(0.68, 1.02, 0.68),
                [0.24, 0.34, 0.20, 1.0],
                Some(Vec3::new(0.68, 1.02, 0.68)),
                true,
            );
        }

        // Two small central landmark crate stacks offset from (0,0) so spawn is clean
        push_prop(
            &mut props,
            MeshId::Crate,
            Vec2::new(-4.0, -2.8),
            0.22,
            Vec3::new(0.92, 0.85, 0.92),
            [0.98, 0.95, 0.90, 1.0],
            Some(Vec3::new(1.29, 1.02, 1.29)),
            false,
        );
        push_prop(
            &mut props,
            MeshId::Barrel,
            Vec2::new(4.2, 2.4),
            0.0,
            Vec3::new(0.66, 0.98, 0.66),
            [0.52, 0.16, 0.12, 1.0],
            Some(Vec3::new(0.66, 0.98, 0.66)),
            false,
        );

        // ------------------------------------------------------------------
        // 2. Mid-ring ruined walls (kiting loops & choke points)
        // ------------------------------------------------------------------
        let ruin_count = 10;
        for i in 0..ruin_count {
            let base_angle = (i as f32 / ruin_count as f32) * std::f32::consts::TAU + 0.18;
            let dist = rng.gen_range(19.0..30.0);
            let p = Vec2::new(base_angle.cos() * dist, base_angle.sin() * dist);

            // Snap mostly tangential with slight tactical variance
            let yaw = base_angle + rng.gen_range(-0.35..0.35);
            let scale_x = rng.gen_range(0.95..1.35);
            let scale_y = rng.gen_range(0.9..1.25);
            let grey = rng.gen_range(0.86..1.12);
            push_prop(
                &mut props,
                MeshId::RuinWall,
                p,
                yaw,
                Vec3::new(scale_x, scale_y, 1.0),
                [grey, grey * 0.98, grey * 0.95, 1.0],
                Some(Vec3::new(4.0 * scale_x, 2.4 * scale_y, 0.72)),
                true,
            );

            // Occasional flanking sandbag or crate pile near the ruin
            if i % 2 == 0 {
                let side = Vec2::new(yaw.cos(), -yaw.sin()) * (2.9 * scale_x);
                let cp = p + side;
                push_prop(
                    &mut props,
                    MeshId::Crate,
                    cp,
                    yaw + rng.gen_range(-0.5..0.5),
                    Vec3::new(1.0, 1.0, 1.0),
                    [1.02, 0.98, 0.92, 1.0],
                    Some(Vec3::new(1.4, 1.2, 1.4)),
                    true,
                );
            } else {
                let offset = Vec2::new(-yaw.sin(), -yaw.cos()) * 1.9;
                push_prop(
                    &mut props,
                    MeshId::Sandbag,
                    p + offset,
                    yaw + 0.3,
                    Vec3::new(1.0, 1.0, 1.0),
                    [1.0, 0.97, 0.93, 1.0],
                    Some(Vec3::new(2.3, 1.0, 0.82)),
                    false,
                );
            }
        }

        // ------------------------------------------------------------------
        // 3. Outer mid-ring supply caches / barrels
        // ------------------------------------------------------------------
        for i in 0..12 {
            let angle = (i as f32 / 12.0) * std::f32::consts::TAU + 0.42;
            let dist = rng.gen_range(31.0..41.0);
            let center = Vec2::new(angle.cos() * dist, angle.sin() * dist);
            let yaw = rng.gen_range(0.0..std::f32::consts::TAU);

            let num_crates = rng.gen_range(1..=3);
            for c in 0..num_crates {
                let jitter = Vec2::new(rng.gen_range(-1.5..1.5), rng.gen_range(-1.5..1.5));
                let s = rng.gen_range(0.85..1.25);
                let is_tall = c == 0 && rng.gen_bool(0.55);
                let sy = if is_tall { s * 1.35 } else { s };
                let tint = rng.gen_range(0.88..1.12);
                push_prop(
                    &mut props,
                    MeshId::Crate,
                    center + jitter,
                    yaw + rng.gen_range(-0.4..0.4),
                    Vec3::new(s, sy, s),
                    [tint, tint * 0.96, tint * 0.91, 1.0],
                    Some(Vec3::new(1.4 * s, 1.2 * sy, 1.4 * s)),
                    is_tall,
                );
            }

            if rng.gen_bool(0.65) {
                let b_off = Vec2::new(rng.gen_range(-2.3..2.3), rng.gen_range(-2.3..2.3));
                let is_red = rng.gen_bool(0.35);
                let col = if is_red {
                    [0.52, 0.16, 0.12, 1.0]
                } else {
                    [0.24, 0.33, 0.19, 1.0]
                };
                push_prop(
                    &mut props,
                    MeshId::Barrel,
                    center + b_off,
                    0.0,
                    Vec3::new(0.68, 1.0, 0.68),
                    col,
                    Some(Vec3::new(0.68, 1.0, 0.68)),
                    true,
                );
            }
        }

        // ------------------------------------------------------------------
        // 4. Scattered inner-outer battlefield cover sandbags
        // ------------------------------------------------------------------
        for i in 0..8 {
            let angle = (i as f32 / 8.0) * std::f32::consts::TAU;
            let dist = 16.0;
            let p = Vec2::new(angle.cos() * dist, angle.sin() * dist);
            let yaw = -angle + std::f32::consts::FRAC_PI_2;
            push_prop(
                &mut props,
                MeshId::Sandbag,
                p,
                yaw,
                Vec3::new(1.08, 1.0, 1.0),
                [1.02, 0.98, 0.94, 1.0],
                Some(Vec3::new(2.5, 1.0, 0.82)),
                false,
            );
        }

        // ------------------------------------------------------------------
        // 5. Perimeter forest of low-poly trees framing the arena
        // ------------------------------------------------------------------
        // Inner forest edge (some with trunk colliders)
        let inner_trees = 64;
        for i in 0..inner_trees {
            let angle = (i as f32 / inner_trees as f32) * std::f32::consts::TAU
                + rng.gen_range(-0.04..0.04);
            let dist = rng.gen_range(44.5..53.5);
            let p = Vec2::new(angle.cos() * dist, angle.sin() * dist);
            let sxz = rng.gen_range(0.85..1.45);
            let sy = rng.gen_range(0.9..1.65);
            let g_tint = rng.gen_range(0.82..1.18);
            let autumn = if rng.gen_bool(0.14) { 0.28 } else { 0.0 };
            let collider = if p.x.abs() < arena_half_size + 1.5 && p.y.abs() < arena_half_size + 1.5 {
                Some(Vec3::new(0.75 * sxz, 5.5 * sy, 0.75 * sxz))
            } else {
                None
            };
            push_prop(
                &mut props,
                MeshId::Tree,
                p,
                rng.gen_range(0.0..std::f32::consts::TAU),
                Vec3::new(sxz, sy, sxz),
                [g_tint + autumn, g_tint, g_tint * 0.92, 1.0],
                collider,
                collider.is_some(),
            );
        }

        // Outer dense backdrop forest (no colliders, cheap instancing)
        let outer_trees = 110;
        for _ in 0..outer_trees {
            let angle = rng.gen_range(0.0..std::f32::consts::TAU);
            let dist = rng.gen_range(54.0..76.0);
            let p = Vec2::new(angle.cos() * dist, angle.sin() * dist);
            let sxz = rng.gen_range(1.0..1.9);
            let sy = rng.gen_range(1.0..2.1);
            let tint = rng.gen_range(0.74..1.08);
            push_prop(
                &mut props,
                MeshId::Tree,
                p,
                rng.gen_range(0.0..std::f32::consts::TAU),
                Vec3::new(sxz, sy, sxz),
                [tint, tint * 1.02, tint * 0.92, 1.0],
                None,
                false,
            );
        }

        // A few landmark trees inside the mid-outer ring for silhouettes
        let landmark_trees = [
            Vec2::new(26.0, 22.0),
            Vec2::new(-28.0, 20.0),
            Vec2::new(24.0, -29.0),
            Vec2::new(-25.0, -26.0),
            Vec2::new(36.0, -4.0),
            Vec2::new(-37.0, 6.0),
        ];
        for (k, p) in landmark_trees.into_iter().enumerate() {
            let sxz = rng.gen_range(1.0..1.3);
            let sy = rng.gen_range(1.1..1.45);
            push_prop(
                &mut props,
                if k % 2 == 0 { MeshId::DeadTree } else { MeshId::Tree },
                p,
                rng.gen_range(0.0..std::f32::consts::TAU),
                Vec3::new(sxz, sy, sxz),
                [1.04, 1.08, 0.96, 1.0],
                Some(Vec3::new(0.8 * sxz, 5.5 * sy, 0.8 * sxz)),
                true,
            );
        }

        // ------------------------------------------------------------------
        // 6. Points of interest: farmhouse ruins, watchtower, burned truck,
        //    fuel depot and barbed-wire lines (colliders are folded into
        //    the same static CSR grid).
        // ------------------------------------------------------------------
        add_earth_landmarks(&mut props, &mut rng);
        add_earth_dressing(&mut props);

        Self::finalize(props, arena_half_size, MapId::EarthOutpost, [1.0, 1.0, 1.0, 1.0])
    }

    /// LV-426 alien hive: dark resin plain, twisted hive spires, egg clusters, resin walls,
    /// and the landed dropship with a small colonial supply drop next to its ramp.
    fn generate_alien_hive() -> Self {
        let mut rng = StdRng::seed_from_u64(0x0426_A11E_4E57);
        let mut props = Vec::with_capacity(320);
        let arena_half_size = 52.0;
        let tau = std::f32::consts::TAU;

        // 1. Landed dropship: collider-only prop (rendered by the cinematic so it can fly in).
        {
            let base_y = terrain_height(DROPSHIP_PAD.x, DROPSHIP_PAD.y);
            let pos = Vec3::new(DROPSHIP_PAD.x, base_y, DROPSHIP_PAD.y);
            let rotation = Quat::from_rotation_y(DROPSHIP_YAW);
            let model = glam::Mat4::from_rotation_translation(rotation, pos);
            // Hull spans local z -5..7.6 (rotated by PI -> world z -24.6..-12)
            let collider = Aabb {
                min: Vec3::new(pos.x - 5.6, base_y, pos.z - 7.6),
                max: Vec3::new(pos.x + 5.6, base_y + 4.6, pos.z + 4.6),
            };
            props.push(StaticProp {
                mesh: MeshId::Dropship,
                transform: Transform {
                    position: pos,
                    rotation,
                    scale: Vec3::ONE,
                },
                color: [0.78, 0.82, 0.80, 1.0],
                instance: InstanceRaw::new(model, [0.78, 0.82, 0.80, 1.0]),
                center: pos + Vec3::new(0.0, 2.5, -1.3),
                radius: 9.5,
                collider: Some(collider),
                blocks_bullets: true,
                dynamic: false,
            });
        }

        // 2. Colonial supply drop beside the ramp (cover for the squad).
        for (off, yaw) in [
            (Vec2::new(-4.6, 7.0), 0.2_f32),
            (Vec2::new(-5.4, 5.4), -0.35),
            (Vec2::new(4.8, 6.6), 0.5),
        ] {
            push_prop(
                &mut props,
                MeshId::Crate,
                DROPSHIP_PAD + off,
                yaw,
                Vec3::ONE,
                [0.62, 0.70, 0.66, 1.0],
                Some(Vec3::new(1.4, 1.2, 1.4)),
                true,
            );
        }
        push_prop(
            &mut props,
            MeshId::Barrel,
            DROPSHIP_PAD + Vec2::new(5.8, 5.0),
            0.0,
            Vec3::new(0.68, 1.0, 0.68),
            [0.55, 0.42, 0.14, 1.0],
            Some(Vec3::new(0.68, 1.0, 0.68)),
            true,
        );

        // 3. Mid-ring hive spires (tall cover / choke points). Leave the dropship lane clear.
        let spire_count = 14;
        for i in 0..spire_count {
            let angle = (i as f32 / spire_count as f32) * tau + rng.gen_range(-0.12..0.12);
            let dist = rng.gen_range(18.0..32.0);
            let p = Vec2::new(angle.cos() * dist, angle.sin() * dist);
            if (p - DROPSHIP_PAD).length() < 12.0 {
                continue;
            }
            let s = rng.gen_range(0.75..1.25);
            let sy = rng.gen_range(0.8..1.35);
            let tint = rng.gen_range(0.85..1.1);
            push_prop(
                &mut props,
                MeshId::AlienHiveSpire,
                p,
                rng.gen_range(0.0..tau),
                Vec3::new(s, sy, s),
                [0.52 * tint, 0.62 * tint, 0.60 * tint, 1.0],
                Some(Vec3::new(1.9 * s, 7.0 * sy, 1.9 * s)),
                true,
            );
        }

        // 4. Secreted resin barricades.
        for i in 0..9 {
            let base_angle = (i as f32 / 9.0) * tau + 0.35;
            let dist = rng.gen_range(22.0..34.0);
            let p = Vec2::new(base_angle.cos() * dist, base_angle.sin() * dist);
            if (p - DROPSHIP_PAD).length() < 12.0 {
                continue;
            }
            let yaw = base_angle + rng.gen_range(-0.4..0.4);
            let sx = rng.gen_range(1.0..1.5);
            let sy = rng.gen_range(1.0..1.4);
            push_prop(
                &mut props,
                MeshId::ResinWall,
                p,
                yaw,
                Vec3::new(sx, sy, 1.0),
                [0.52, 0.62, 0.62, 1.0],
                Some(Vec3::new(4.0 * sx, 2.4 * sy, 0.72)),
                true,
            );
        }

        // 5. Egg clusters (low, walkable-around obstacles that do not stop bullets).
        for i in 0..7 {
            let angle = (i as f32 / 7.0) * tau + rng.gen_range(-0.2..0.2) + 0.9;
            let dist = rng.gen_range(26.0..42.0);
            let center = Vec2::new(angle.cos() * dist, angle.sin() * dist);
            if (center - DROPSHIP_PAD).length() < 14.0 {
                continue;
            }
            let n = rng.gen_range(4..=7);
            for _ in 0..n {
                let off = Vec2::new(rng.gen_range(-2.4..2.4), rng.gen_range(-2.4..2.4));
                let s = rng.gen_range(0.85..1.15);
                push_prop(
                    &mut props,
                    MeshId::AlienEgg,
                    center + off,
                    rng.gen_range(0.0..tau),
                    Vec3::splat(s),
                    [0.95, 0.92, 0.85, 1.0],
                    Some(Vec3::new(0.8 * s, 1.0 * s, 0.8 * s)),
                    false,
                );
            }
        }

        // 6. Dense hive wall framing the arena (inner ring collides, outer backdrop does not).
        let inner = 40;
        for i in 0..inner {
            let angle = (i as f32 / inner as f32) * tau + rng.gen_range(-0.05..0.05);
            let dist = rng.gen_range(45.0..53.0);
            let p = Vec2::new(angle.cos() * dist, angle.sin() * dist);
            let s = rng.gen_range(1.1..1.8);
            let sy = rng.gen_range(1.0..1.9);
            let tint = rng.gen_range(0.75..1.0);
            let inside = p.x.abs() < arena_half_size + 1.5 && p.y.abs() < arena_half_size + 1.5;
            let collider = if inside {
                Some(Vec3::new(1.9 * s, 7.0 * sy, 1.9 * s))
            } else {
                None
            };
            push_prop(
                &mut props,
                MeshId::AlienHiveSpire,
                p,
                rng.gen_range(0.0..tau),
                Vec3::new(s, sy, s),
                [0.44 * tint, 0.55 * tint, 0.56 * tint, 1.0],
                collider,
                collider.is_some(),
            );
        }
        for _ in 0..60 {
            let angle = rng.gen_range(0.0..tau);
            let dist = rng.gen_range(55.0..76.0);
            let p = Vec2::new(angle.cos() * dist, angle.sin() * dist);
            let s = rng.gen_range(1.5..2.6);
            let sy = rng.gen_range(1.4..2.6);
            push_prop(
                &mut props,
                MeshId::AlienHiveSpire,
                p,
                rng.gen_range(0.0..tau),
                Vec3::new(s, sy, s),
                [0.38, 0.50, 0.54, 1.0],
                None,
                false,
            );
        }

        add_hive_dressing(&mut props);
        Self::finalize(props, arena_half_size, MapId::AlienHive, [1.0, 1.0, 1.0, 1.0])
    }

    /// Indexes all static colliders once into a flat 64x64 CSR grid that covers the arena.
    fn finalize(
        props: Vec<StaticProp>,
        arena_half_size: f32,
        map_id: MapId,
        terrain_tint: [f32; 4],
    ) -> Self {
        let mut collider_grid = SpatialGrid::new(cell_for(arena_half_size, 2.0));
        for (idx, prop) in props.iter().enumerate() {
            if let Some(aabb) = &prop.collider {
                collider_grid.insert_aabb(
                    idx,
                    Vec2::new(aabb.min.x, aabb.min.z),
                    Vec2::new(aabb.max.x, aabb.max.z),
                );
            }
        }
        collider_grid.finalize();

        let grass = if map_id == MapId::EarthOutpost { scatter_grass(&props) } else { Vec::new() };
        Self {
            props,
            grass,
            arena_half_size,
            walk_half: arena_half_size,
            map_id,
            terrain_tint,
            spawn_points: Vec::new(),
            sirens: Vec::new(),
            signs: Vec::new(),
            spill_lights: Vec::new(),
            alarm: false,
            breaches: Vec::new(),
            roof: None,
            roof_hidden: false,
            collider_grid,
        }
    }

    /// Whether the ground at `p` can carry somebody on foot, props aside.
    pub fn walkable(&self, p: Vec2) -> bool {
        self.foothold(p, 0.3).distance_squared(p) < 1e-4
    }

    /// Closest ground to `p` for somebody on foot, `margin` meters away from any edge.
    pub fn foothold(&self, p: Vec2, margin: f32) -> Vec2 {
        match self.map_id {
            MapId::Carrier => crate::game::models::carrier::footing(p, margin),
            MapId::Fortress => crate::game::models::fortress::footing(p, margin),
            _ => p,
        }
    }

    /// Resolves a horizontal circle against arena boundaries and nearby static prop colliders.
    pub fn resolve_circle(&self, mut pos: Vec2, radius: f32) -> Vec2 {
        // Two relaxation passes keep corner sliding silky smooth.
        for _ in 0..2 {
            let cur = pos;
            self.collider_grid.for_each_in_radius(cur, radius, |idx| {
                if let Some(aabb) = &self.props[idx].collider {
                    pos = aabb.resolve_circle_xz(pos, radius);
                }
            });
        }

        let limit = self.arena_half_size - radius;
        pos.x = pos.x.clamp(-limit, limit);
        pos.y = pos.y.clamp(-limit, limit);
        self.foothold(pos, 0.3)
    }

    /// Distance to the wall or ground that stops a bullet, if it is closer than `range`.
    pub fn trace(&self, origin: Vec3, dir: Vec3, range: f32) -> Option<(f32, Surface)> {
        let end = origin + dir * range;
        let mut best = range;
        let mut surface = None;
        self.collider_grid.for_each_in_aabb(Vec2::new(origin.x, origin.z), Vec2::new(end.x, end.z), |idx| {
            let prop = &self.props[idx];
            if !prop.blocks_bullets {
                return;
            }
            if let Some(t) = prop.collider.as_ref().and_then(|c| c.enter_ray(origin, dir)) {
                if t < best {
                    best = t;
                    surface = Some(Surface::Wall);
                }
            }
        });
        // Only a falling bullet, or one that starts low, can reach the ground.
        let mut s = 0.0_f32;
        while s < best {
            s = (s + 1.0).min(best);
            let p = origin + dir * s;
            let under = terrain_height(p.x, p.z) - p.y;
            if under > 0.0 {
                let prev = origin + dir * (s - 1.0).max(0.0);
                let over = (prev.y - terrain_height(prev.x, prev.z)).max(0.0);
                best = (s - 1.0).max(0.0) + over / (over + under);
                surface = Some(Surface::Ground);
                break;
            }
        }
        surface.map(|s| (best, s))
    }

    /// Shows the containers closed (and the alarm off) or torn open.
    pub fn set_breached(&mut self, breached: bool) {
        self.alarm &= breached;
        for &(closed, open) in &self.breaches {
            self.props[closed].transform.scale = if breached { Vec3::ZERO } else { Vec3::ONE };
            self.props[open].transform.scale = if breached { Vec3::ONE } else { Vec3::ZERO };
        }
    }

    /// Warning light: a lamp whose beam sweeps around it.
    fn render_beacon(&self, renderer: &mut Renderer, siren: &Siren, time: f32, lights: bool) {
        let color = if siren.kind == SirenKind::Red { [1.0, 0.07, 0.04] } else { [1.0, 0.42, 0.05] };
        let tint = |a: f32, k: f32| [color[0] * k, color[1] * k, color[2] * k, a];
        let turn = Quat::from_rotation_y(time * 4.4 + siren.phase * std::f32::consts::TAU);
        let mut part = |mesh, pos: Vec3, rot, size: Vec3, tint| {
            let m = glam::Mat4::from_scale_rotation_translation(size, rot, pos);
            renderer.submit(mesh, InstanceRaw::new(m, tint), pos, size.max_element() + 0.1);
        };
        let lit = if self.alarm { tint(3.4, 1.0) } else { tint(1.0, 0.35) };
        part(MeshId::Cylinder, siren.pos, Quat::IDENTITY, Vec3::new(0.24, 0.26, 0.24), lit);
        if self.alarm {
            for s in [-1.0f32, 1.0] {
                // Two short opposite beams
                let dir = turn * Vec3::Z * s;
                part(MeshId::Box, siren.pos + dir * 0.75, turn, Vec3::new(0.07, 0.10, 1.2), tint(1.9, 1.0));
            }
            if lights {
                renderer.push_point_light(siren.pos + turn * Vec3::new(0.0, -0.4, 3.0), 13.0, color, 4.2);
            }
        }
    }

    /// Submits terrain and all frustum-culled props to the instanced renderer using precomputed
    /// matrices, then the animated neon signs, siren lamps and their point lights.
    pub fn render(&self, renderer: &mut Renderer, time: f32) {
        let identity = InstanceRaw::new(glam::Mat4::IDENTITY, self.terrain_tint);
        let terrain = match self.map_id {
            MapId::EarthOutpost => MeshId::Terrain,
            MapId::AlienHive => MeshId::TerrainAlien,
            MapId::NeonCity => MeshId::TerrainCity,
            MapId::Blackstorm => MeshId::TerrainWaste,
            MapId::Refinery => MeshId::TerrainRefinery,
            MapId::Carrier | MapId::Fortress => MeshId::Sea,
            MapId::Antarctica => MeshId::TerrainIce,
            MapId::Jungle => MeshId::TerrainJungle,
        };
        renderer.submit_uncullable(terrain, identity);

        let eye = renderer.camera_pos();
        let tree_lod = renderer.by_mode([26.0, 42.0]);
        let grass_dist = renderer.by_mode([34.0, 52.0]);
        for (i, prop) in self.props.iter().enumerate() {
            if self.roof_hidden && self.roof == Some(i) {
                renderer.submit_static_shadow(prop.mesh, prop.instance, prop.center, prop.radius);
                continue;
            }
            // The dropship is drawn by the landing cinematic (it may still be airborne).
            if prop.dynamic || prop.mesh == MeshId::Dropship || prop.transform.scale == Vec3::ZERO {
                continue;
            }
            let far = |d: f32| prop.center.distance_squared(eye) > d * d;
            let mesh = match prop.mesh {
                MeshId::Tree if far(tree_lod) => MeshId::TreeLod,
                m => m,
            };
            renderer.submit_static(mesh, prop.instance, prop.center, prop.radius);
        }

        // Grass shrinks into the ground over the last 30% of its radius instead of popping.
        for g in &self.grass {
            let c = g.translation();
            let d2 = c.distance_squared(eye);
            if d2 > grass_dist * grass_dist {
                continue;
            }
            let k = ((1.0 - d2.sqrt() / grass_dist) / 0.3).min(1.0);
            let mut inst = *g;
            inst.scale_local_y(k);
            renderer.submit_static(MeshId::GrassPatch, inst, c, 1.9);
        }

        for sign in &self.signs {
            let prop = &self.props[sign.prop];
            let w = ((time * sign.rate + sign.phase) * std::f32::consts::TAU).sin() * 0.5 + 0.5;
            let k = w * w * (3.0 - 2.0 * w);
            let [a, b] = sign.colors;
            let inst = prop.instance.with_color([a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k, prop.color[3]]);
            renderer.submit(prop.mesh, inst, prop.center, prop.radius);
        }

        // The alarm cuts the lamps of the warehouse.
        for light in self.spill_lights.iter().filter(|l| !(self.alarm && refinery::inside(Vec2::new(l.pos.x, l.pos.z)))) {
            renderer.push_point_light(light.pos, light.radius, light.color, light.intensity);
        }

        for (i, siren) in self.sirens.iter().enumerate() {
            if matches!(siren.kind, SirenKind::Red | SirenKind::Orange) {
                self.render_beacon(renderer, siren, time, i % 3 != 2);
                continue;
            }
            let cycle = (time * 1.6 + siren.phase).fract();
            // Double strobe per half cycle: left lamp in the first half, right lamp in the second.
            let strobe = ((cycle * 2.0).fract() * 4.0).fract() < 0.55;
            let left_on = cycle < 0.5 && strobe;
            let right_on = cycle >= 0.5 && strobe;
            let (lc, rc) = match siren.kind {
                SirenKind::Police => ([1.0, 0.05, 0.04], [0.08, 0.25, 1.0]),
                _ => ([1.0, 0.06, 0.04], [1.0, 0.92, 0.85]),
            };
            for (side, on, c) in [(-1.0_f32, left_on, lc), (1.0, right_on, rc)] {
                let p = siren.pos + siren.rot * Vec3::new(side * 0.38, 0.0, 0.0);
                let m = glam::Mat4::from_scale_rotation_translation(Vec3::new(0.42, 0.16, 0.30), siren.rot, p);
                let (k, a) = if on { (1.0, 3.6) } else { (0.25, 1.02) };
                renderer.submit(
                    MeshId::Box,
                    InstanceRaw::new(m, [c[0] * k, c[1] * k, c[2] * k, a]),
                    p,
                    0.5,
                );
            }
            if left_on || right_on {
                let c = if left_on { lc } else { rc };
                renderer.push_point_light(siren.pos + Vec3::Y * 0.6, 11.0, c, 3.2);
            }
        }
    }
}

/// Walks from all around the arena, as the hostiles do, to the first landing point.
#[cfg(test)]
fn assert_reachable(world: &World) {
    let mut nav = crate::game::nav::Nav::new(world);
    let goal = crate::game::insertion::Insertion::pads(world.map_id)[0];
    for k in 0..32 {
        let from = Vec2::from_angle(k as f32 * std::f32::consts::TAU / 32.0) * world.arena_half_size * 0.9;
        let mut p = world.resolve_circle(from, 0.75);
        for _ in 0..2600 {
            p = world.resolve_circle(p + nav.steer(p, goal) * 0.1, 0.42);
        }
        assert!(p.distance(goal) < 2.0, "from {from}: stuck at {p}");
    }
}

/// Cell size of a `SpatialGrid` that covers an arena, at least `min`.
pub fn cell_for(arena_half_size: f32, min: f32) -> f32 {
    min.max((arena_half_size + 4.0) * 2.0 / toaster_engine::spatial::GRID_DIM as f32)
}

#[allow(clippy::too_many_arguments)]
fn push_prop(
    props: &mut Vec<StaticProp>,
    mesh: MeshId,
    xz: Vec2,
    yaw: f32,
    scale: Vec3,
    color: [f32; 4],
    local_box_size: Option<Vec3>,
    blocks_bullets: bool,
) {
    let base_y = terrain_height(xz.x, xz.y);
    let y = match mesh {
        MeshId::Barrel | MeshId::Cylinder | MeshId::Box => base_y + 0.5 * scale.y,
        _ => base_y,
    };
    let pos = Vec3::new(xz.x, y, xz.y);
    let rotation = Quat::from_rotation_y(yaw);
    let transform = Transform {
        position: pos,
        rotation,
        scale,
    };
    let model = glam::Mat4::from_scale_rotation_translation(scale, rotation, pos);
    let instance = InstanceRaw::new(model, color);

    let (center, radius, collider) = match mesh {
        MeshId::Tree | MeshId::DeadTree | MeshId::AlienHiveSpire => {
            let h = if mesh == MeshId::AlienHiveSpire { 7.0 } else { 5.5 } * scale.y;
            let r = 2.6 * scale.x.max(scale.z).max(h * 0.52);
            let col = local_box_size.map(|sz| Aabb {
                min: Vec3::new(xz.x - sz.x * 0.5, base_y, xz.y - sz.z * 0.5),
                max: Vec3::new(xz.x + sz.x * 0.5, base_y + sz.y, xz.y + sz.z * 0.5),
            });
            (Vec3::new(xz.x, base_y + h * 0.5, xz.y), r, col)
        }
        _ => {
            let sz = local_box_size.unwrap_or(Vec3::ONE * scale);
            let c = yaw.cos().abs();
            let s = yaw.sin().abs();
            // Slightly tighter than raw rotated bbox so angled walls/sandbags feel natural to walk past.
            let half_x = (sz.x * c + sz.z * s) * 0.44;
            let half_z = (sz.x * s + sz.z * c) * 0.44;
            let col = local_box_size.map(|_| Aabb {
                min: Vec3::new(xz.x - half_x, base_y, xz.y - half_z),
                max: Vec3::new(xz.x + half_x, base_y + sz.y, xz.y + half_z),
            });
            let r = (sz * 0.55).length() + 0.35;
            (Vec3::new(xz.x, base_y + sz.y * 0.5, xz.y), r, col)
        }
    };

    props.push(StaticProp {
        mesh,
        transform,
        color,
        instance,
        center,
        radius,
        collider,
        blocks_bullets,
        dynamic: false,
    });
}

/// Purely visual static prop with an arbitrary rotation (no collider, never blocks bullets).
fn push_visual(props: &mut Vec<StaticProp>, mesh: MeshId, pos: Vec3, rotation: Quat, scale: Vec3, color: [f32; 4]) {
    let model = glam::Mat4::from_scale_rotation_translation(scale, rotation, pos);
    props.push(StaticProp {
        mesh,
        transform: Transform {
            position: pos,
            rotation,
            scale,
        },
        color,
        instance: InstanceRaw::new(model, color),
        center: pos,
        radius: scale.max_element() * 0.9 + 0.3,
        collider: None,
        blocks_bullets: false,
        dynamic: false,
    });
}

fn add_earth_landmarks(props: &mut Vec<StaticProp>, rng: &mut StdRng) {
    let tau = std::f32::consts::TAU;

    // Farmhouse ruins: 4 walls with a doorway gap and a collapsed roof slab, between supply caches.
    for (k, angle) in [0.42 + 0.5 / 12.0 * tau, 0.42 + 4.5 / 12.0 * tau, 0.42 + 8.5 / 12.0 * tau]
        .into_iter()
        .enumerate()
    {
        let c = Vec2::new(angle.cos(), angle.sin()) * 36.0;
        let yaw = angle + std::f32::consts::FRAC_PI_2;
        let fwd = Vec2::new(yaw.sin(), yaw.cos());
        let right = Vec2::new(fwd.y, -fwd.x);
        let grey = rng.gen_range(0.92..1.08);
        let col = [grey, grey * 0.97, grey * 0.93, 1.0];
        let walls = [
            (fwd * 3.2, yaw, 1.0),
            (-fwd * 3.2 + right * 1.4, yaw, 0.6), // doorway gap on the side facing the arena
            (right * 3.2, yaw + std::f32::consts::FRAC_PI_2, 1.0),
            (-right * 3.2, yaw + std::f32::consts::FRAC_PI_2, if k == 1 { 0.55 } else { 1.0 }),
        ];
        for (off, wyaw, sx) in walls {
            push_prop(props, MeshId::HouseWall, c + off, wyaw, Vec3::new(1.6 * sx, 1.15, 1.0), col, Some(Vec3::new(6.4 * sx, 2.76, 0.72)), true);
        }
        // Collapsed roof slab leaning into the interior + rubble
        let base = terrain_height(c.x, c.y);
        push_visual(
            props,
            MeshId::Box,
            Vec3::new(c.x, base + 1.2, c.y),
            Quat::from_rotation_y(yaw) * Quat::from_rotation_z(0.38),
            Vec3::new(5.6, 0.18, 4.2),
            [0.42, 0.30, 0.24, 1.0],
        );
        for _ in 0..4 {
            let off = Vec2::new(rng.gen_range(-2.2..2.2), rng.gen_range(-2.2..2.2));
            let p = c + off;
            let s = rng.gen_range(0.3..0.6);
            let tilt = Quat::from_euler(glam::EulerRot::YXZ, rng.gen_range(0.0..tau), rng.gen_range(-0.4..0.4) * 0.2, rng.gen_range(-0.4..0.4) * 0.2);
            push_visual(props, MeshId::Rubble, Vec3::new(p.x, terrain_height(p.x, p.y), p.y), tilt, Vec3::splat(s * 1.6), [1.0; 4]);
        }
    }

    // Wooden watchtower overlooking the outpost
    let tower = Vec2::new(-15.0, 13.0);
    push_visual(props, MeshId::Watchtower, Vec3::new(tower.x, terrain_height(tower.x, tower.y), tower.y), Quat::IDENTITY, Vec3::ONE, [1.0; 4]);
    if let Some(p) = props.last_mut() {
        p.center.y += 3.6;
        p.radius = 4.8;
    }
    // Invisible (zero-scale) leg colliders
    for (dx, dz) in [(-1.1_f32, -1.1_f32), (1.1, -1.1), (-1.1, 1.1), (1.1, 1.1)] {
        push_prop(props, MeshId::Box, tower + Vec2::new(dx, dz), 0.0, Vec3::ZERO, [1.0; 4], Some(Vec3::new(0.25, 5.0, 0.25)), false);
    }

    // Burned-out truck on the main road
    let truck = Vec2::new(14.0, -21.0);
    let tyaw = 0.35_f32;
    // Supply crates scattered earlier must not clip into the wreck
    props.retain(|p| p.mesh != MeshId::Crate || Vec2::new(p.center.x, p.center.z).distance(truck) > 4.0);
    push_prop(props, MeshId::Truck, truck, tyaw, Vec3::ONE, [1.0; 4], Some(Vec3::new(2.3, 2.8, 6.0)), true);

    // Fuel depot: barrel cluster + jerry cans behind sandbags
    let depot = Vec2::new(-31.0, -9.0);
    for i in 0..9 {
        let off = Vec2::new((i % 3) as f32 * 0.8 - 0.8, (i / 3) as f32 * 0.8 - 0.8);
        let col = if i % 4 == 0 { [0.55, 0.15, 0.10, 1.0] } else { [0.22, 0.30, 0.18, 1.0] };
        push_prop(props, MeshId::Barrel, depot + off, 0.0, Vec3::new(0.66, 1.0, 0.66), col, Some(Vec3::new(0.66, 1.0, 0.66)), true);
    }
    for (off, y) in [(Vec2::new(0.0, 2.3), 0.0_f32), (Vec2::new(2.3, 0.0), 1.57)] {
        push_prop(props, MeshId::Sandbag, depot + off, y, Vec3::ONE, [1.0, 0.97, 0.92, 1.0], Some(Vec3::new(2.3, 1.0, 0.82)), false);
    }

    // Barbed-wire fence lines funnelling the northern approaches
    for (start, end) in [(Vec2::new(-10.0, 30.0), Vec2::new(6.0, 33.0)), (Vec2::new(30.0, 6.0), Vec2::new(33.0, -8.0))] {
        let d = end - start;
        let len = d.length();
        let dir = d / len;
        let fyaw = dir.x.atan2(dir.y);
        let posts = (len / 2.5) as i32;
        for k in 0..posts {
            let p = start + dir * ((k as f32 + 0.5) * len / posts as f32);
            let ground = Vec3::new(p.x, terrain_height(p.x, p.y), p.y);
            push_visual(props, MeshId::BarbedWire, ground, Quat::from_rotation_y(fyaw), Vec3::new(1.0, 1.0, len / posts as f32 / 2.5), [1.0; 4]);
        }
        let mid = start + d * 0.5;
        // Invisible (zero-scale) collider: fence blocks movement but not bullets
        push_prop(props, MeshId::Box, mid, fyaw, Vec3::ZERO, [1.0; 4], Some(Vec3::new(0.3, 1.2, len)), false);
    }
}

/// Rotation that stands a prop on the local terrain slope with the given heading.
fn on_slope(p: Vec2, yaw: f32) -> (Vec3, Quat) {
    let h = |dx: f32, dz: f32| terrain_height(p.x + dx, p.y + dz);
    let n = Vec3::new(h(-0.8, 0.0) - h(0.8, 0.0), 1.6, h(0.0, -0.8) - h(0.0, 0.8)).normalize();
    (Vec3::new(p.x, h(0.0, 0.0), p.y), Quat::from_rotation_arc(Vec3::Y, n) * Quat::from_rotation_y(yaw))
}

/// Projects a direction onto the square arena limit (52 m half size) plus a 1 m margin.
fn past_rim(p: Vec2) -> Vec2 {
    p * (53.0 / p.abs().max_element().max(1e-3))
}

/// Jittered-grid grass where the terrain painter also shows meadow, skipping prop footprints.
fn scatter_grass(props: &[StaticProp]) -> Vec<InstanceRaw> {
    let mut rng = StdRng::seed_from_u64(0x6EA5_5EED);
    let mut out = Vec::with_capacity(1400);
    let step = 1.9_f32;
    let n = (54.0 / step) as i32;
    for gx in -n..=n {
        for gz in -n..=n {
            let p = Vec2::new(gx as f32 + rng.gen_range(-0.45..0.45), gz as f32 + rng.gen_range(-0.45..0.45)) * step;
            let (yaw, s, dry) = (rng.gen_range(0.0..std::f32::consts::TAU), rng.gen_range(0.75..1.25), rng.gen_range(0.82..1.12));
            let cover = grass_cover(p.x, p.y);
            if cover < 0.35 {
                continue;
            }
            let blocked = props.iter().any(|q| {
                q.collider.is_some_and(|c| {
                    p.x > c.min.x - 0.7 && p.x < c.max.x + 0.7 && p.y > c.min.z - 0.7 && p.y < c.max.z + 0.7
                })
            });
            if blocked {
                continue;
            }
            let (pos, rot) = on_slope(p, yaw);
            let model = glam::Mat4::from_scale_rotation_translation(Vec3::new(s, s * (0.55 + 0.6 * cover), s), rot, pos);
            out.push(InstanceRaw::new(model, [dry * 1.03, dry, dry * 0.92, 1.0]));
        }
    }
    out
}

/// Visual-only debris and rocks. Uses its own RNG so gameplay layout stays bit-identical.
fn add_earth_dressing(props: &mut Vec<StaticProp>) {
    let tau = std::f32::consts::TAU;
    let mut rng = StdRng::seed_from_u64(0x0DEB_1215);
    // Rubble spilled at the foot of every ruined wall
    let walls: Vec<(Vec3, Quat)> = props.iter().filter(|p| p.mesh == MeshId::RuinWall).map(|p| (p.transform.position, p.transform.rotation)).collect();
    for (pos, rot) in walls {
        let side = if rng.gen_bool(0.5) { 1.0 } else { -1.0 };
        let o = pos + rot * Vec3::new(rng.gen_range(-1.6..1.6), 0.0, side * 0.55);
        let (g, q) = on_slope(Vec2::new(o.x, o.z), rng.gen_range(0.0..tau));
        push_visual(props, MeshId::Rubble, g, q, Vec3::splat(rng.gen_range(0.45..0.75)), [1.0; 4]);
    }
    for i in 0..70 {
        let (a, r) = (rng.gen_range(0.0..tau), rng.gen_range(14.0..54.0_f32));
        let p = Vec2::new(a.cos(), a.sin()) * r;
        // Ankle-high stones inside the arena; boulders only past the playable edge
        let s = if i % 4 == 0 { rng.gen_range(0.8..1.6) } else { rng.gen_range(0.10..0.28) };
        let p = if s > 0.5 { past_rim(p) * rng.gen_range(1.02..1.15) } else { p };
        let (g, q) = on_slope(p, rng.gen_range(0.0..tau));
        let k = rng.gen_range(0.8..1.1);
        push_visual(props, MeshId::Rock, g, q, Vec3::new(s, s * rng.gen_range(0.7..1.1), s), [k, k * 0.96, k * 0.88, 1.0]);
    }
}

/// Visual-only hive growth: resin roots, basalt boulders and vaulted arches at the arena rim.
fn add_hive_dressing(props: &mut Vec<StaticProp>) {
    let tau = std::f32::consts::TAU;
    let mut rng = StdRng::seed_from_u64(0x0A11_E4D0);
    for i in 0..58 {
        let a = i as f32 / 58.0 * tau + rng.gen_range(-0.2..0.2);
        let p = Vec2::new(a.cos(), a.sin()) * rng.gen_range(19.0..50.0_f32);
        let (g, q) = on_slope(p, rng.gen_range(0.0..tau));
        let s = rng.gen_range(0.8..1.7);
        if (p - DROPSHIP_PAD).length() > 11.0 {
            push_visual(props, MeshId::HiveTendrils, g, q, Vec3::new(s, s * 0.9, s), [0.44, 0.54, 0.54, 1.0]);
            if let Some(p) = props.last_mut() {
                p.radius = 3.4 * s;
            }
        }
    }
    for i in 0..90 {
        let p = Vec2::from_angle(rng.gen_range(0.0..tau)) * rng.gen_range(11.0..52.0_f32);
        let s = if i % 5 == 0 { rng.gen_range(1.0..2.2) } else { rng.gen_range(0.10..0.32) };
        let p = if s > 0.5 { past_rim(p) * rng.gen_range(1.02..1.15) } else { p };
        let (g, q) = on_slope(p, rng.gen_range(0.0..tau));
        push_visual(props, MeshId::Rock, g, q, Vec3::new(s, s * rng.gen_range(0.7..1.3), s), [0.55, 0.57, 0.62, 1.0]);
    }
    // Arches stand just past the square arena limit, so nobody can walk through their legs.
    for i in 0..9 {
        let a = i as f32 / 9.0 * tau + 0.2;
        let p = past_rim(Vec2::from_angle(a)) * 1.04;
        let ground = Vec3::new(p.x, terrain_height(p.x, p.y), p.y);
        let s = rng.gen_range(1.1..1.6);
        push_visual(props, MeshId::HiveArch, ground, Quat::from_rotation_y(std::f32::consts::FRAC_PI_2 - a), Vec3::splat(s), [0.46, 0.57, 0.58, 1.0]);
        if let Some(p) = props.last_mut() {
            p.center.y += 2.5 * s;
            p.radius = 5.2 * s;
        }
    }
}
