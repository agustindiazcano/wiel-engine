use glam::{Mat4, Quat, Vec2, Vec3};
use rand::Rng;
use winit::keyboard::KeyCode;

use crate::engine::camera::TacticalCamera;
use crate::engine::input::InputState;
use crate::engine::mesh::terrain_height;
use crate::engine::renderer::Renderer;
use crate::engine::types::{InstanceRaw, MeshId};
use crate::game::world::World;

pub struct ShotInfo {
    pub muzzle_world: Vec3,
    pub start_xz: Vec2,
    pub end_xz: Vec2,
    pub dir_xz: Vec2,
}

pub struct Player {
    pub position: Vec2,
    pub velocity: Vec2,
    pub yaw: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub stamina: f32,
    pub max_stamina: f32,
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
    pub death_progress: f32,
}

impl Default for Player {
    fn default() -> Self {
        Self::new()
    }
}

impl Player {
    pub const FIRE_INTERVAL: f32 = 0.088;
    pub const MAX_RANGE: f32 = 56.0;
    pub const WALK_SPEED: f32 = 6.2;
    pub const SPRINT_SPEED: f32 = 9.8;
    pub const DASH_SPEED: f32 = 21.0;
    pub const DASH_DURATION: f32 = 0.16;
    pub const DASH_COOLDOWN: f32 = 0.85;
    pub const DASH_COST: f32 = 26.0;

    pub fn new() -> Self {
        Self {
            position: Vec2::ZERO,
            velocity: Vec2::ZERO,
            yaw: 0.0,
            hp: 100.0,
            max_hp: 100.0,
            stamina: 100.0,
            max_stamina: 100.0,
            ammo: 30,
            max_ammo: 30,
            reload_timer: 0.0,
            reload_duration: 1.30,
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
            death_progress: 0.0,
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    pub fn world_pos(&self) -> Vec3 {
        Vec3::new(self.position.x, terrain_height(self.position.x, self.position.y), self.position.y)
    }

    pub fn forward_xz(&self) -> Vec2 {
        Vec2::new(self.yaw.sin(), self.yaw.cos())
    }

    pub fn is_reloading(&self) -> bool {
        self.reload_timer > 0.0
    }

    pub fn reload_progress(&self) -> f32 {
        if self.reload_timer <= 0.0 {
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
        let scaled = if self.dash_timer > 0.0 { amount * 0.25 } else { amount };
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
    ) -> Option<ShotInfo> {
        self.hit_flash = (self.hit_flash - dt * 4.5).max(0.0);
        self.muzzle_flash = (self.muzzle_flash - dt * 16.0).max(0.0);
        self.recoil = (self.recoil - dt * 6.0).max(0.0);
        self.fire_cooldown = (self.fire_cooldown - dt).max(0.0);
        self.dash_cooldown = (self.dash_cooldown - dt).max(0.0);

        if !self.alive {
            self.velocity = Vec2::ZERO;
            self.death_progress = (self.death_progress + dt * 2.5).min(1.0);
            return None;
        }

        // Handle reload timer
        if self.reload_timer > 0.0 {
            self.reload_timer -= dt;
            if self.reload_timer <= 0.0 {
                self.reload_timer = 0.0;
                self.ammo = self.max_ammo;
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

        // Aim toward ground-plane mouse raycast
        let aim_plane_y = terrain_height(self.position.x, self.position.y) + 1.0;
        let ray = camera.screen_to_ray(input.mouse_pos.x, input.mouse_pos.y, screen_w, screen_h);
        if let Some(hit) = ray.intersect_ground_y(aim_plane_y) {
            let to_aim = Vec2::new(hit.x - self.position.x, hit.z - self.position.y);
            if to_aim.length_squared() > 0.04 {
                self.yaw = to_aim.x.atan2(to_aim.y);
            }
        }

        // Shooting (LMB automatic rifle)
        if input.left_down && self.fire_cooldown <= 0.0 && self.reload_timer <= 0.0 {
            if self.ammo == 0 {
                self.reload_timer = self.reload_duration;
                return None;
            }

            self.ammo -= 1;
            self.fire_cooldown = Self::FIRE_INTERVAL;
            self.muzzle_flash = 1.0;
            self.recoil = (self.recoil + 0.32).min(1.0);

            if self.ammo == 0 {
                self.reload_timer = self.reload_duration;
            }

            let mut rng = rand::thread_rng();
            let base_spread = if self.is_sprinting {
                0.068
            } else if self.is_moving {
                0.040
            } else {
                0.022
            };
            let spread = rng.gen_range(-base_spread..base_spread) * (1.0 + self.recoil * 0.45);
            let shot_yaw = self.yaw + spread;
            let dir_xz = Vec2::new(shot_yaw.sin(), shot_yaw.cos()).normalize();
            let fwd = self.forward_xz();
            let right = Vec2::new(fwd.y, -fwd.x);
            let muzzle_xz = self.position + fwd * 1.24 + right * 0.24;
            let ground_y = terrain_height(self.position.x, self.position.y);
            let muzzle_world = Vec3::new(muzzle_xz.x, ground_y + 1.15, muzzle_xz.y);
            let end_xz = muzzle_xz + dir_xz * Self::MAX_RANGE;

            return Some(ShotInfo {
                muzzle_world,
                start_xz: muzzle_xz,
                end_xz,
                dir_xz,
            });
        }

        None
    }

    pub fn render(&self, renderer: &mut Renderer) {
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
        let root = Mat4::from_rotation_translation(root_rot, root_pos + Vec3::new(0.0, bob - death_sink, 0.0));

        let flash = self.hit_flash;
        let flash_col = [1.65, 0.35, 0.25, 1.0];
        let tint = |base: [f32; 4]| -> [f32; 4] {
            if !self.alive {
                [base[0] * 0.45, base[1] * 0.42, base[2] * 0.42, 1.0]
            } else {
                lerp_col(base, flash_col, flash)
            }
        };

        let uniform_col = tint([0.30, 0.39, 0.23, 1.0]);
        let helmet_col = tint([0.21, 0.27, 0.17, 1.0]);
        let trousers_col = tint([0.22, 0.24, 0.19, 1.0]);
        let skin_arm_col = tint([0.28, 0.36, 0.21, 1.0]);
        let rifle_col = tint([1.0, 1.0, 1.0, 1.0]);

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
        submit_part(renderer, MeshId::HumanoidLimb, left_leg, trousers_col, center);
        submit_part(renderer, MeshId::HumanoidLimb, right_leg, trousers_col, center);

        // Arms raised from shoulders aiming the rifle forward along +Z
        let kick = self.recoil * 0.09;
        let arm_scale = Vec3::new(0.76, 0.88, 0.76);
        let right_arm = root
            * Mat4::from_translation(Vec3::new(0.28, 1.22, 0.02 - kick))
            * Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2 + 0.12)
            * Mat4::from_scale(arm_scale);
        let left_arm = root
            * Mat4::from_translation(Vec3::new(-0.24, 1.20, 0.04 - kick * 0.7))
            * Mat4::from_rotation_y(0.56)
            * Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2 + 0.18)
            * Mat4::from_scale(arm_scale);
        submit_part(renderer, MeshId::HumanoidLimb, right_arm, skin_arm_col, center);
        submit_part(renderer, MeshId::HumanoidLimb, left_arm, skin_arm_col, center);

        // Rifle pointing forward along local +Z (origin at pistol grip, muzzle at +0.92)
        let rifle_mat = root
            * Mat4::from_translation(Vec3::new(0.24, 1.12, 0.34 - kick))
            * Mat4::from_scale(Vec3::new(1.0, 1.0, 1.02));
        submit_part(renderer, MeshId::WeaponRifle, rifle_mat, rifle_col, center);

        // Crisp emissive muzzle flash octahedron right at muzzle brake
        if self.muzzle_flash > 0.05 && self.alive {
            let s = 0.18 + self.muzzle_flash * 0.24;
            let flash_mat = root
                * Mat4::from_translation(Vec3::new(0.24, 1.18, 1.32))
                * Mat4::from_rotation_z(self.muzzle_flash * 3.1)
                * Mat4::from_scale(Vec3::new(s, s, s * 1.9));
            submit_part(
                renderer,
                MeshId::Particle,
                flash_mat,
                [1.0, 0.85, 0.28, 2.4],
                center,
            );
        }
    }
}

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
