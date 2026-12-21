use glam::{Vec2, Vec3};
use rand::Rng;

use crate::engine::mesh::terrain_height;
use crate::engine::renderer::Renderer;
use crate::engine::spatial::SpatialGrid;
use crate::engine::types::{MapId, ZombieInstanceRaw};
use crate::game::world::World;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ZombieKind {
    Shambler,
    Runner,
    Brute,
    Warrior,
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

    pub map_id: MapId,
    pub grid: SpatialGrid,
    /// Set when entries were added or removed outside `update`'s own rebuild.
    grid_stale: bool,
    pub wave: u32,
    pub kills: u32,
    pub spawn_timer: f32,
    pub to_spawn: u32,
    pub total_wave_zombies: u32,
    pub wave_pause: f32,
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

            map_id: MapId::EarthOutpost,
            grid: SpatialGrid::new(2.5),
            grid_stale: true,
            wave: 0,
            kills: 0,
            spawn_timer: 0.0,
            to_spawn: 0,
            total_wave_zombies: 0,
            wave_pause: 0.0,
        };
        mgr.start_next_wave();
        mgr
    }

    pub fn set_map(&mut self, map: MapId) {
        self.map_id = map;
        self.reset();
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
        self.grid_stale = true;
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
            let h = match (self.map_id, self.kind[i]) {
                (MapId::AlienHive, ZombieKind::Brute) => 2.75,
                (MapId::AlienHive, ZombieKind::Warrior) => 2.15,
                (MapId::AlienHive, ZombieKind::Runner) => 1.18,
                (MapId::AlienHive, ZombieKind::Shambler) => 1.92,
                (MapId::EarthOutpost, ZombieKind::Brute) => 2.45,
                (MapId::EarthOutpost, ZombieKind::Warrior) => 2.08,
                (MapId::EarthOutpost, ZombieKind::Runner) => 1.72,
                (MapId::EarthOutpost, ZombieKind::Shambler) => 1.88,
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

    /// Debug console: spawns `n` extra hostiles of the current wave mix at the arena edge.
    pub fn debug_spawn(&mut self, n: u32, world: &World, player_pos: Vec2) {
        for _ in 0..n {
            self.spawn_one(world, player_pos);
        }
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

        let kind = match self.map_id {
            MapId::AlienHive => match self.wave {
                // Immediately showcase Drones, Bipedal Warriors, and 4-legged Runners on Wave 1!
                1 => {
                    let roll: f32 = rng.gen();
                    if roll < 0.40 {
                        ZombieKind::Shambler
                    } else if roll < 0.72 {
                        ZombieKind::Warrior
                    } else {
                        ZombieKind::Runner
                    }
                }
                // Introduce giant Praetorians by Wave 2.
                2 => {
                    let roll: f32 = rng.gen();
                    if roll < 0.14 {
                        ZombieKind::Brute
                    } else if roll < 0.42 {
                        ZombieKind::Warrior
                    } else if roll < 0.70 {
                        ZombieKind::Runner
                    } else {
                        ZombieKind::Shambler
                    }
                }
                _ => {
                    let brute_chance = (0.14 + (self.wave as f32 - 2.0) * 0.025).min(0.24);
                    let warrior_chance = 0.28;
                    let runner_chance = (0.28 + (self.wave as f32 - 2.0) * 0.015).min(0.34);
                    let roll: f32 = rng.gen();
                    if roll < brute_chance {
                        ZombieKind::Brute
                    } else if roll < brute_chance + warrior_chance {
                        ZombieKind::Warrior
                    } else if roll < brute_chance + warrior_chance + runner_chance {
                        ZombieKind::Runner
                    } else {
                        ZombieKind::Shambler
                    }
                }
            },
            MapId::EarthOutpost => match self.wave {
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
            },
        };

        let hp_scale = 1.0 + (self.wave.saturating_sub(1) as f32) * 0.08;
        let (hp, speed, radius, damage, scale) = match (self.map_id, kind) {
            (MapId::AlienHive, ZombieKind::Shambler) => (
                // Drone (normal black)
                55.0 * hp_scale,
                rng.gen_range(2.60..3.20),
                0.48,
                11.0,
                rng.gen_range(0.96..1.08),
            ),
            (MapId::AlienHive, ZombieKind::Warrior) => (
                // Bipedal Black Warrior
                92.0 * hp_scale,
                rng.gen_range(3.10..3.70),
                0.56,
                15.0,
                rng.gen_range(1.14..1.22),
            ),
            (MapId::AlienHive, ZombieKind::Runner) => (
                // 4-legged Quadruped Runner (~5.4 m/s)
                44.0 * hp_scale,
                rng.gen_range(5.05..5.75),
                0.46,
                10.0,
                rng.gen_range(0.92..1.04),
            ),
            (MapId::AlienHive, ZombieKind::Brute) => (
                // Praetorian royal guard (giant, huge HP)
                245.0 * hp_scale,
                rng.gen_range(2.10..2.65),
                0.85,
                28.0,
                rng.gen_range(1.58..1.72),
            ),
            (MapId::EarthOutpost, ZombieKind::Shambler) => (
                55.0 * hp_scale,
                rng.gen_range(2.25..2.85),
                0.48,
                11.0,
                rng.gen_range(0.96..1.08),
            ),
            (MapId::EarthOutpost, ZombieKind::Warrior) => (
                85.0 * hp_scale,
                rng.gen_range(2.85..3.35),
                0.54,
                14.0,
                rng.gen_range(1.12..1.20),
            ),
            (MapId::EarthOutpost, ZombieKind::Runner) => (
                36.0 * hp_scale,
                rng.gen_range(4.35..5.15),
                0.42,
                8.5,
                rng.gen_range(0.88..0.98),
            ),
            (MapId::EarthOutpost, ZombieKind::Brute) => (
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
        self.grid_stale = true;
    }

    /// Indexes the alive zombies at their current positions.
    fn rebuild_grid(&mut self) {
        self.grid.clear();
        for i in 0..self.death_timer.len() {
            if self.death_timer[i] < 0.0 {
                self.grid.insert(i, Vec2::new(self.pos_x[i], self.pos_z[i]));
            }
        }
        self.grid.finalize();
        self.grid_stale = false;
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

        // The grid from the end of the previous tick stays valid unless zombies were added since.
        // Zombies killed since then are skipped by their `death_timer`.
        if self.grid_stale {
            self.rebuild_grid();
        }
        let len = self.death_timer.len();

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
            let mut sep_x = 0.0_f32;
            let mut sep_z = 0.0_f32;
            self.grid.for_each_in_radius(pos, sep_radius, |j| {
                if j == i || j >= len || self.death_timer[j] >= 0.0 {
                    return;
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
            });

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
                ZombieKind::Warrior => 2.45,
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
                    ZombieKind::Warrior => 0.78,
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
        self.rebuild_grid();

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
            self.grid.for_each_in_radius(sample, 2.35, |idx| {
                if idx >= len || self.death_timer[idx] >= 0.0 {
                    return;
                }

                let z_pos = Vec2::new(self.pos_x[idx], self.pos_z[idx]);
                let t = ((z_pos - a).dot(seg) / seg_len_sq).clamp(0.0, 1.0);
                if t >= best_t {
                    return;
                }
                let closest = a + seg * t;
                let hit_radius = self.radius[idx] + 0.16;
                if (z_pos - closest).length_squared() <= hit_radius * hit_radius {
                    best_t = t;
                    best_idx = Some(idx);
                }
            });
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
            ZombieKind::Warrior => 3.0,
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

    /// AoE cone damage (used by Flamethrower) hitting all alive zombies inside `(range, cos_half_angle)`.
    /// Appends every hit to `out_hits` (caller clears or reuses `out_hits`).
    pub fn damage_in_cone(
        &mut self,
        origin: Vec2,
        dir_xz: Vec2,
        range: f32,
        cos_half_angle: f32,
        damage: f32,
        out_hits: &mut Vec<BulletHit>,
    ) {
        out_hits.clear();
        let fwd = dir_xz.normalize_or(Vec2::Y);
        let center = origin + fwd * (range * 0.5);
        let len = self.death_timer.len();
        let range_sq = range * range;
        self.grid.for_each_in_radius(center, range * 0.65 + 1.5, |idx| {
            if idx >= len || self.death_timer[idx] >= 0.0 {
                return;
            }
            let z_pos = Vec2::new(self.pos_x[idx], self.pos_z[idx]);
            let to_z = z_pos - origin;
            let dist_sq = to_z.length_squared();
            if dist_sq > range_sq || dist_sq < 1e-5 {
                return;
            }
            let to_dir = to_z / dist_sq.sqrt();
            if to_dir.dot(fwd) < cos_half_angle {
                return;
            }
            let kind = self.kind[idx];
            self.hp[idx] -= damage;
            self.hit_flash[idx] = 0.85;
            self.vel_x[idx] += fwd.x * 1.4;
            self.vel_z[idx] += fwd.y * 1.4;

            let killed = self.hp[idx] <= 0.0;
            if killed {
                self.hp[idx] = 0.0;
                self.death_timer[idx] = 0.0;
                self.alive_cached = self.alive_cached.saturating_sub(1);
                self.kills += 1;
            }
            out_hits.push(BulletHit {
                pos_xz: z_pos,
                killed,
                kind,
            });
        });
    }

    /// Finds the closest alive zombie position within `max_range` of `pos` (zero allocations).
    pub fn find_nearest_alive(&self, pos: Vec2, max_range: f32) -> Option<Vec2> {
        let len = self.death_timer.len();
        let mut best_dist_sq = max_range * max_range;
        let mut best_pos = None;
        self.grid.for_each_in_radius(pos, max_range, |idx| {
            if idx >= len || self.death_timer[idx] >= 0.0 {
                return;
            }
            let z_pos = Vec2::new(self.pos_x[idx], self.pos_z[idx]);
            let d2 = (z_pos - pos).length_squared();
            if d2 < best_dist_sq {
                best_dist_sq = d2;
                best_pos = Some(z_pos);
            }
        });
        best_pos
    }

    pub fn render(&self, renderer: &mut Renderer) {
        let len = self.death_timer.len();
        let is_alien = self.map_id == MapId::AlienHive;
        for i in 0..len {
            let px = self.pos_x[i];
            let pz = self.pos_z[i];
            let base_y = terrain_height(px, pz);
            let scale = self.scale[i];
            let death_timer = self.death_timer[i];
            let death_t = if death_timer >= 0.0 {
                (death_timer / 0.45).clamp(0.0, 1.0)
            } else {
                0.0
            };

            let fade = if death_timer >= 0.0 { 0.68 } else { 1.0 };
            let flash = (self.hit_flash[i] * 255.0).clamp(0.0, 255.0) as u8;
            let cull_center = Vec3::new(px, base_y + 0.9 * scale, pz);
            let cull_radius = 1.45 * scale;

            if is_alien {
                let kind = self.kind[i];
                let (base_r, base_g, base_b) = match kind {
                    ZombieKind::Shambler => (18.0_f32, 22.0_f32, 26.0_f32), // Drone: glossy pitch-black
                    ZombieKind::Warrior => (24.0_f32, 28.0_f32, 36.0_f32),  // Bipedal Black Warrior
                    ZombieKind::Runner => (38.0_f32, 30.0_f32, 26.0_f32),   // 4-legged Quadruped Runner
                    ZombieKind::Brute => (28.0_f32, 20.0_f32, 42.0_f32),    // Praetorian royal guard
                };
                let mul = self.tint_var[i] * fade;
                let r = (base_r * mul).clamp(0.0, 255.0).round() as u8;
                let g = (base_g * mul).clamp(0.0, 255.0).round() as u8;
                let b = (base_b * mul).clamp(0.0, 255.0).round() as u8;

                // CRITICAL: negative scale triggers 4-legged quadruped sprint posture in anim_xeno.wgsl!
                let packed_scale = if kind == ZombieKind::Runner {
                    -scale
                } else {
                    scale
                };
                let inst = ZombieInstanceRaw {
                    pos_scale: [px, base_y, pz, packed_scale],
                    anim_params: [self.yaw[i], self.walk_phase[i], death_t],
                    color: [r, g, b, flash],
                };
                renderer.submit_xenomorph(inst, cull_center, cull_radius);
            } else {
                let (base_r, base_g, base_b) = match self.kind[i] {
                    ZombieKind::Shambler => (0.80_f32, 0.86_f32, 0.70_f32),
                    ZombieKind::Warrior => (0.62_f32, 0.70_f32, 0.80_f32),
                    ZombieKind::Runner => (0.95_f32, 0.66_f32, 0.58_f32),
                    ZombieKind::Brute => (0.66_f32, 0.54_f32, 0.66_f32),
                };
                let mul = self.tint_var[i] * fade * 255.0;
                let r = (base_r * mul).clamp(0.0, 255.0).round() as u8;
                let g = (base_g * mul).clamp(0.0, 255.0).round() as u8;
                let b = (base_b * mul).clamp(0.0, 255.0).round() as u8;

                let inst = ZombieInstanceRaw {
                    pos_scale: [px, base_y, pz, scale],
                    anim_params: [self.yaw[i], self.walk_phase[i], death_t],
                    color: [r, g, b, flash],
                };
                renderer.submit_zombie(inst, cull_center, cull_radius);
            }
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Every alive zombie is found once at its position, and no index is out of range.
    fn assert_grid_matches(mgr: &ZombieManager) {
        let mut seen = vec![0u32; mgr.death_timer.len()];
        mgr.grid.for_each_in_radius(Vec2::ZERO, 200.0, |i| seen[i] += 1);
        for (i, &n) in seen.iter().enumerate() {
            assert_eq!(n, u32::from(mgr.death_timer[i] < 0.0), "zombie {i}");
            if n == 1 {
                let pos = Vec2::new(mgr.pos_x[i], mgr.pos_z[i]);
                let mut found = false;
                mgr.grid.for_each_in_radius(pos, 0.0, |j| found |= j == i);
                assert!(found, "zombie {i} not in its cell");
            }
        }
    }

    #[test]
    fn grid_follows_spawns_kills_and_removals() {
        let world = World::generate(MapId::EarthOutpost);
        let player = Vec2::ZERO;
        let mut mgr = ZombieManager::new();
        mgr.to_spawn = 0;
        mgr.debug_spawn(60, &world, player);
        assert!(mgr.grid_stale);
        mgr.update(0.016, player, 0.5, true, &world);
        assert!(!mgr.grid_stale);
        assert_grid_matches(&mgr);

        let mut hits = Vec::new();
        mgr.damage_in_cone(player, Vec2::Y, 100.0, 0.0, 1e6, &mut hits);
        assert!(!hits.is_empty() && mgr.alive_count() > 0);

        // Run past the corpse lifetime so the dead are swap-removed.
        for _ in 0..200 {
            mgr.update(0.016, player, 0.5, true, &world);
            assert_grid_matches(&mgr);
        }
        assert_eq!(mgr.death_timer.len() as u32, mgr.alive_count());

        mgr.reset();
        mgr.to_spawn = 0;
        mgr.update(0.016, player, 0.5, true, &world);
        assert_grid_matches(&mgr);
    }
}
