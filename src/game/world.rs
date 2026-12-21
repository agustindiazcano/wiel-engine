use glam::{Quat, Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use crate::engine::math::{Aabb, Transform};
use crate::engine::mesh::terrain_height;
use crate::engine::renderer::Renderer;
use crate::engine::spatial::SpatialGrid;
use crate::engine::types::{InstanceRaw, MapId, MeshId};

mod blackstorm;
mod city;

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

pub struct World {
    pub props: Vec<StaticProp>,
    pub arena_half_size: f32,
    pub map_id: MapId,
    /// Per-map terrain albedo multiplier (keeps a single shared terrain mesh / VBO).
    pub terrain_tint: [f32; 4],
    /// Map-specific hostile entry points (empty = ring around the arena).
    pub spawn_points: Vec<Vec2>,
    pub sirens: Vec<Siren>,
    pub signs: Vec<NeonSign>,
    pub spill_lights: Vec<SpillLight>,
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
                MeshId::Cylinder,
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
            MeshId::Cylinder,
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
                    MeshId::Cylinder,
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
        for p in landmark_trees {
            let sxz = rng.gen_range(1.0..1.3);
            let sy = rng.gen_range(1.1..1.45);
            push_prop(
                &mut props,
                MeshId::Tree,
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
        //    fuel depot and barbed-wire lines (all reuse existing meshes => 0 new draw calls
        //    beyond instancing; colliders are folded into the same static CSR grid).
        // ------------------------------------------------------------------
        add_earth_landmarks(&mut props, &mut rng);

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
                instance: InstanceRaw {
                    model: model.to_cols_array_2d(),
                    color: [0.78, 0.82, 0.80, 1.0],
                },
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
            MeshId::Cylinder,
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
                [0.48 * tint, 0.58 * tint, 0.58 * tint, 1.0],
                Some(Vec3::new(1.9 * s, 7.0 * sy, 1.9 * s)),
                true,
            );
        }

        // 4. Resin walls (reuse the ruin-wall silhouette, tinted wet obsidian-teal).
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
                MeshId::RuinWall,
                p,
                yaw,
                Vec3::new(sx, sy, 1.0),
                [0.46, 0.56, 0.58, 1.0],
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
                [0.40 * tint, 0.50 * tint, 0.52 * tint, 1.0],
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
                [0.32, 0.42, 0.45, 1.0],
                None,
                false,
            );
        }

        Self::finalize(props, arena_half_size, MapId::AlienHive, [1.0, 1.0, 1.0, 1.0])
    }

    /// Indexes all static colliders once into a flat 64x64 CSR grid ([-64, 64]m with 2m cells).
    fn finalize(
        props: Vec<StaticProp>,
        arena_half_size: f32,
        map_id: MapId,
        terrain_tint: [f32; 4],
    ) -> Self {
        let mut collider_grid = SpatialGrid::new(2.0);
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

        Self {
            props,
            arena_half_size,
            map_id,
            terrain_tint,
            spawn_points: Vec::new(),
            sirens: Vec::new(),
            signs: Vec::new(),
            spill_lights: Vec::new(),
            collider_grid,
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
        pos
    }

    /// 2D XZ slab raycast against tall bullet-blocking obstacles along the segment grid cells.
    /// Returns the closest hit parameter `t` in `0.0..=1.0`.
    pub fn raycast_obstacles(&self, a: Vec2, b: Vec2) -> Option<f32> {
        let mut closest_t: Option<f32> = None;

        self.collider_grid.for_each_in_aabb(a, b, |idx| {
            let prop = &self.props[idx];
            if !prop.blocks_bullets {
                return;
            }
            let Some(aabb) = &prop.collider else {
                return;
            };
            if let Some(t) = aabb.intersect_segment_xz(a, b) {
                if closest_t.map_or(true, |best| t < best) {
                    closest_t = Some(t);
                }
            }
        });

        closest_t
    }

    /// Submits terrain and all frustum-culled props to the instanced renderer using precomputed
    /// matrices, then the animated neon signs, siren lamps and their point lights.
    pub fn render(&self, renderer: &mut Renderer, time: f32) {
        let identity = InstanceRaw {
            model: glam::Mat4::IDENTITY.to_cols_array_2d(),
            color: self.terrain_tint,
        };
        let terrain = match self.map_id {
            MapId::EarthOutpost => MeshId::Terrain,
            MapId::AlienHive => MeshId::TerrainAlien,
            MapId::NeonCity => MeshId::TerrainCity,
            MapId::Blackstorm => MeshId::TerrainWaste,
        };
        renderer.submit_uncullable(terrain, identity);

        for prop in &self.props {
            // The dropship is drawn by the landing cinematic (it may still be airborne).
            if prop.dynamic || prop.mesh == MeshId::Dropship || prop.transform.scale == Vec3::ZERO {
                continue;
            }
            renderer.submit(prop.mesh, prop.instance, prop.center, prop.radius);
        }

        for sign in &self.signs {
            let prop = &self.props[sign.prop];
            let w = ((time * sign.rate + sign.phase) * std::f32::consts::TAU).sin() * 0.5 + 0.5;
            let k = w * w * (3.0 - 2.0 * w);
            let [a, b] = sign.colors;
            let mut inst = prop.instance;
            inst.color = [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k, prop.instance.color[3]];
            renderer.submit(prop.mesh, inst, prop.center, prop.radius);
        }

        for light in &self.spill_lights {
            renderer.push_point_light(light.pos, light.radius, light.color, light.intensity);
        }

        for siren in &self.sirens {
            let cycle = (time * 1.6 + siren.phase).fract();
            // Double strobe per half cycle: left lamp in the first half, right lamp in the second.
            let strobe = ((cycle * 2.0).fract() * 4.0).fract() < 0.55;
            let left_on = cycle < 0.5 && strobe;
            let right_on = cycle >= 0.5 && strobe;
            let (lc, rc) = match siren.kind {
                SirenKind::Police => ([1.0, 0.05, 0.04], [0.08, 0.25, 1.0]),
                SirenKind::Ambulance => ([1.0, 0.06, 0.04], [1.0, 0.92, 0.85]),
            };
            for (side, on, c) in [(-1.0_f32, left_on, lc), (1.0, right_on, rc)] {
                let p = siren.pos + siren.rot * Vec3::new(side * 0.38, 0.0, 0.0);
                let m = glam::Mat4::from_scale_rotation_translation(Vec3::new(0.42, 0.16, 0.30), siren.rot, p);
                let (k, a) = if on { (1.0, 3.6) } else { (0.25, 1.02) };
                renderer.submit(
                    MeshId::Box,
                    InstanceRaw { model: m.to_cols_array_2d(), color: [c[0] * k, c[1] * k, c[2] * k, a] },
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
        MeshId::Cylinder | MeshId::Box => base_y + 0.5 * scale.y,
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
    let instance = InstanceRaw {
        model: model.to_cols_array_2d(),
        color,
    };

    let (center, radius, collider) = match mesh {
        MeshId::Tree | MeshId::AlienHiveSpire => {
            let h = if mesh == MeshId::Tree { 5.5 } else { 7.0 } * scale.y;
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
        instance: InstanceRaw {
            model: model.to_cols_array_2d(),
            color,
        },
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
            push_prop(props, MeshId::RuinWall, c + off, wyaw, Vec3::new(1.6 * sx, 1.15, 1.0), col, Some(Vec3::new(6.4 * sx, 2.76, 0.72)), true);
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
            push_visual(
                props,
                MeshId::Box,
                Vec3::new(p.x, terrain_height(p.x, p.y) + s * 0.4, p.y),
                Quat::from_euler(glam::EulerRot::YXZ, rng.gen_range(0.0..tau), rng.gen_range(-0.4..0.4), rng.gen_range(-0.4..0.4)),
                Vec3::splat(s),
                [0.62, 0.60, 0.56, 1.0],
            );
        }
    }

    // Wooden watchtower overlooking the outpost
    let tower = Vec2::new(-15.0, 13.0);
    let tb = terrain_height(tower.x, tower.y);
    let wood = [0.40, 0.28, 0.18, 1.0];
    for (dx, dz) in [(-1.1_f32, -1.1_f32), (1.1, -1.1), (-1.1, 1.1), (1.1, 1.1)] {
        let p = tower + Vec2::new(dx, dz);
        push_prop(props, MeshId::Cylinder, p, 0.0, Vec3::new(0.22, 5.0, 0.22), wood, Some(Vec3::new(0.25, 5.0, 0.25)), false);
    }
    push_visual(props, MeshId::Box, Vec3::new(tower.x, tb + 4.6, tower.y), Quat::IDENTITY, Vec3::new(3.0, 0.2, 3.0), wood);
    for (dx, dz, sx, sz) in [(0.0_f32, 1.45_f32, 3.0_f32, 0.1_f32), (0.0, -1.45, 3.0, 0.1), (1.45, 0.0, 0.1, 3.0), (-1.45, 0.0, 0.1, 3.0)] {
        push_visual(props, MeshId::Box, Vec3::new(tower.x + dx, tb + 5.15, tower.y + dz), Quat::IDENTITY, Vec3::new(sx, 0.9, sz), wood);
    }
    push_visual(props, MeshId::Box, Vec3::new(tower.x, tb + 6.9, tower.y), Quat::from_rotation_y(0.785), Vec3::new(3.0, 0.15, 3.0), [0.30, 0.22, 0.15, 1.0]);
    // Ladder
    for k in 0..9 {
        push_visual(props, MeshId::Box, Vec3::new(tower.x, tb + 0.4 + k as f32 * 0.5, tower.y + 1.6), Quat::IDENTITY, Vec3::new(0.7, 0.06, 0.06), wood);
    }

    // Burned-out truck on the main road
    let truck = Vec2::new(14.0, -21.0);
    let tyaw = 0.35_f32;
    let trot = Quat::from_rotation_y(tyaw);
    let tby = terrain_height(truck.x, truck.y);
    let tp = |l: Vec3| Vec3::new(truck.x, tby, truck.y) + trot * l;
    let burnt = [0.16, 0.14, 0.13, 1.0];
    let rust = [0.36, 0.20, 0.12, 1.0];
    push_prop(props, MeshId::Box, truck, tyaw, Vec3::new(2.3, 0.5, 6.0), burnt, Some(Vec3::new(2.3, 2.8, 6.0)), true);
    push_visual(props, MeshId::Box, tp(Vec3::new(0.0, 1.55, 2.0)), trot, Vec3::new(2.2, 1.5, 1.8), rust); // cab
    push_visual(props, MeshId::Box, tp(Vec3::new(0.0, 1.35, -1.0)), trot * Quat::from_rotation_x(0.05), Vec3::new(2.3, 1.1, 3.8), burnt); // cargo bed
    for (wx, wz) in [(-1.15_f32, 2.0_f32), (1.15, 2.0), (-1.15, -1.8), (1.15, -1.8)] {
        push_visual(props, MeshId::Box, tp(Vec3::new(wx, 0.45, wz)), trot, Vec3::new(0.35, 0.9, 0.9), [0.08, 0.08, 0.08, 1.0]);
    }

    // Fuel depot: barrel cluster + jerry cans behind sandbags
    let depot = Vec2::new(-31.0, -9.0);
    for i in 0..9 {
        let off = Vec2::new((i % 3) as f32 * 0.8 - 0.8, (i / 3) as f32 * 0.8 - 0.8);
        let col = if i % 4 == 0 { [0.55, 0.15, 0.10, 1.0] } else { [0.22, 0.30, 0.18, 1.0] };
        push_prop(props, MeshId::Cylinder, depot + off, 0.0, Vec3::new(0.66, 1.0, 0.66), col, Some(Vec3::new(0.66, 1.0, 0.66)), true);
    }
    for (off, y) in [(Vec2::new(0.0, 2.3), 0.0_f32), (Vec2::new(2.3, 0.0), 1.57)] {
        push_prop(props, MeshId::Sandbag, depot + off, y, Vec3::ONE, [1.0, 0.97, 0.92, 1.0], Some(Vec3::new(2.3, 1.0, 0.82)), false);
    }

    // Barbed-wire fence lines (posts + strands) funnelling the northern approaches
    let steel = [0.30, 0.30, 0.31, 1.0];
    for (start, end) in [(Vec2::new(-10.0, 30.0), Vec2::new(6.0, 33.0)), (Vec2::new(30.0, 6.0), Vec2::new(33.0, -8.0))] {
        let d = end - start;
        let len = d.length();
        let dir = d / len;
        let fyaw = dir.x.atan2(dir.y);
        let posts = (len / 2.5) as i32;
        for k in 0..=posts {
            let p = start + dir * (k as f32 * len / posts as f32);
            let py = terrain_height(p.x, p.y);
            push_visual(props, MeshId::Box, Vec3::new(p.x, py + 0.6, p.y), Quat::from_rotation_y(fyaw), Vec3::new(0.08, 1.2, 0.08), [0.36, 0.26, 0.16, 1.0]);
        }
        let mid = start + d * 0.5;
        let my = terrain_height(mid.x, mid.y);
        for h in [0.35_f32, 0.75, 1.1] {
            push_visual(props, MeshId::Box, Vec3::new(mid.x, my + h, mid.y), Quat::from_rotation_y(fyaw), Vec3::new(0.02, 0.02, len), steel);
        }
        // Invisible (zero-scale) collider: fence blocks movement but not bullets
        push_prop(props, MeshId::Box, mid, fyaw, Vec3::ZERO, steel, Some(Vec3::new(0.3, 1.2, len)), false);
    }
}
