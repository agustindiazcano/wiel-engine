use glam::{Quat, Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use crate::engine::math::{Aabb, Transform};
use crate::engine::mesh::terrain_height;
use crate::engine::renderer::Renderer;
use crate::engine::spatial::SpatialGrid;
use crate::engine::types::{InstanceRaw, MapId, MeshId};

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
}

pub struct World {
    pub props: Vec<StaticProp>,
    pub arena_half_size: f32,
    pub map_id: MapId,
    /// Per-map terrain albedo multiplier (keeps a single shared terrain mesh / VBO).
    pub terrain_tint: [f32; 4],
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

    /// Submits terrain and all frustum-culled props to the instanced renderer using precomputed matrices.
    pub fn render(&self, renderer: &mut Renderer) {
        let identity = InstanceRaw {
            model: glam::Mat4::IDENTITY.to_cols_array_2d(),
            color: self.terrain_tint,
        };
        let terrain = match self.map_id {
            MapId::EarthOutpost => MeshId::Terrain,
            MapId::AlienHive => MeshId::TerrainAlien,
        };
        renderer.submit_uncullable(terrain, identity);

        for prop in &self.props {
            // The dropship is drawn by the landing cinematic (it may still be airborne).
            if prop.mesh == MeshId::Dropship {
                continue;
            }
            renderer.submit(prop.mesh, prop.instance, prop.center, prop.radius);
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
    });
}
