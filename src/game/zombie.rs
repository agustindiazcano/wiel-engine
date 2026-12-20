use glam::{Mat4, Quat, Vec2, Vec3};
use rand::Rng;

use crate::engine::mesh::terrain_height;
use crate::engine::renderer::Renderer;
use crate::engine::spatial::SpatialGrid;
use crate::engine::types::{InstanceRaw, MeshId};
use crate::game::world::World;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ZombieKind {
    Shambler,
    Runner,
    Brute,
}

pub struct BulletHit {
    pub pos_xz: Vec2,
    pub killed: bool,
    pub kind: ZombieKind,
}

/// Structure-of-Arrays (SoA) zombie storage for L1/L2 cache locality and SIMD auto-vectorization.
/// Hot physics/steering fields are kept in tightly packed parallel arrays separate from warm
/// gameplay/render attributes. Alive zombies have `death_timer[i] < 0.0` (typically `-1.0`);
/// collapsing corpses have `death_timer[i] >= 0.0` (avoids `Option<f32>` 8-byte padding).
pub struct ZombieManager {
    // Hot physics/steering arrays
    pos_x: Vec<f32>,
    pos_z: Vec<f32>,
    vel_x: Vec<f32>,
    vel_z: Vec<f32>,
    radius: Vec<f32>,
    speed: Vec<f32>,
    yaw: Vec<f32>,
    hp: Vec<f32>,
    max_hp: Vec<f32>,
    death_timer: Vec<f32>,

    // Warm gameplay/render arrays
    kind: Vec<ZombieKind>,
    damage: Vec<f32>,
    scale: Vec<f32>,
    tint_var: Vec<f32>,
    walk_phase: Vec<f32>,
    hit_flash: Vec<f32>,
    attack_cooldown: Vec<f32>,

    alive_cached: u32,

    pub grid: SpatialGrid,
    pub wave: u32,
    pub kills: u32,
    pub spawn_timer: f32,
    pub to_spawn: u32,
    pub total_wave_zombies: u32,
    pub wave_pause: f32,
    query_buf: Vec<usize>,
}

impl Default for ZombieManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ZombieManager {
    const CORPSE_LIFETIME: f32 = 2.6;
    const INITIAL_CAPACITY: usize = 256;

    pub fn new() -> Self {
        let cap = Self::INITIAL_CAPACITY;
        let mut mgr = Self {
            pos_x: Vec::with_capacity(cap),
            pos_z: Vec::with_capacity(cap),
            vel_x: Vec::with_capacity(cap),
            vel_z: Vec::with_capacity(cap),
            radius: Vec::with_capacity(cap),
            speed: Vec::with_capacity(cap),
            yaw: Vec::with_capacity(cap),
            hp: Vec::with_capacity(cap),
            max_hp: Vec::with_capacity(cap),
            death_timer: Vec::with_capacity(cap),

            kind: Vec::with_capacity(cap),
            damage: Vec::with_capacity(cap),
            scale: Vec::with_capacity(cap),
            tint_var: Vec::with_capacity(cap),
            walk_phase: Vec::with_capacity(cap),
            hit_flash: Vec::with_capacity(cap),
            attack_cooldown: Vec::with_capacity(cap),

            alive_cached: 0,

            grid: SpatialGrid::new(2.5),
            wave: 0,
            kills: 0,
            spawn_timer: 0.0,
            to_spawn: 0,
            total_wave_zombies: 0,
            wave_pause: 0.0,
            query_buf: Vec::with_capacity(32),
        };
        mgr.start_next_wave();
        mgr
    }

    pub fn reset(&mut self) {
        self.pos_x.clear();
        self.pos_z.clear();
        self.vel_x.clear();
        self.vel_z.clear();
        self.radius.clear();
        self.speed.clear();
        self.yaw.clear();
        self.hp.clear();
        self.max_hp.clear();
        self.death_timer.clear();

        self.kind.clear();
        self.damage.clear();
        self.scale.clear();
        self.tint_var.clear();
        self.walk_phase.clear();
        self.hit_flash.clear();
        self.attack_cooldown.clear();

        self.alive_cached = 0;

        self.grid.clear();
        self.wave = 0;
        self.kills = 0;
        self.spawn_timer = 0.0;
        self.to_spawn = 0;
        self.total_wave_zombies = 0;
        self.wave_pause = 0.0;
        self.start_next_wave();
    }

    #[inline]
    fn swap_remove_zombie(&mut self, idx: usize) {
        if self.death_timer[idx] < 0.0 {
            self.alive_cached = self.alive_cached.saturating_sub(1);
        }
        self.pos_x.swap_remove(idx);
        self.pos_z.swap_remove(idx);
        self.vel_x.swap_remove(idx);
        self.vel_z.swap_remove(idx);
        self.radius.swap_remove(idx);
        self.speed.swap_remove(idx);
        self.yaw.swap_remove(idx);
        self.hp.swap_remove(idx);
        self.max_hp.swap_remove(idx);
        self.death_timer.swap_remove(idx);

        self.kind.swap_remove(idx);
        self.damage.swap_remove(idx);
        self.scale.swap_remove(idx);
        self.tint_var.swap_remove(idx);
        self.walk_phase.swap_remove(idx);
        self.hit_flash.swap_remove(idx);
        self.attack_cooldown.swap_remove(idx);
    }

    #[inline]
    pub fn alive_count(&self) -> u32 {
        self.alive_cached
    }

    #[inline]
    pub fn remaining_in_wave(&self) -> u32 {
        self.alive_count() + self.to_spawn
    }

    /// Zero-allocation iterator helper invoking `f(head_world_pos, hp_ratio)` for every
    /// alive zombie that has taken damage.
    #[inline]
    pub fn for_each_damaged(&self, mut f: impl FnMut(Vec3, f32)) {
        let len = self.death_timer.len();
        for i in 0..len {
            if self.death_timer[i] >= 0.0 {
                continue;
            }
            let max_hp = self.max_hp[i];
            let hp = self.hp[i];
            if hp >= max_hp - 0.1 {
                continue;
            }
            let x = self.pos_x[i];
            let z = self.pos_z[i];
            let h = match self.kind[i] {
                ZombieKind::Brute => 2.45,
                ZombieKind::Runner => 1.72,
                ZombieKind::Shambler => 1.88,
            };
            let head_pos = Vec3::new(x, terrain_height(x, z) + h, z);
            let hp_ratio = (hp / max_hp.max(0.001)).clamp(0.0, 1.0);
            f(head_pos, hp_ratio);
        }
    }

    fn wave_size(wave: u32) -> u32 {
        match wave {
            0 => 12,
            1 => 12,
            2 => 24,
            3 => 40,
            4 => 65,
            5 => 95,
            6 => 130,
            w => 130 + (w - 6) * 40,
        }
    }

    fn start_next_wave(&mut self) {
        self.wave += 1;
        let count = Self::wave_size(self.wave);
        self.to_spawn = count;
        self.total_wave_zombies = count;
        self.spawn_timer = 0.25;
        self.wave_pause = 0.0;
    }

    fn spawn_one(&mut self, world: &World, player_pos: Vec2) {
        let mut rng = rand::thread_rng();
        let angle = rng.gen_range(0.0..std::f32::consts::TAU);
        let dist = rng.gen_range(40.0..48.5);
        let mut pos = Vec2::new(angle.cos() * dist, angle.sin() * dist);

        // Make sure we never pop directly on top of the player if they camp the edge.
        if (pos - player_pos).length() < 20.0 {
            let away = (pos - player_pos).normalize_or(Vec2::X);
            pos = player_pos + away * 32.0;
        }
        pos = world.resolve_circle(pos, 0.75);

        let kind = match self.wave {
            1 => ZombieKind::Shambler,
            2 => {
                if rng.gen_bool(0.28) {
                    ZombieKind::Runner
                } else {
                    ZombieKind::Shambler
                }
            }
            3 => {
                let roll: f32 = rng.gen();
                if roll < 0.12 {
                    ZombieKind::Brute
                } else if roll < 0.42 {
                    ZombieKind::Runner
                } else {
                    ZombieKind::Shambler
                }
            }
            _ => {
                let brute_chance = (0.12 + (self.wave as f32 - 3.0) * 0.025).min(0.22);
                let runner_chance = (0.30 + (self.wave as f32 - 3.0) * 0.02).min(0.38);
                let roll: f32 = rng.gen();
                if roll < brute_chance {
                    ZombieKind::Brute
                } else if roll < brute_chance + runner_chance {
                    ZombieKind::Runner
                } else {
                    ZombieKind::Shambler
                }
            }
        };

        let hp_scale = 1.0 + (self.wave.saturating_sub(1) as f32) * 0.08;
        let (hp, speed, radius, damage, scale) = match kind {
            ZombieKind::Shambler => (
                55.0 * hp_scale,
                rng.gen_range(2.25..2.85),
                0.48,
                11.0,
                rng.gen_range(0.96..1.08),
            ),
            ZombieKind::Runner => (
                36.0 * hp_scale,
                rng.gen_range(4.35..5.15),
                0.42,
                8.5,
                rng.gen_range(0.88..0.98),
            ),
            ZombieKind::Brute => (
                175.0 * hp_scale,
                rng.gen_range(1.75..2.20),
                0.76,
                22.0,
                rng.gen_range(1.38..1.52),
            ),
        };

        let to_player = (player_pos - pos).normalize_or(Vec2::Y);
        self.pos_x.push(pos.x);
        self.pos_z.push(pos.y);
        self.vel_x.push(0.0);
        self.vel_z.push(0.0);
        self.radius.push(radius);
        self.speed.push(speed);
        self.yaw.push(to_player.x.atan2(to_player.y));
        self.hp.push(hp);
        self.max_hp.push(hp);
        self.death_timer.push(-1.0);

        self.kind.push(kind);
        self.damage.push(damage);
        self.scale.push(scale);
        self.tint_var.push(rng.gen_range(0.86..1.14));
        self.walk_phase.push(rng.gen_range(0.0..std::f32::consts::TAU));
        self.hit_flash.push(0.0);
        self.attack_cooldown.push(rng.gen_range(0.0..0.3));

        self.alive_cached += 1;
    }

    /// Updates spawning, SpatialGrid rebuild, steering + separation, collision resolution,
    /// corpse collapse timers, and returns total melee damage dealt to the player this frame.
    pub fn update(
        &mut self,
        dt: f32,
        player_pos: Vec2,
        player_radius: f32,
        player_alive: bool,
        world: &World,
    ) -> f32 {
        // Wave spawning cadence scales up so huge hordes flood in smoothly.
        if self.to_spawn > 0 {
            self.spawn_timer -= dt;
            let spawn_interval = (0.55 / (1.0 + (self.wave as f32 - 1.0) * 0.65)).max(0.055);
            let max_per_frame = 4;
            let mut spawned = 0;
            while self.spawn_timer <= 0.0 && self.to_spawn > 0 && spawned < max_per_frame {
                self.spawn_one(world, player_pos);
                self.to_spawn -= 1;
                self.spawn_timer += spawn_interval;
                spawned += 1;
            }
        } else if self.alive_count() == 0 && player_alive {
            if self.wave_pause <= 0.0 {
                self.wave_pause = 2.6;
            } else {
                self.wave_pause -= dt;
                if self.wave_pause <= 0.0 {
                    self.start_next_wave();
                }
            }
        }

        // Rebuild spatial grid with alive zombies for O(1) separation & bullet checks.
        self.grid.clear();
        let len = self.death_timer.len();
        for i in 0..len {
            if self.death_timer[i] < 0.0 {
                self.grid.insert(i, Vec2::new(self.pos_x[i], self.pos_z[i]));
            }
        }
        self.grid.finalize();

        // Compute steering & separation forces over tightly packed SoA slices.
        let mut total_player_damage = 0.0;
        let blend = 1.0 - (-8.0 * dt).exp();
        let yaw_blend = (10.0 * dt).min(1.0);
        for i in 0..len {
            let death_t = self.death_timer[i];
            if death_t >= 0.0 {
                self.death_timer[i] = death_t + dt;
                self.hit_flash[i] = (self.hit_flash[i] - dt * 5.0).max(0.0);
                continue;
            }

            let px = self.pos_x[i];
            let pz = self.pos_z[i];
            let pos = Vec2::new(px, pz);
            let radius = self.radius[i];
            let speed = self.speed[i];
            let kind = self.kind[i];
            let damage = self.damage[i];

            self.hit_flash[i] = (self.hit_flash[i] - dt * 5.5).max(0.0);
            self.attack_cooldown[i] = (self.attack_cooldown[i] - dt).max(0.0);

            // O(1) spatial grid neighbor query for crowd separation
            let sep_radius = radius * 2.35;
            self.query_buf.clear();
            self.grid.query_radius(pos, sep_radius, &mut self.query_buf);

            let mut sep_x = 0.0_f32;
            let mut sep_z = 0.0_f32;
            for &j in &self.query_buf {
                if j == i || j >= len {
                    continue;
                }
                if self.death_timer[j] >= 0.0 {
                    continue;
                }
                let dx = px - self.pos_x[j];
                let dz = pz - self.pos_z[j];
                let min_dist = radius + self.radius[j];
                let dist_sq = dx * dx + dz * dz;
                if dist_sq > 1e-6 && dist_sq < min_dist * min_dist {
                    let dist = dist_sq.sqrt();
                    let factor = ((min_dist - dist) / min_dist) * (4.5 / dist);
                    sep_x += dx * factor;
                    sep_z += dz * factor;
                } else if dist_sq <= 1e-6 {
                    let angle = i as f32;
                    sep_x += angle.cos() * 0.5;
                    sep_z += angle.sin() * 0.5;
                }
            }

            let to_player = player_pos - pos;
            let dist_to_player = to_player.length();
            let dir_to_player = if dist_to_player > 0.001 {
                to_player / dist_to_player
            } else {
                Vec2::Y
            };

            let seek_vel = if player_alive {
                dir_to_player * speed
            } else {
                // Slow dramatic milling when player is dead
                let wander = (self.walk_phase[i] * 0.25).sin();
                Vec2::new(wander.cos(), wander.sin()) * (speed * 0.28)
            };

            let desired_vel = seek_vel + Vec2::new(sep_x, sep_z) * (speed * 0.55);
            let cur_vel = Vec2::new(self.vel_x[i], self.vel_z[i]);
            let vel = cur_vel.lerp(desired_vel, blend);
            let max_speed = speed * 1.3;
            let vel_len_sq = vel.length_squared();
            let clamped_vel = if vel_len_sq > max_speed * max_speed {
                vel * (max_speed / vel_len_sq.sqrt())
            } else {
                vel
            };

            let new_pos = world.resolve_circle(pos + clamped_vel * dt, radius);
            self.vel_x[i] = clamped_vel.x;
            self.vel_z[i] = clamped_vel.y;
            self.pos_x[i] = new_pos.x;
            self.pos_z[i] = new_pos.y;

            let move_speed = clamped_vel.length();
            let anim_rate = match kind {
                ZombieKind::Runner => 3.0,
                ZombieKind::Brute => 1.55,
                ZombieKind::Shambler => 2.15,
            };
            self.walk_phase[i] += dt * move_speed.max(0.5) * anim_rate;

            let face_dir = if player_alive && dist_to_player < 5.0 {
                dir_to_player
            } else if move_speed > 0.25 {
                clamped_vel / move_speed
            } else {
                dir_to_player
            };
            let target_yaw = face_dir.x.atan2(face_dir.y);
            self.yaw[i] = lerp_angle(self.yaw[i], target_yaw, yaw_blend);

            // Melee attack check
            if player_alive
                && dist_to_player <= radius + player_radius + 0.42
                && self.attack_cooldown[i] <= 0.0
            {
                total_player_damage += damage;
                self.attack_cooldown[i] = match kind {
                    ZombieKind::Runner => 0.65,
                    ZombieKind::Brute => 1.15,
                    ZombieKind::Shambler => 0.90,
                };
            }
        }

        // Despawn fully decayed corpses in O(1) each via swap_remove
        let mut i = 0;
        while i < self.death_timer.len() {
            if self.death_timer[i] >= Self::CORPSE_LIFETIME {
                self.swap_remove_zombie(i);
            } else {
                i += 1;
            }
        }

        // Re-sync grid after movement & removals so bullet raycasts right after update stay exact.
        self.grid.clear();
        for i in 0..self.death_timer.len() {
            if self.death_timer[i] < 0.0 {
                self.grid.insert(i, Vec2::new(self.pos_x[i], self.pos_z[i]));
            }
        }
        self.grid.finalize();

        total_player_damage
    }

    /// O(1)-cell accelerated bullet segment raycast against alive zombies.
    /// Respects `max_t` (e.g., from obstacle raycast) and applies damage if hit.
    pub fn raycast_and_hit(
        &mut self,
        a: Vec2,
        b: Vec2,
        max_t: f32,
        damage: f32,
        knockback_dir: Vec2,
    ) -> Option<BulletHit> {
        let seg = b - a;
        let seg_len = seg.length();
        if seg_len < 1e-4 {
            return None;
        }
        let seg_len_sq = seg_len * seg_len;
        let step_dist = 2.0_f32;
        let steps = ((seg_len * max_t) / step_dist).ceil().max(1.0) as usize;

        let mut best_idx: Option<usize> = None;
        let mut best_t = max_t;
        let len = self.death_timer.len();

        for s in 0..=steps {
            let frac = (s as f32 / steps as f32) * max_t;
            let sample = a + seg * frac;
            self.query_buf.clear();
            self.grid.query_radius(sample, 2.35, &mut self.query_buf);

            for &idx in &self.query_buf {
                if idx >= len || self.death_timer[idx] >= 0.0 {
                    continue;
                }

                let z_pos = Vec2::new(self.pos_x[idx], self.pos_z[idx]);
                let t = ((z_pos - a).dot(seg) / seg_len_sq).clamp(0.0, 1.0);
                if t >= best_t {
                    continue;
                }
                let closest = a + seg * t;
                let hit_radius = self.radius[idx] + 0.16;
                if (z_pos - closest).length_squared() <= hit_radius * hit_radius {
                    best_t = t;
                    best_idx = Some(idx);
                }
            }
            // Early exit once we've marched safely past the closest confirmed hit.
            if best_idx.is_some() && frac > best_t + 0.08 {
                break;
            }
        }

        let idx = best_idx?;
        let kind = self.kind[idx];
        self.hp[idx] -= damage;
        self.hit_flash[idx] = 1.0;

        let kb = match kind {
            ZombieKind::Brute => 1.8,
            ZombieKind::Runner => 5.2,
            ZombieKind::Shambler => 3.8,
        };
        self.vel_x[idx] += knockback_dir.x * kb;
        self.vel_z[idx] += knockback_dir.y * kb;

        let killed = self.hp[idx] <= 0.0;
        if killed {
            self.hp[idx] = 0.0;
            self.death_timer[idx] = 0.0;
            self.alive_cached = self.alive_cached.saturating_sub(1);
            self.kills += 1;
        }

        Some(BulletHit {
            pos_xz: a + seg * best_t,
            killed,
            kind,
        })
    }

    pub fn render(&self, renderer: &mut Renderer) {
        let len = self.death_timer.len();
        for i in 0..len {
            let px = self.pos_x[i];
            let pz = self.pos_z[i];
            let base_y = terrain_height(px, pz);
            let root_pos = Vec3::new(px, base_y, pz);
            let yaw_rot = Quat::from_rotation_y(self.yaw[i]);
            let death_t = self.death_timer[i];
            let is_alive = death_t < 0.0;
            let kind = self.kind[i];
            let tint = self.tint_var[i];
            let scale = self.scale[i];
            let walk_phase = self.walk_phase[i];
            let hit_flash = self.hit_flash[i];

            let (collapse, sink) = if !is_alive {
                let c = (death_t / 0.34).min(1.0);
                let ease = 1.0 - (1.0 - c) * (1.0 - c);
                let late_sink = ((death_t - 1.6) / 1.0).clamp(0.0, 1.0) * 0.45;
                (ease, late_sink)
            } else {
                (0.0, 0.0)
            };

            let (base_body, base_head, base_limb, forward_lean) = match kind {
                ZombieKind::Shambler => (
                    [0.35 * tint, 0.46 * tint, 0.27 * tint, 1.0],
                    [0.42 * tint, 0.54 * tint, 0.33 * tint, 1.0],
                    [0.24 * tint, 0.29 * tint, 0.20 * tint, 1.0],
                    0.22,
                ),
                ZombieKind::Runner => (
                    [0.54 * tint, 0.28 * tint, 0.24 * tint, 1.0],
                    [0.62 * tint, 0.35 * tint, 0.30 * tint, 1.0],
                    [0.32 * tint, 0.20 * tint, 0.19 * tint, 1.0],
                    0.42,
                ),
                ZombieKind::Brute => (
                    [0.29 * tint, 0.21 * tint, 0.34 * tint, 1.0],
                    [0.36 * tint, 0.28 * tint, 0.40 * tint, 1.0],
                    [0.21 * tint, 0.17 * tint, 0.25 * tint, 1.0],
                    0.16,
                ),
            };

            let flash_col = [1.8, 1.5, 1.2, 1.0];
            let fade = if collapse > 0.0 { 0.62 } else { 1.0 };
            let body_col = lerp_col(scale_rgb(base_body, fade), flash_col, hit_flash);
            let head_col = lerp_col(scale_rgb(base_head, fade), flash_col, hit_flash);
            let limb_col = lerp_col(scale_rgb(base_limb, fade), flash_col, hit_flash);

            let alive_mult = if is_alive { 1.0 } else { 0.0 };
            let swing = walk_phase.sin() * 0.68 * alive_mult;
            let bob = (walk_phase * 2.0).abs().sin() * 0.055 * alive_mult;
            let sway = (walk_phase * 0.7).sin() * 0.12 * alive_mult;

            let death_rot = Quat::from_rotation_x(-collapse * std::f32::consts::FRAC_PI_2);
            let root = Mat4::from_scale_rotation_translation(
                Vec3::splat(scale),
                yaw_rot * death_rot * Quat::from_rotation_z(sway),
                root_pos + Vec3::new(0.0, bob - sink, 0.0),
            );

            let cull_center = root_pos + Vec3::new(0.0, 0.9 * scale, 0.0);
            let cull_radius = 1.45 * scale;

            // Torso hunched forward
            let torso_w = if kind == ZombieKind::Brute { 1.28 } else { 0.96 };
            let torso = root
                * Mat4::from_translation(Vec3::new(0.0, 0.95, 0.0))
                * Mat4::from_rotation_x(forward_lean)
                * Mat4::from_scale(Vec3::new(torso_w, 1.0, 0.90));
            submit_part(renderer, MeshId::HumanoidBody, torso, body_col, cull_center, cull_radius);

            // Head lunging forward
            let head = root
                * Mat4::from_translation(Vec3::new(0.0, 1.46, forward_lean * 0.45))
                * Mat4::from_rotation_x(forward_lean * 0.4)
                * Mat4::from_scale(Vec3::splat(0.95));
            submit_part(renderer, MeshId::HumanoidHead, head, head_col, cull_center, cull_radius);

            // Shambling legs (mesh pivot is at top y=0, extends down to -0.65)
            let left_leg = root
                * Mat4::from_translation(Vec3::new(-0.17, 0.65, 0.0))
                * Mat4::from_rotation_x(swing);
            let right_leg = root
                * Mat4::from_translation(Vec3::new(0.17, 0.65, 0.0))
                * Mat4::from_rotation_x(-swing);
            submit_part(renderer, MeshId::HumanoidLimb, left_leg, limb_col, cull_center, cull_radius);
            submit_part(renderer, MeshId::HumanoidLimb, right_leg, limb_col, cull_center, cull_radius);

            // Outstretched reaching arms
            let reach_l = -std::f32::consts::FRAC_PI_2 + 0.25 + swing * 0.24;
            let reach_r = -std::f32::consts::FRAC_PI_2 + 0.18 - swing * 0.24;
            let arm_scale = if kind == ZombieKind::Brute {
                Vec3::new(1.15, 1.12, 1.15)
            } else {
                Vec3::new(0.76, 0.96, 0.76)
            };
            let arm_offset_x = if kind == ZombieKind::Brute { 0.38 } else { 0.29 };

            let left_arm = root
                * Mat4::from_translation(Vec3::new(-arm_offset_x, 1.24, forward_lean * 0.25))
                * Mat4::from_rotation_x(reach_l)
                * Mat4::from_scale(arm_scale);
            let right_arm = root
                * Mat4::from_translation(Vec3::new(arm_offset_x, 1.24, forward_lean * 0.25))
                * Mat4::from_rotation_x(reach_r)
                * Mat4::from_scale(arm_scale);
            submit_part(renderer, MeshId::HumanoidLimb, left_arm, head_col, cull_center, cull_radius);
            submit_part(renderer, MeshId::HumanoidLimb, right_arm, head_col, cull_center, cull_radius);
        }
    }
}

#[inline]
fn submit_part(
    renderer: &mut Renderer,
    mesh: MeshId,
    model: Mat4,
    color: [f32; 4],
    center: Vec3,
    radius: f32,
) {
    renderer.submit(
        mesh,
        InstanceRaw {
            model: model.to_cols_array_2d(),
            color,
        },
        center,
        radius,
    );
}

#[inline]
fn lerp_col(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

#[inline]
fn scale_rgb(c: [f32; 4], s: f32) -> [f32; 4] {
    [c[0] * s, c[1] * s, c[2] * s, c[3]]
}

#[inline]
fn lerp_angle(a: f32, b: f32, t: f32) -> f32 {
    let mut diff = b - a;
    while diff > std::f32::consts::PI {
        diff -= std::f32::consts::TAU;
    }
    while diff < -std::f32::consts::PI {
        diff += std::f32::consts::TAU;
    }
    a + diff * t
}
