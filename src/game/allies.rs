use glam::{Mat4, Quat, Vec2, Vec3};
use rand::Rng;

use crate::engine::camera::TacticalCamera;
use crate::engine::mesh::terrain_height;
use crate::engine::renderer::Renderer;
use crate::engine::types::{InstanceRaw, MeshId};
use crate::game::soldier::{self, Outfit, SoldierPose};
use crate::game::weapons::WeaponKind;
use crate::game::ballistics::Zone;
use crate::game::world::{Surface, World};
use crate::game::zombie::ZombieManager;

const ALLY_RADIUS: f32 = 0.42;
const ALLY_MAX_HP: f32 = 90.0;
const ALLY_SPAWN_OFFSET: f32 = 3.2;
const ALLY_ACQUIRE_RANGE: f32 = 26.0;
const ALLY_SHOT_RANGE: f32 = 40.0;
/// Share of the weapon's damage: a squad fires many bullets.
const ALLY_DAMAGE: f32 = 0.55;
/// Aim error in radians of the first bullet of a burst, and how much each bullet adds.
const ALLY_AIM_ERROR: f32 = 0.020;
const ALLY_CLIMB: f32 = 0.0045;
const ALLY_REGEN_PER_SEC: f32 = 2.0;
const ALLY_WALK_SPEED: f32 = 5.8;
const ALLY_CATCHUP_SPEED: f32 = 8.4;
const ALLY_MUZZLE_FLASH_DUR: f32 = 0.075;
const GOLDEN_ANGLE: f32 = 2.399_963_1;

/// Shot emitted by an allied squad soldier for the game loop to trace and resolve.
#[derive(Copy, Clone, Debug)]
pub struct AllyShot {
    pub muzzle: Vec3,
    pub dir: Vec3,
    pub range: f32,
    pub damage: f32,
    pub weapon: WeaponKind,
}

/// Friendly AI tactical soldier that escorts the player in formation and lays down rifle fire.
#[derive(Copy, Clone, Debug)]
pub struct Ally {
    pub pos: Vec2,
    pub yaw: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub walk_phase: f32,
    pub weapon: WeaponKind,
    /// Bullets left in the current burst.
    burst: u32,
    pub fire_cooldown: f32,
    pub muzzle_timer: f32,
    pub hit_flash: f32,
    pub formation_angle: f32,
    pub selected: bool,
    pub order_pos: Option<Vec2>,
}

impl Ally {
    #[inline]
    pub fn forward_xz(&self) -> Vec2 {
        Vec2::new(self.yaw.sin(), self.yaw.cos())
    }
}

/// Manages the player's allied tactical squad with zero per-frame heap allocations.
pub struct AllyManager {
    pub allies: Vec<Ally>,
    velocities: Vec<Vec2>,
    sep_buf: Vec<Vec2>,
    spawn_counter: u32,
}

impl Default for AllyManager {
    fn default() -> Self {
        Self::new()
    }
}

impl AllyManager {
    pub fn new() -> Self {
        Self {
            allies: Vec::with_capacity(16),
            velocities: Vec::with_capacity(16),
            sep_buf: Vec::with_capacity(16),
            spawn_counter: 0,
        }
    }

    pub fn reset(&mut self) {
        self.allies.clear();
        self.velocities.clear();
        self.sep_buf.clear();
        self.spawn_counter = 0;
    }

    #[inline]
    pub fn count(&self) -> u32 {
        self.allies.len() as u32
    }

    /// Spawns a friendly tactical soldier at a safe staggered offset around `player_pos`.
    pub fn spawn_near(&mut self, player_pos: Vec2, world: &World) {
        let angle = 0.45 + self.spawn_counter as f32 * GOLDEN_ANGLE;
        self.spawn_counter = self.spawn_counter.wrapping_add(1);

        let raw_pos = player_pos + Vec2::new(angle.cos(), angle.sin()) * ALLY_SPAWN_OFFSET;
        let pos = world.resolve_circle(raw_pos, ALLY_RADIUS);
        let away = (pos - player_pos).normalize_or(Vec2::new(angle.cos(), angle.sin()));

        self.allies.push(Ally {
            pos,
            yaw: away.x.atan2(away.y),
            hp: ALLY_MAX_HP,
            max_hp: ALLY_MAX_HP,
            walk_phase: 0.0,
            weapon: WeaponKind::AssaultRifle,
            burst: 0,
            fire_cooldown: 0.22,
            muzzle_timer: 0.0,
            hit_flash: 0.0,
            formation_angle: angle,
            selected: false,
            order_pos: None,
        });
        self.velocities.push(Vec2::ZERO);
    }

    /// Spawns a 4-soldier Colonial Marine squad in a crisp tactical arc in front of the Dropship ramp.
    pub fn spawn_marine_squad(&mut self, origin: Vec2, world: &World) {
        const ARC_OFFSETS: [Vec2; 4] = [
            Vec2::new(-2.4, 2.2),
            Vec2::new(-0.85, 3.1),
            Vec2::new(0.85, 3.1),
            Vec2::new(2.4, 2.2),
        ];

        for (idx, offset) in ARC_OFFSETS.iter().enumerate() {
            let pos = world.resolve_circle(origin + *offset, ALLY_RADIUS);
            let facing = offset.normalize_or(Vec2::Y);
            let angle = 0.45 + self.spawn_counter as f32 * GOLDEN_ANGLE;
            self.spawn_counter = self.spawn_counter.wrapping_add(1);

            self.allies.push(Ally {
                pos,
                yaw: facing.x.atan2(facing.y),
                hp: ALLY_MAX_HP,
                max_hp: ALLY_MAX_HP,
                walk_phase: idx as f32 * 0.4,
                weapon: WeaponKind::AssaultRifle,
                burst: 0,
                fire_cooldown: 0.15 + idx as f32 * 0.05,
                muzzle_timer: 0.0,
                hit_flash: 0.0,
                formation_angle: angle,
                selected: false,
                order_pos: None,
            });
            self.velocities.push(Vec2::ZERO);
        }
    }

    #[inline]
    pub fn selected_count(&self) -> u32 {
        let mut c = 0u32;
        for ally in &self.allies {
            if ally.selected {
                c += 1;
            }
        }
        c
    }

    pub fn select_all(&mut self) {
        for ally in &mut self.allies {
            ally.selected = true;
        }
    }

    pub fn deselect_all(&mut self) {
        for ally in &mut self.allies {
            ally.selected = false;
        }
    }

    /// Selects the closest ally within `radius` meters of `world_xz`.
    /// Returns `true` if at least one ally was selected.
    pub fn select_near_world(&mut self, world_xz: Vec2, radius: f32, additive: bool) -> bool {
        let r2 = radius * radius;
        let mut best_idx: Option<usize> = None;
        let mut best_d2 = r2;

        for (i, ally) in self.allies.iter().enumerate() {
            let d2 = (ally.pos - world_xz).length_squared();
            if d2 <= best_d2 {
                best_d2 = d2;
                best_idx = Some(i);
            }
        }

        if let Some(idx) = best_idx {
            if !additive {
                self.deselect_all();
            }
            self.allies[idx].selected = true;
            true
        } else {
            false
        }
    }

    /// Box-selects all allies whose torso projects inside the normalized `0..1` screen rectangle.
    /// Returns the number of allies newly inside the rectangle.
    pub fn select_in_screen_rect(
        &mut self,
        min01: Vec2,
        max01: Vec2,
        camera: &TacticalCamera,
        additive: bool,
    ) -> u32 {
        let lo = Vec2::new(min01.x.min(max01.x), min01.y.min(max01.y));
        let hi = Vec2::new(min01.x.max(max01.x), min01.y.max(max01.y));

        if !additive {
            self.deselect_all();
        }

        let mut count = 0u32;
        for ally in &mut self.allies {
            let torso = Vec3::new(
                ally.pos.x,
                terrain_height(ally.pos.x, ally.pos.y) + 0.9,
                ally.pos.y,
            );
            if let Some(uv) = camera.world_to_screen01(torso) {
                if uv.x >= lo.x && uv.x <= hi.x && uv.y >= lo.y && uv.y <= hi.y {
                    ally.selected = true;
                    count += 1;
                }
            }
        }
        count
    }

    /// Issues an RTS move-and-hold order to all selected allies with neat formation offsets.
    pub fn command_move_selected(&mut self, target_xz: Vec2) {
        let sel_count = self.selected_count() as usize;
        if sel_count == 0 {
            return;
        }
        let cols = (sel_count as f32).sqrt().ceil().max(1.0) as usize;
        let rows = (sel_count + cols - 1) / cols;
        let spacing = 1.75_f32;

        let mut k = 0usize;
        for ally in &mut self.allies {
            if !ally.selected {
                continue;
            }
            let offset = if sel_count == 1 {
                Vec2::ZERO
            } else {
                let col = k % cols;
                let row = k / cols;
                let ox = (col as f32 - (cols.saturating_sub(1) as f32) * 0.5) * spacing;
                let oz = (row as f32 - (rows.saturating_sub(1) as f32) * 0.5) * spacing;
                Vec2::new(ox, oz)
            };
            ally.order_pos = Some(target_xz + offset);
            k += 1;
        }
    }

    /// Clears hold orders for all selected allies so they resume escorting the player.
    pub fn command_follow_selected(&mut self) {
        for ally in &mut self.allies {
            if ally.selected {
                ally.order_pos = None;
            }
        }
    }

    /// Updates squad formation movement, separation, zombie target acquisition, LOS checks,
    /// passive regeneration, and fills `out_shots` with newly fired rifle shots.
    pub fn update(
        &mut self,
        dt: f32,
        player_pos: Vec2,
        world: &World,
        zombies: &ZombieManager,
        out_shots: &mut Vec<AllyShot>,
    ) {
        out_shots.clear();

        let len = self.allies.len();
        if len == 0 {
            self.velocities.clear();
            self.sep_buf.clear();
            return;
        }

        // Keep parallel scratch buffers aligned with `self.allies` (no alloc in steady state).
        if self.velocities.len() != len {
            self.velocities.resize(len, Vec2::ZERO);
        }
        self.sep_buf.clear();
        self.sep_buf.resize(len, Vec2::ZERO);

        // Compute soft ally-ally and ally-player separation forces.
        let min_ally_dist = 1.45_f32;
        let min_ally_dist_sq = min_ally_dist * min_ally_dist;
        for i in 0..len {
            let pi = self.allies[i].pos;
            let mut sep = Vec2::ZERO;

            for j in 0..len {
                if i == j {
                    continue;
                }
                let diff = pi - self.allies[j].pos;
                let d2 = diff.length_squared();
                if d2 < min_ally_dist_sq {
                    if d2 > 1e-5 {
                        let d = d2.sqrt();
                        let strength = (min_ally_dist - d) / min_ally_dist;
                        sep += (diff / d) * (strength * 4.2);
                    } else {
                        let a = i as f32 * GOLDEN_ANGLE;
                        sep += Vec2::new(a.cos(), a.sin()) * 2.0;
                    }
                }
            }

            // Gently avoid crowding right on top of the player.
            let from_player = pi - player_pos;
            let pd2 = from_player.length_squared();
            let min_player_dist = 1.75_f32;
            if pd2 < min_player_dist * min_player_dist && pd2 > 1e-5 {
                let d = pd2.sqrt();
                let strength = (min_player_dist - d) / min_player_dist;
                sep += (from_player / d) * (strength * 3.8);
            }

            self.sep_buf[i] = sep;
        }

        let accel = 1.0 - (-11.0 * dt).exp();
        let yaw_blend = (12.0 * dt).min(1.0);
        let mut rng = rand::thread_rng();

        for i in 0..len {
            let sep = self.sep_buf[i];
            let ally = &mut self.allies[i];

            // Decay timers & apply slow passive regeneration.
            ally.fire_cooldown = (ally.fire_cooldown - dt).max(0.0);
            ally.muzzle_timer = (ally.muzzle_timer - dt).max(0.0);
            ally.hit_flash = (ally.hit_flash - dt * 4.5).max(0.0);
            ally.hp = (ally.hp + ALLY_REGEN_PER_SEC * dt).min(ally.max_hp);

            // Either hold/march to an RTS move order, or follow the player in a tactical ring.
            let seek_vel = if let Some(goal) = ally.order_pos {
                let to_goal = goal - ally.pos;
                let goal_dist = to_goal.length();
                if goal_dist > 0.35 {
                    let max_speed = if goal_dist > 4.5 {
                        ALLY_CATCHUP_SPEED
                    } else {
                        ALLY_WALK_SPEED
                    };
                    let desired_speed = (goal_dist * 3.0).min(max_speed);
                    (to_goal / goal_dist) * desired_speed
                } else {
                    Vec2::ZERO
                }
            } else {
                let slot_radius = 3.8 + (i % 3) as f32 * 0.85;
                let slot_offset =
                    Vec2::new(ally.formation_angle.cos(), ally.formation_angle.sin()) * slot_radius;
                let slot_pos = player_pos + slot_offset;

                let to_slot = slot_pos - ally.pos;
                let slot_dist = to_slot.length();
                let player_dist = (player_pos - ally.pos).length();

                if slot_dist > 0.35 {
                    let max_speed = if player_dist > 9.0 {
                        ALLY_CATCHUP_SPEED
                    } else {
                        ALLY_WALK_SPEED
                    };
                    let desired_speed = (slot_dist * 2.6).min(max_speed);
                    (to_slot / slot_dist) * desired_speed
                } else {
                    Vec2::ZERO
                }
            };

            let desired_vel = seek_vel + sep;
            let vel = self.velocities[i].lerp(desired_vel, accel);
            let max_vel = ALLY_CATCHUP_SPEED;
            let vel_sq = vel.length_squared();
            let clamped_vel = if vel_sq > max_vel * max_vel {
                vel * (max_vel / vel_sq.sqrt())
            } else {
                vel
            };

            ally.pos = world.resolve_circle(ally.pos + clamped_vel * dt, ALLY_RADIUS);
            self.velocities[i] = clamped_vel;

            let speed = clamped_vel.length();
            if speed > 0.30 {
                ally.walk_phase += dt * speed * 1.9;
            }

            // Target nearest living zombie within 26m.
            let target = zombies.find_nearest_alive(ally.pos, ALLY_ACQUIRE_RANGE);
            if let Some(target) = target {
                let target_pos = zombies.position(target);
                let to_target = target_pos - ally.pos;
                let dist_sq = to_target.length_squared();
                if dist_sq > 1e-4 {
                    let target_yaw = to_target.x.atan2(to_target.y);
                    ally.yaw = lerp_angle(ally.yaw, target_yaw, yaw_blend);

                    let angle_err = angle_diff(ally.yaw, target_yaw).abs();
                    if ally.fire_cooldown <= 0.0 && angle_err < 0.45 {
                        let ground = Vec3::new(ally.pos.x, terrain_height(ally.pos.x, ally.pos.y), ally.pos.y);
                        let muzzle = soldier::muzzle_world(ground, ally.yaw, ally.weapon);
                        let stats = ally.weapon.stats();
                        let (rounds, pause) = ally.weapon.burst();
                        let zone = if rng.gen_bool(0.1) { Zone::Head } else { Zone::Torso };
                        let to = zombies.aim_point(target, zone) - muzzle;
                        let dist = to.length().max(0.01);
                        let dir = to / dist;

                        // Do not fire into walls.
                        if !matches!(world.trace(muzzle, dir, dist - 0.6), Some((_, Surface::Wall))) {
                            if ally.burst == 0 {
                                ally.burst = rng.gen_range(rounds.div_ceil(2)..=rounds + 1);
                            }
                            let fired = rounds.saturating_sub(ally.burst) as f32;
                            let error = ALLY_AIM_ERROR + ALLY_CLIMB * fired.min(6.0);
                            // Two uniform samples: most bullets go near the center, a few go wide.
                            let mut off = || (rng.gen_range(-1.0..1.0_f32) + rng.gen_range(-1.0..1.0)) * error;
                            let side = dir.cross(Vec3::Y).normalize_or(Vec3::X);
                            let dir = (dir + side * off() + Vec3::Y * (off() + ALLY_CLIMB * fired.min(4.0) * 0.5)).normalize();
                            out_shots.push(AllyShot {
                                muzzle,
                                dir,
                                range: stats.range.min(ALLY_SHOT_RANGE),
                                damage: stats.damage * ALLY_DAMAGE,
                                weapon: ally.weapon,
                            });

                            ally.burst -= 1;
                            ally.fire_cooldown = if ally.burst == 0 { pause * rng.gen_range(0.7..1.4) } else { stats.fire_interval };
                            ally.muzzle_timer = ALLY_MUZZLE_FLASH_DUR;
                        }
                    }
                }
            } else if speed > 0.45 {
                let move_yaw = clamped_vel.x.atan2(clamped_vel.y);
                ally.yaw = lerp_angle(ally.yaw, move_yaw, (8.0 * dt).min(1.0));
            }
        }
    }

    /// Invokes `f(head_world_pos, hp_ratio)` for every damaged ally (zero allocations).
    #[inline]
    pub fn for_each_damaged(&self, mut f: impl FnMut(Vec3, f32)) {
        for ally in &self.allies {
            if ally.hp < ally.max_hp - 0.5 {
                let head_pos = Vec3::new(
                    ally.pos.x,
                    terrain_height(ally.pos.x, ally.pos.y) + 1.85,
                    ally.pos.y,
                );
                let ratio = (ally.hp / ally.max_hp.max(0.001)).clamp(0.0, 1.0);
                f(head_pos, ratio);
            }
        }
    }

    /// Renders articulated friendly soldiers with blue-gray fatigues.
    pub fn render(&self, renderer: &mut Renderer) {
        let flash_col = [1.60, 0.35, 0.25, 1.0];

        for (i, ally) in self.allies.iter().enumerate() {
            let ground = Vec3::new(ally.pos.x, terrain_height(ally.pos.x, ally.pos.y), ally.pos.y);
            let vel = self.velocities.get(i).copied().unwrap_or(Vec2::ZERO);
            let stride = (vel.length() / ALLY_WALK_SPEED).clamp(0.0, 1.25);
            let recoil = (ally.muzzle_timer / ALLY_MUZZLE_FLASH_DUR).clamp(0.0, 1.0);

            // Crisp glowing RTS selection ring under selected soldiers
            if ally.selected {
                let ring_mat = Mat4::from_scale_rotation_translation(
                    Vec3::new(0.95, 0.04, 0.95),
                    Quat::IDENTITY,
                    ground + Vec3::new(0.0, 0.04, 0.0),
                );
                submit_part(
                    renderer,
                    MeshId::Cylinder,
                    ring_mat,
                    [0.15, 1.3, 0.35, 1.8],
                    ground,
                );
            }

            let weapon = ally.weapon;
            let weapon_mat = soldier::submit_soldier(
                renderer,
                &SoldierPose {
                    ground,
                    yaw: ally.yaw,
                    stride,
                    phase: ally.walk_phase,
                    move_angle: vel.x.atan2(vel.y) - ally.yaw,
                    lean: 0.09 * stride,
                    recoil,
                    reload: 0.0,
                    death: 0.0,
                    weapon,
                    unarmed: None,
                    outfit: Outfit::Marine,
                    // Blue-gray fatigues tell the squad apart from the player.
                    tint: lerp_col([0.72, 0.92, 1.18, 1.0], flash_col, ally.hit_flash),
                },
            );

            if ally.muzzle_timer > 0.0 {
                let m = soldier::flash_matrix(weapon_mat, weapon, 0.08 + recoil * 0.18, recoil * 3.1);
                submit_part(renderer, MeshId::Particle, m, [1.0, 0.86, 0.32, 2.3], ground);
            }
        }
    }
}

#[inline]
fn submit_part(renderer: &mut Renderer, mesh: MeshId, model: Mat4, color: [f32; 4], center: Vec3) {
    renderer.submit(
        mesh,
        InstanceRaw::new(model, color),
        center,
        1.35,
    );
}

#[inline]
fn angle_diff(a: f32, b: f32) -> f32 {
    let mut diff = b - a;
    while diff > std::f32::consts::PI {
        diff -= std::f32::consts::TAU;
    }
    while diff < -std::f32::consts::PI {
        diff += std::f32::consts::TAU;
    }
    diff
}

#[inline]
fn lerp_angle(a: f32, b: f32, t: f32) -> f32 {
    a + angle_diff(a, b) * t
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
