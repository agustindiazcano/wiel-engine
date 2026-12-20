use glam::{Mat4, Quat, Vec2, Vec3};
use rand::Rng;

use crate::engine::mesh::terrain_height;
use crate::engine::renderer::Renderer;
use crate::engine::spatial::SpatialGrid;
use crate::engine::types::{InstanceRaw, MeshId};
use crate::game::world::World;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ZombieKind {
    Shambler,
    Runner,
    Brute,
}

#[derive(Clone, Debug)]
pub struct Zombie {
    pub pos: Vec2,
    pub vel: Vec2,
    pub yaw: f32,
    pub kind: ZombieKind,
    pub hp: f32,
    pub max_hp: f32,
    pub speed: f32,
    pub radius: f32,
    pub damage: f32,
    pub walk_phase: f32,
    pub hit_flash: f32,
    pub attack_cooldown: f32,
    pub death_timer: Option<f32>,
    pub scale: f32,
    pub tint_var: f32,
}

impl Zombie {
    pub fn is_alive(&self) -> bool {
        self.death_timer.is_none()
    }

    pub fn head_world_pos(&self) -> Vec3 {
        let h = match self.kind {
            ZombieKind::Brute => 2.45,
            ZombieKind::Runner => 1.72,
            ZombieKind::Shambler => 1.88,
        };
        Vec3::new(
            self.pos.x,
            terrain_height(self.pos.x, self.pos.y) + h,
            self.pos.y,
        )
    }
}

pub struct BulletHit {
    pub pos_xz: Vec2,
    pub killed: bool,
    pub kind: ZombieKind,
}

pub struct ZombieManager {
    pub zombies: Vec<Zombie>,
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

    pub fn new() -> Self {
        let mut mgr = Self {
            zombies: Vec::with_capacity(256),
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
        self.zombies.clear();
        self.grid.clear();
        self.wave = 0;
        self.kills = 0;
        self.spawn_timer = 0.0;
        self.to_spawn = 0;
        self.total_wave_zombies = 0;
        self.wave_pause = 0.0;
        self.start_next_wave();
    }

    pub fn alive_count(&self) -> u32 {
        self.zombies.iter().filter(|z| z.is_alive()).count() as u32
    }

    pub fn remaining_in_wave(&self) -> u32 {
        self.alive_count() + self.to_spawn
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
        self.zombies.push(Zombie {
            pos,
            vel: Vec2::ZERO,
            yaw: to_player.x.atan2(to_player.y),
            kind,
            hp,
            max_hp: hp,
            speed,
            radius,
            damage,
            walk_phase: rng.gen_range(0.0..std::f32::consts::TAU),
            hit_flash: 0.0,
            attack_cooldown: rng.gen_range(0.0..0.3),
            death_timer: None,
            scale,
            tint_var: rng.gen_range(0.86..1.14),
        });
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
        for (i, z) in self.zombies.iter().enumerate() {
            if z.is_alive() {
                self.grid.insert(i, z.pos);
            }
        }

        // Compute steering & separation forces without aliasing borrows.
        let mut total_player_damage = 0.0;
        let len = self.zombies.len();
        for i in 0..len {
            if let Some(t) = self.zombies[i].death_timer.as_mut() {
                *t += dt;
                self.zombies[i].hit_flash = (self.zombies[i].hit_flash - dt * 5.0).max(0.0);
                continue;
            }

            let pos = self.zombies[i].pos;
            let radius = self.zombies[i].radius;
            let speed = self.zombies[i].speed;
            let kind = self.zombies[i].kind;
            let damage = self.zombies[i].damage;

            self.zombies[i].hit_flash = (self.zombies[i].hit_flash - dt * 5.5).max(0.0);
            self.zombies[i].attack_cooldown = (self.zombies[i].attack_cooldown - dt).max(0.0);

            // O(1) spatial grid neighbor query for crowd separation
            let sep_radius = radius * 2.35;
            self.query_buf.clear();
            self.grid.query_radius(pos, sep_radius, &mut self.query_buf);

            let mut sep = Vec2::ZERO;
            for &j in &self.query_buf {
                if j == i || j >= len {
                    continue;
                }
                let other = &self.zombies[j];
                if !other.is_alive() {
                    continue;
                }
                let diff = pos - other.pos;
                let min_dist = radius + other.radius;
                let dist_sq = diff.length_squared();
                if dist_sq > 1e-6 && dist_sq < min_dist * min_dist {
                    let dist = dist_sq.sqrt();
                    let strength = (min_dist - dist) / min_dist;
                    sep += (diff / dist) * (strength * 4.5);
                } else if dist_sq <= 1e-6 {
                    sep += Vec2::new((i as f32).cos(), (i as f32).sin()) * 0.5;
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
                let wander = (self.zombies[i].walk_phase * 0.25).sin();
                Vec2::new(wander.cos(), wander.sin()) * (speed * 0.28)
            };

            let desired_vel = seek_vel + sep * speed * 0.55;
            let blend = 1.0 - (-8.0 * dt).exp();
            let vel = self.zombies[i].vel.lerp(desired_vel, blend);
            let clamped_vel = if vel.length() > speed * 1.3 {
                vel.normalize() * (speed * 1.3)
            } else {
                vel
            };

            let new_pos = world.resolve_circle(pos + clamped_vel * dt, radius);
            self.zombies[i].vel = clamped_vel;
            self.zombies[i].pos = new_pos;

            let move_speed = clamped_vel.length();
            let anim_rate = match kind {
                ZombieKind::Runner => 3.0,
                ZombieKind::Brute => 1.55,
                ZombieKind::Shambler => 2.15,
            };
            self.zombies[i].walk_phase += dt * move_speed.max(0.5) * anim_rate;

            let face_dir = if player_alive && dist_to_player < 5.0 {
                dir_to_player
            } else if move_speed > 0.25 {
                clamped_vel / move_speed
            } else {
                dir_to_player
            };
            let target_yaw = face_dir.x.atan2(face_dir.y);
            self.zombies[i].yaw = lerp_angle(self.zombies[i].yaw, target_yaw, (10.0 * dt).min(1.0));

            // Melee attack check
            if player_alive
                && dist_to_player <= radius + player_radius + 0.42
                && self.zombies[i].attack_cooldown <= 0.0
            {
                total_player_damage += damage;
                self.zombies[i].attack_cooldown = match kind {
                    ZombieKind::Runner => 0.65,
                    ZombieKind::Brute => 1.15,
                    ZombieKind::Shambler => 0.90,
                };
            }
        }

        // Despawn fully decayed corpses
        self.zombies.retain(|z| {
            z.death_timer
                .map_or(true, |t| t < Self::CORPSE_LIFETIME)
        });

        // Re-sync grid after removals so bullet raycasts right after update stay exact.
        self.grid.clear();
        for (i, z) in self.zombies.iter().enumerate() {
            if z.is_alive() {
                self.grid.insert(i, z.pos);
            }
        }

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

        for s in 0..=steps {
            let frac = (s as f32 / steps as f32) * max_t;
            let sample = a + seg * frac;
            self.query_buf.clear();
            self.grid.query_radius(sample, 2.35, &mut self.query_buf);

            for &idx in &self.query_buf {
                if idx >= self.zombies.len() {
                    continue;
                }
                let z = &self.zombies[idx];
                if !z.is_alive() {
                    continue;
                }

                let t = ((z.pos - a).dot(seg) / seg_len_sq).clamp(0.0, 1.0);
                if t >= best_t {
                    continue;
                }
                let closest = a + seg * t;
                let hit_radius = z.radius + 0.16;
                if (z.pos - closest).length_squared() <= hit_radius * hit_radius {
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
        let z = &mut self.zombies[idx];
        z.hp -= damage;
        z.hit_flash = 1.0;

        let kb = match z.kind {
            ZombieKind::Brute => 1.8,
            ZombieKind::Runner => 5.2,
            ZombieKind::Shambler => 3.8,
        };
        z.vel += knockback_dir * kb;

        let killed = z.hp <= 0.0;
        if killed {
            z.hp = 0.0;
            z.death_timer = Some(0.0);
            self.kills += 1;
        }

        Some(BulletHit {
            pos_xz: a + seg * best_t,
            killed,
            kind: z.kind,
        })
    }

    pub fn render(&self, renderer: &mut Renderer) {
        for z in &self.zombies {
            let base_y = terrain_height(z.pos.x, z.pos.y);
            let root_pos = Vec3::new(z.pos.x, base_y, z.pos.y);
            let yaw_rot = Quat::from_rotation_y(z.yaw);

            let (collapse, sink) = match z.death_timer {
                Some(t) => {
                    let c = (t / 0.34).min(1.0);
                    let ease = 1.0 - (1.0 - c) * (1.0 - c);
                    let late_sink = ((t - 1.6) / 1.0).clamp(0.0, 1.0) * 0.45;
                    (ease, late_sink)
                }
                None => (0.0, 0.0),
            };

            let (base_body, base_head, base_limb, forward_lean) = match z.kind {
                ZombieKind::Shambler => (
                    [0.35 * z.tint_var, 0.46 * z.tint_var, 0.27 * z.tint_var, 1.0],
                    [0.42 * z.tint_var, 0.54 * z.tint_var, 0.33 * z.tint_var, 1.0],
                    [0.24 * z.tint_var, 0.29 * z.tint_var, 0.20 * z.tint_var, 1.0],
                    0.22,
                ),
                ZombieKind::Runner => (
                    [0.54 * z.tint_var, 0.28 * z.tint_var, 0.24 * z.tint_var, 1.0],
                    [0.62 * z.tint_var, 0.35 * z.tint_var, 0.30 * z.tint_var, 1.0],
                    [0.32 * z.tint_var, 0.20 * z.tint_var, 0.19 * z.tint_var, 1.0],
                    0.42,
                ),
                ZombieKind::Brute => (
                    [0.29 * z.tint_var, 0.21 * z.tint_var, 0.34 * z.tint_var, 1.0],
                    [0.36 * z.tint_var, 0.28 * z.tint_var, 0.40 * z.tint_var, 1.0],
                    [0.21 * z.tint_var, 0.17 * z.tint_var, 0.25 * z.tint_var, 1.0],
                    0.16,
                ),
            };

            let flash_col = [1.8, 1.5, 1.2, 1.0];
            let fade = if collapse > 0.0 { 0.62 } else { 1.0 };
            let body_col = lerp_col(scale_rgb(base_body, fade), flash_col, z.hit_flash);
            let head_col = lerp_col(scale_rgb(base_head, fade), flash_col, z.hit_flash);
            let limb_col = lerp_col(scale_rgb(base_limb, fade), flash_col, z.hit_flash);

            let alive_mult = if z.is_alive() { 1.0 } else { 0.0 };
            let swing = z.walk_phase.sin() * 0.68 * alive_mult;
            let bob = (z.walk_phase * 2.0).abs().sin() * 0.055 * alive_mult;
            let sway = (z.walk_phase * 0.7).sin() * 0.12 * alive_mult;

            let death_rot = Quat::from_rotation_x(-collapse * std::f32::consts::FRAC_PI_2);
            let root = Mat4::from_scale_rotation_translation(
                Vec3::splat(z.scale),
                yaw_rot * death_rot * Quat::from_rotation_z(sway),
                root_pos + Vec3::new(0.0, bob - sink, 0.0),
            );

            let cull_center = root_pos + Vec3::new(0.0, 0.9 * z.scale, 0.0);
            let cull_radius = 1.45 * z.scale;

            // Torso hunched forward
            let torso_w = if z.kind == ZombieKind::Brute { 1.28 } else { 0.96 };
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
            let arm_scale = if z.kind == ZombieKind::Brute {
                Vec3::new(1.15, 1.12, 1.15)
            } else {
                Vec3::new(0.76, 0.96, 0.76)
            };
            let arm_offset_x = if z.kind == ZombieKind::Brute { 0.38 } else { 0.29 };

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
