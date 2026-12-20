use glam::{Mat4, Quat, Vec2, Vec3};
use rand::Rng;
use winit::keyboard::KeyCode;

use crate::engine::camera::TacticalCamera;
use crate::engine::input::InputState;
use crate::engine::mesh::terrain_height;
use crate::engine::renderer::Renderer;
use crate::engine::types::{InstanceRaw, MeshId};
use crate::game::weapons::{Inventory, WeaponKind};
use crate::game::world::World;

pub struct ShotFired {
    pub muzzle_world: Vec3,
    pub start_xz: Vec2,
    pub end_xz: Vec2,
    pub dir_xz: Vec2,
    pub dir_3d: Vec3,
    pub damage: f32,
    pub shake: f32,
    pub is_flame: bool,
    pub range: f32,
}

pub struct Player {
    pub position: Vec2,
    pub velocity: Vec2,
    pub yaw: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub stamina: f32,
    pub max_stamina: f32,
    pub inventory: Inventory,
    pub ammo: u32,
    pub max_ammo: u32,
    pub reload_timer: f32,
    pub reload_duration: f32,
    pub fire_cooldown: f32,
    pub walk_phase: f32,
    pub hit_flash: f32,
    pub muzzle_flash: f32,
    pub dash_timer: f32,
    pub dash_cooldown: f32,
    pub dash_dir: Vec2,
    pub alive: bool,
    pub radius: f32,
    pub is_moving: bool,
    pub is_sprinting: bool,
    pub recoil: f32,
    recoil_kick: f32,
    pub death_progress: f32,
    pub gold: u32,
    pub xp: u32,
    pub level: u32,
    pub xp_to_next: u32,
}

impl Default for Player {
    fn default() -> Self {
        Self::new()
    }
}

impl Player {
    pub const WALK_SPEED: f32 = 6.2;
    pub const SPRINT_SPEED: f32 = 9.8;
    pub const DASH_SPEED: f32 = 21.0;
    pub const DASH_DURATION: f32 = 0.16;
    pub const DASH_COOLDOWN: f32 = 0.85;
    pub const DASH_COST: f32 = 26.0;

    pub fn new() -> Self {
        let inventory = Inventory::new();
        let stats = inventory.active_stats();
        let ammo = inventory.active_ammo();
        Self {
            position: Vec2::ZERO,
            velocity: Vec2::ZERO,
            yaw: 0.0,
            hp: 100.0,
            max_hp: 100.0,
            stamina: 100.0,
            max_stamina: 100.0,
            inventory,
            ammo,
            max_ammo: stats.mag,
            reload_timer: 0.0,
            reload_duration: stats.reload_time,
            fire_cooldown: 0.0,
            walk_phase: 0.0,
            hit_flash: 0.0,
            muzzle_flash: 0.0,
            dash_timer: 0.0,
            dash_cooldown: 0.0,
            dash_dir: Vec2::Y,
            alive: true,
            radius: 0.46,
            is_moving: false,
            is_sprinting: false,
            recoil: 0.0,
            recoil_kick: 0.0,
            death_progress: 0.0,
            gold: 120,
            xp: 0,
            level: 1,
            xp_to_next: 100,
        }
    }

    pub fn reset(&mut self) {
        self.inventory.reset();
        let stats = self.inventory.active_stats();
        self.position = Vec2::ZERO;
        self.velocity = Vec2::ZERO;
        self.yaw = 0.0;
        self.hp = 100.0;
        self.max_hp = 100.0;
        self.stamina = 100.0;
        self.max_stamina = 100.0;
        self.ammo = self.inventory.active_ammo();
        self.max_ammo = stats.mag;
        self.reload_timer = 0.0;
        self.reload_duration = stats.reload_time;
        self.fire_cooldown = 0.0;
        self.walk_phase = 0.0;
        self.hit_flash = 0.0;
        self.muzzle_flash = 0.0;
        self.dash_timer = 0.0;
        self.dash_cooldown = 0.0;
        self.dash_dir = Vec2::Y;
        self.alive = true;
        self.is_moving = false;
        self.is_sprinting = false;
        self.recoil = 0.0;
        self.recoil_kick = 0.0;
        self.death_progress = 0.0;
        self.gold = 120;
        self.xp = 0;
        self.level = 1;
        self.xp_to_next = 100;
    }

    pub fn world_pos(&self) -> Vec3 {
        Vec3::new(
            self.position.x,
            terrain_height(self.position.x, self.position.y),
            self.position.y,
        )
    }

    pub fn eye_world_pos(&self) -> Vec3 {
        self.world_pos() + Vec3::new(0.0, 1.52, 0.0)
    }

    pub fn damage_multiplier(&self) -> f32 {
        1.0 + (self.level.saturating_sub(1) as f32) * 0.10
    }

    pub fn add_reward(&mut self, gold: u32, xp: u32) -> bool {
        self.gold = self.gold.saturating_add(gold);
        self.xp = self.xp.saturating_add(xp);
        let mut leveled_up = false;
        while self.xp >= self.xp_to_next {
            self.xp -= self.xp_to_next;
            self.level += 1;
            self.xp_to_next = 100 + (self.level - 1) * 45;
            self.max_hp += 15.0;
            self.hp = (self.hp + 25.0).min(self.max_hp);
            leveled_up = true;
        }
        leveled_up
    }

    pub fn equip_weapon(&mut self, w: WeaponKind) -> bool {
        if self.inventory.equip(w) {
            self.reload_timer = 0.0;
            let stats = self.inventory.active_stats();
            self.max_ammo = stats.mag;
            self.reload_duration = stats.reload_time;
            self.ammo = self.inventory.active_ammo();
            true
        } else {
            false
        }
    }

    pub fn forward_xz(&self) -> Vec2 {
        Vec2::new(self.yaw.sin(), self.yaw.cos())
    }

    pub fn is_reloading(&self) -> bool {
        self.reload_timer > 0.0
    }

    pub fn reload_progress(&self) -> f32 {
        if self.reload_timer <= 0.0 || self.reload_duration <= 0.0 {
            0.0
        } else {
            1.0 - (self.reload_timer / self.reload_duration).clamp(0.0, 1.0)
        }
    }

    pub fn take_damage(&mut self, amount: f32) -> bool {
        if !self.alive {
            return false;
        }
        // Brief damage reduction while mid-dash.
        let scaled = if self.dash_timer > 0.0 {
            amount * 0.25
        } else {
            amount
        };
        self.hp = (self.hp - scaled).max(0.0);
        self.hit_flash = 1.0;
        if self.hp <= 0.0 {
            self.alive = false;
            return true;
        }
        false
    }

    pub fn update(
        &mut self,
        dt: f32,
        input: &InputState,
        camera: &TacticalCamera,
        world: &World,
        screen_w: f32,
        screen_h: f32,
    ) -> Option<ShotFired> {
        self.hit_flash = (self.hit_flash - dt * 4.5).max(0.0);
        self.muzzle_flash = (self.muzzle_flash - dt * 16.0).max(0.0);
        self.recoil = (self.recoil - dt * 6.0).max(0.0);
        self.recoil_kick = (self.recoil_kick - dt * 11.0).max(0.0);
        self.fire_cooldown = (self.fire_cooldown - dt).max(0.0);
        self.dash_cooldown = (self.dash_cooldown - dt).max(0.0);

        if !self.alive {
            self.velocity = Vec2::ZERO;
            self.death_progress = (self.death_progress + dt * 2.5).min(1.0);
            return None;
        }

        // Quick-equip weapons with Digit1..Digit5
        const WEAPON_KEYS: [KeyCode; 5] = [
            KeyCode::Digit1,
            KeyCode::Digit2,
            KeyCode::Digit3,
            KeyCode::Digit4,
            KeyCode::Digit5,
        ];
        for (i, &key) in WEAPON_KEYS.iter().enumerate() {
            if input.is_key_just_pressed(key) {
                self.equip_weapon(WeaponKind::ALL[i]);
            }
        }

        // Keep cached ammo/reload stats synced in case inventory changed externally (e.g. shop)
        let stats = self.inventory.active_stats();
        self.max_ammo = stats.mag;
        self.reload_duration = stats.reload_time;
        self.ammo = self.inventory.active_ammo();

        // Handle reload timer
        if self.reload_timer > 0.0 {
            self.reload_timer -= dt;
            if self.reload_timer <= 0.0 {
                self.reload_timer = 0.0;
                self.inventory.refill_active();
                self.ammo = self.inventory.active_ammo();
            }
        }

        // Manual reload trigger
        if input.is_key_just_pressed(KeyCode::KeyR)
            && self.reload_timer <= 0.0
            && self.ammo < self.max_ammo
        {
            self.reload_timer = self.reload_duration;
        }

        // Camera-relative movement direction on XZ plane
        let cam_fwd = camera.forward_xz().normalize_or_zero();
        let cam_right = camera.right_xz().normalize_or_zero();

        let mut move_input = Vec2::ZERO;
        if input.is_key_down(KeyCode::KeyW) || input.is_key_down(KeyCode::ArrowUp) {
            move_input += cam_fwd;
        }
        if input.is_key_down(KeyCode::KeyS) || input.is_key_down(KeyCode::ArrowDown) {
            move_input -= cam_fwd;
        }
        if input.is_key_down(KeyCode::KeyD) || input.is_key_down(KeyCode::ArrowRight) {
            move_input += cam_right;
        }
        if input.is_key_down(KeyCode::KeyA) || input.is_key_down(KeyCode::ArrowLeft) {
            move_input -= cam_right;
        }

        let has_move = move_input.length_squared() > 0.001;
        if has_move {
            move_input = move_input.normalize();
        }
        self.is_moving = has_move;

        // Tactical dash (Space)
        if input.is_key_just_pressed(KeyCode::Space)
            && self.dash_cooldown <= 0.0
            && self.stamina >= Self::DASH_COST
        {
            self.dash_timer = Self::DASH_DURATION;
            self.dash_cooldown = Self::DASH_COOLDOWN;
            self.stamina -= Self::DASH_COST;
            self.dash_dir = if has_move {
                move_input
            } else {
                self.forward_xz()
            };
        }

        // Sprint logic (Shift)
        let wants_sprint = has_move
            && (input.is_key_down(KeyCode::ShiftLeft) || input.is_key_down(KeyCode::ShiftRight));
        if self.dash_timer > 0.0 {
            self.dash_timer -= dt;
            self.is_sprinting = false;
            self.velocity = self.dash_dir * Self::DASH_SPEED;
        } else {
            let can_sprint = wants_sprint && self.stamina > 2.0;
            self.is_sprinting = can_sprint;
            let target_speed = if can_sprint {
                self.stamina = (self.stamina - 24.0 * dt).max(0.0);
                Self::SPRINT_SPEED
            } else {
                let regen = if has_move { 14.0 } else { 22.0 };
                self.stamina = (self.stamina + regen * dt).min(self.max_stamina);
                Self::WALK_SPEED
            };
            let target_vel = move_input * target_speed;
            let accel = 1.0 - (-18.0 * dt).exp();
            self.velocity = self.velocity.lerp(target_vel, accel);
        }

        self.position += self.velocity * dt;
        self.position = world.resolve_circle(self.position, self.radius);

        let speed = self.velocity.length();
        if speed > 0.35 {
            self.walk_phase += dt * speed * 1.9;
        } else {
            // Gently settle legs back toward neutral
            self.walk_phase += dt * 1.5;
        }

        // Aiming
        if camera.is_fps() {
            self.yaw = camera.fps_yaw;
        } else {
            // Aim toward ground-plane mouse raycast
            let aim_plane_y = terrain_height(self.position.x, self.position.y) + 1.0;
            let ray = camera.screen_to_ray(input.mouse_pos.x, input.mouse_pos.y, screen_w, screen_h);
            if let Some(hit) = ray.intersect_ground_y(aim_plane_y) {
                let to_aim = Vec2::new(hit.x - self.position.x, hit.z - self.position.y);
                if to_aim.length_squared() > 0.04 {
                    self.yaw = to_aim.x.atan2(to_aim.y);
                }
            }
        }

        // Shooting (LMB)
        if input.left_down && self.fire_cooldown <= 0.0 && self.reload_timer <= 0.0 {
            if !self.inventory.consume_ammo() {
                self.ammo = 0;
                self.reload_timer = self.reload_duration;
                return None;
            }

            self.ammo = self.inventory.active_ammo();
            self.fire_cooldown = stats.fire_interval;
            self.muzzle_flash = 1.0;
            self.recoil = (self.recoil + 0.32).min(1.0);
            self.recoil_kick = 1.0;

            if self.ammo == 0 {
                self.reload_timer = self.reload_duration;
            }

            let mut rng = rand::thread_rng();
            let move_mult = if self.is_sprinting {
                1.65
            } else if self.is_moving {
                1.28
            } else {
                1.0
            };
            let max_spread = stats.spread * move_mult * (1.0 + self.recoil * 0.45);
            let damage = stats.damage * self.damage_multiplier();

            let (muzzle_world, start_xz, end_xz, dir_xz, dir_3d) = if camera.is_fps() {
                let base_fwd = camera.fps_forward().normalize_or(Vec3::Z);
                let cam_r = camera.fps_right().normalize_or(Vec3::X);
                let cam_u = cam_r.cross(base_fwd).normalize_or(Vec3::Y);
                let spread_x = rng.gen_range(-max_spread..max_spread);
                let spread_y = rng.gen_range(-max_spread..max_spread);
                let dir_3d = (base_fwd + cam_r * spread_x + cam_u * spread_y).normalize_or(base_fwd);
                let dir_xz = Vec2::new(dir_3d.x, dir_3d.z).normalize_or(Vec2::Y);
                let muzzle_world = camera.eye_position() + base_fwd * 0.65 + cam_r * 0.22 - Vec3::Y * 0.16;
                let start_xz = Vec2::new(muzzle_world.x, muzzle_world.z);
                let end_xz = start_xz + dir_xz * stats.range;
                (muzzle_world, start_xz, end_xz, dir_xz, dir_3d)
            } else {
                let spread = rng.gen_range(-max_spread..max_spread);
                let shot_yaw = self.yaw + spread;
                let dir_xz = Vec2::new(shot_yaw.sin(), shot_yaw.cos()).normalize();
                let dir_3d = Vec3::new(dir_xz.x, 0.0, dir_xz.y);
                let fwd = self.forward_xz();
                let right = Vec2::new(fwd.y, -fwd.x);
                let muzzle_xz = self.position
                    + fwd * (0.34 + self.inventory.active.muzzle_local()[1] * stats.visual_scale[2])
                    + right * 0.24;
                let ground_y = terrain_height(self.position.x, self.position.y);
                let muzzle_world = Vec3::new(muzzle_xz.x, ground_y + 1.15, muzzle_xz.y);
                let end_xz = muzzle_xz + dir_xz * stats.range;
                (muzzle_world, muzzle_xz, end_xz, dir_xz, dir_3d)
            };

            return Some(ShotFired {
                muzzle_world,
                start_xz,
                end_xz,
                dir_xz,
                dir_3d,
                damage,
                shake: stats.shake,
                is_flame: stats.is_flame,
                range: stats.range,
            });
        }

        None
    }

    pub fn render(&self, renderer: &mut Renderer, camera: &TacticalCamera) {
        let stats = self.inventory.active_stats();
        let weapon_scale = Vec3::from_array(stats.visual_scale);
        let weapon_mesh = self.inventory.active.mesh();
        let [muzzle_y, muzzle_z] = self.inventory.active.muzzle_local();
        let flash_col = [1.65, 0.35, 0.25, 1.0];

        if camera.is_fps() {
            if !self.alive {
                return;
            }
            let eye = camera.eye_position();
            let fwd = camera.fps_forward().normalize_or(Vec3::Z);
            let right = camera.fps_right().normalize_or(Vec3::X);
            let up = right.cross(fwd).normalize_or(Vec3::Y);

            let speed = self.velocity.length();
            let stride = (speed / Self::WALK_SPEED).clamp(0.0, 1.35);
            let bob = (self.walk_phase * 2.0).sin() * 0.014 * stride;
            let sway = self.walk_phase.sin() * 0.010 * stride;
            let kick_back = self.recoil_kick * 0.06;
            let kick_up = self.recoil_kick * 0.08;

            let vm_pos =
                eye + fwd * (0.48 - kick_back) + right * (0.24 + sway) - up * (0.20 + bob);

            // Orthonormal basis with local +Z pointing along barrel (fwd), +Y along up, +X = -right
            // so determinant is +1 (preserving CCW front-face winding) for any yaw convention.
            let pitch_kick = Quat::from_axis_angle(right, kick_up);
            let k_fwd = (pitch_kick * fwd).normalize_or(fwd);
            let k_up = (pitch_kick * up).normalize_or(up);
            let basis = Mat4::from_cols(
                (-right).extend(0.0),
                k_up.extend(0.0),
                k_fwd.extend(0.0),
                vm_pos.extend(1.0),
            );
            let rifle_mat = basis * Mat4::from_scale(weapon_scale);
            let vm_col = lerp_col(stats.visual_color, flash_col, self.hit_flash * 0.5);
            renderer.submit_uncullable(
                weapon_mesh,
                InstanceRaw {
                    model: rifle_mat.to_cols_array_2d(),
                    color: vm_col,
                },
            );

            if self.muzzle_flash > 0.05 {
                let s = if stats.is_flame {
                    0.22 + self.muzzle_flash * 0.24
                } else {
                    0.12 + self.muzzle_flash * 0.16
                };
                let flash_hdr = if stats.is_flame {
                    [1.0, 0.52, 0.10, 2.8]
                } else {
                    [1.0, 0.85, 0.28, 2.4]
                };
                let flash_mat = basis
                    * Mat4::from_translation(Vec3::new(
                        0.0,
                        muzzle_y * weapon_scale.y,
                        muzzle_z * weapon_scale.z,
                    ))
                    * Mat4::from_rotation_z(self.muzzle_flash * 3.1)
                    * Mat4::from_scale(Vec3::new(s, s, s * 1.8));
                renderer.submit_uncullable(
                    MeshId::Particle,
                    InstanceRaw {
                        model: flash_mat.to_cols_array_2d(),
                        color: flash_hdr,
                    },
                );
            }
            return;
        }

        // Third-person articulated soldier
        let base_y = terrain_height(self.position.x, self.position.y);
        let root_pos = Vec3::new(self.position.x, base_y, self.position.y);
        let yaw_rot = Quat::from_rotation_y(self.yaw);

        let death_tilt = self.death_progress * std::f32::consts::FRAC_PI_2;
        let death_sink = self.death_progress * 0.12;

        let speed = self.velocity.length();
        let stride = if self.alive {
            (speed / Self::WALK_SPEED).clamp(0.0, 1.35)
        } else {
            0.0
        };
        let swing = self.walk_phase.sin() * 0.65 * stride;
        let bob = (self.walk_phase * 2.0).abs().sin() * 0.055 * stride;
        let lean = if self.dash_timer > 0.0 {
            0.38
        } else {
            0.09 * stride
        };

        let root_rot = yaw_rot * Quat::from_rotation_x(-death_tilt);
        let root = Mat4::from_rotation_translation(
            root_rot,
            root_pos + Vec3::new(0.0, bob - death_sink, 0.0),
        );

        let flash = self.hit_flash;
        let tint = |base: [f32; 4]| -> [f32; 4] {
            if !self.alive {
                [base[0] * 0.45, base[1] * 0.42, base[2] * 0.42, 1.0]
            } else {
                lerp_col(base, flash_col, flash)
            }
        };

        let uniform_col = tint([0.47, 0.44, 0.32, 1.0]);
        let helmet_col = tint([0.52, 0.47, 0.34, 1.0]);
        let trousers_col = tint([0.22, 0.24, 0.19, 1.0]);
        let skin_arm_col = tint([0.28, 0.36, 0.21, 1.0]);
        let rifle_col = tint(stats.visual_color);

        let center = root_pos + Vec3::new(0.0, 0.9, 0.0);

        // Torso (mesh is centered at y=0, height ~0.70m, sits atop 0.65m legs)
        let torso_mat = root
            * Mat4::from_translation(Vec3::new(0.0, 0.97, 0.0))
            * Mat4::from_rotation_x(lean)
            * Mat4::from_scale(Vec3::new(1.02, 1.0, 0.92));
        submit_part(renderer, MeshId::HumanoidBody, torso_mat, uniform_col, center);

        // Helmeted head (mesh centered at y=0, height ~0.34m)
        let head_mat = root
            * Mat4::from_translation(Vec3::new(0.0, 1.50, lean * 0.22))
            * Mat4::from_rotation_x(lean * 0.3)
            * Mat4::from_scale(Vec3::splat(1.02));
        submit_part(renderer, MeshId::SealedMask, head_mat, tint([1.0; 4]), center);
        submit_part(renderer, MeshId::HumanoidHead, head_mat, helmet_col, center);

        // Left & right legs (mesh pivot is at top y=0, extends down to -0.65)
        let leg_scale = Vec3::new(0.94, 1.0, 0.94);
        let left_leg = root
            * Mat4::from_translation(Vec3::new(-0.16, 0.65, 0.0))
            * Mat4::from_rotation_x(swing)
            * Mat4::from_scale(leg_scale);
        let right_leg = root
            * Mat4::from_translation(Vec3::new(0.16, 0.65, 0.0))
            * Mat4::from_rotation_x(-swing)
            * Mat4::from_scale(leg_scale);
        submit_part(renderer, MeshId::HumanoidLeg, left_leg, trousers_col, center);
        submit_part(renderer, MeshId::HumanoidLeg, right_leg, trousers_col, center);

        // Arms raised from shoulders aiming the weapon forward along +Z
        let kick = self.recoil * 0.09;
        let arm_scale = Vec3::new(0.94, 1.04, 0.94);
        let right_arm = root
            * Mat4::from_translation(Vec3::new(0.247, 1.22, 0.02 - kick))
            * Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2 + 0.46)
            * Mat4::from_scale(Vec3::new(0.94, 0.59, 0.94));
        let left_arm = root
            * Mat4::from_translation(Vec3::new(-0.24, 1.20, 0.04 - kick * 0.7))
            * Mat4::from_rotation_y(0.84)
            * Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2 + 0.21)
            * Mat4::from_scale(arm_scale);
        submit_part(renderer, MeshId::HumanoidArm, right_arm, skin_arm_col, center);
        submit_part(renderer, MeshId::HumanoidArm, left_arm, skin_arm_col, center);

        // Weapon pointing forward along local +Z (origin at pistol grip, muzzle at +0.92 * scale.z)
        let rifle_mat = root
            * Mat4::from_translation(Vec3::new(0.24, 1.12, 0.34 - kick))
            * Mat4::from_scale(weapon_scale);
        submit_part(renderer, weapon_mesh, rifle_mat, rifle_col, center);

        // Crisp emissive muzzle flash octahedron right at muzzle brake
        if self.muzzle_flash > 0.05 && self.alive {
            let s = if stats.is_flame {
                0.24 + self.muzzle_flash * 0.28
            } else {
                0.18 + self.muzzle_flash * 0.24
            };
            let flash_hdr = if stats.is_flame {
                [1.0, 0.52, 0.10, 2.8]
            } else {
                [1.0, 0.85, 0.28, 2.4]
            };
            let flash_mat = root
                * Mat4::from_translation(Vec3::new(
                    0.24,
                    1.12 + muzzle_y * weapon_scale.y,
                    0.34 - kick + muzzle_z * weapon_scale.z,
                ))
                * Mat4::from_rotation_z(self.muzzle_flash * 3.1)
                * Mat4::from_scale(Vec3::new(s, s, s * 1.9));
            submit_part(renderer, MeshId::Particle, flash_mat, flash_hdr, center);
        }
    }
}

/// Linear skin tone for the face mesh (not tinted by uniform colors).
pub const SKIN_COL: [f32; 4] = [0.62, 0.42, 0.31, 1.0];

#[inline]
fn submit_part(renderer: &mut Renderer, mesh: MeshId, model: Mat4, color: [f32; 4], center: Vec3) {
    renderer.submit(
        mesh,
        InstanceRaw {
            model: model.to_cols_array_2d(),
            color,
        },
        center,
        1.35,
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
