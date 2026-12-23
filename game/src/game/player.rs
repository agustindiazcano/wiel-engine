use glam::{Mat4, Vec2, Vec3};
use rand::Rng;
use winit::keyboard::KeyCode;

use toaster_engine::camera::TacticalCamera;
use toaster_engine::input::InputState;
use crate::game::models::terrain_height;
use toaster_engine::renderer::Renderer;
use toaster_engine::types::InstanceRaw;
use crate::game::ids::MeshId;
use crate::game::soldier::{self, Outfit, SoldierPose};
use crate::game::weapons::{Inventory, WeaponKind};
use crate::game::world::World;

pub struct ShotFired {
    /// Where the flash and the tracer start.
    pub muzzle: Vec3,
    /// Where the bullet is traced from: the eye in first person, so it lands on the crosshair.
    pub origin: Vec3,
    pub dir: Vec3,
    pub damage: f32,
    pub shake: f32,
    /// Yaw and pitch added to the view.
    pub kick: Vec2,
    pub is_flame: bool,
    pub range: f32,
}

/// How the command view drives the player's soldier.
#[derive(Copy, Clone, Debug, Default)]
pub struct Drive {
    pub dir: Vec2,
    pub run: bool,
    pub aim: Option<Vec3>,
    pub fire: bool,
}

pub struct Player {
    /// Where the feet are while driving a vehicle.
    pub aboard: Option<Vec3>,
    pub position: Vec2,
    pub velocity: Vec2,
    pub yaw: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub stamina: f32,
    pub max_stamina: f32,
    pub inventory: Inventory,
    pub outfit: Outfit,
    /// Shows the third-person model unarmed in T-pose (sandbox model inspection).
    pub bind_pose: bool,
    /// Shows only the active weapon, 1.4 m above the player position (sandbox model inspection).
    pub inspect_weapon: bool,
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
    /// 0 from the hip, 1 aiming down the sights.
    pub sights: f32,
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
            aboard: None,
            position: Vec2::ZERO,
            velocity: Vec2::ZERO,
            yaw: 0.0,
            hp: 100.0,
            max_hp: 100.0,
            stamina: 100.0,
            max_stamina: 100.0,
            inventory,
            outfit: Outfit::Officer,
            bind_pose: false,
            inspect_weapon: false,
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
            sights: 0.0,
            recoil_kick: 0.0,
            death_progress: 0.0,
            gold: 120,
            xp: 0,
            level: 1,
            xp_to_next: 100,
        }
    }

    pub fn reset(&mut self) {
        self.aboard = None;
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
        self.sights = 0.0;
        self.recoil_kick = 0.0;
        self.death_progress = 0.0;
        self.gold = 120;
        self.xp = 0;
        self.level = 1;
        self.xp_to_next = 100;
    }

    pub fn world_pos(&self) -> Vec3 {
        self.aboard.unwrap_or_else(|| {
            Vec3::new(self.position.x, terrain_height(self.position.x, self.position.y), self.position.y)
        })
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

    /// `aim` is the point under the cursor in the tactical view. `drive` replaces the movement and
    /// fire keys in the command view.
    pub fn update(
        &mut self,
        dt: f32,
        input: &InputState,
        camera: &TacticalCamera,
        world: &World,
        aim: Option<Vec3>,
        drive: Option<Drive>,
    ) -> Option<ShotFired> {
        let aim = drive.map_or(aim, |d| d.aim);
        let trigger = drive.map_or(input.left_down, |d| d.fire);
        self.hit_flash = (self.hit_flash - dt * 4.5).max(0.0);
        self.muzzle_flash = (self.muzzle_flash - dt * 16.0).max(0.0);
        self.recoil = (self.recoil - dt * 2.6).max(0.0);
        self.recoil_kick = (self.recoil_kick - dt * 11.0).max(0.0);
        self.fire_cooldown = (self.fire_cooldown - dt).max(0.0);
        self.dash_cooldown = (self.dash_cooldown - dt).max(0.0);

        if !self.alive {
            self.velocity = Vec2::ZERO;
            self.death_progress = (self.death_progress + dt * 2.5).min(1.0);
            return None;
        }

        // Aim down the sights while the right button is held (first person).
        let raise = input.right_down && camera.is_fps() && self.reload_timer <= 0.0 && self.dash_timer <= 0.0;
        self.sights = if raise { (self.sights + dt * 7.0).min(1.0) } else { (self.sights - dt * 9.0).max(0.0) };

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

        if let Some(d) = drive {
            move_input = d.dir;
        }

        let has_move = move_input.length_squared() > 0.001;
        if has_move {
            move_input = move_input.normalize();
        }
        self.is_moving = has_move;

        // Tactical dash (Space)
        if input.is_key_just_pressed(KeyCode::Space)
            && drive.is_none()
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
            && drive.map_or(input.is_key_down(KeyCode::ShiftLeft) || input.is_key_down(KeyCode::ShiftRight), |d| d.run);
        if self.dash_timer > 0.0 {
            self.dash_timer -= dt;
            self.is_sprinting = false;
            self.velocity = self.dash_dir * Self::DASH_SPEED;
        } else {
            let can_sprint = wants_sprint && self.stamina > 2.0 && self.sights < 0.5;
            self.is_sprinting = can_sprint;
            let target_speed = if can_sprint {
                self.stamina = (self.stamina - 24.0 * dt).max(0.0);
                Self::SPRINT_SPEED
            } else {
                let regen = if has_move { 14.0 } else { 22.0 };
                self.stamina = (self.stamina + regen * dt).min(self.max_stamina);
                Self::WALK_SPEED
            };
            let target_vel = move_input * target_speed * (1.0 - 0.45 * self.sights);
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
            if let Some(aim) = aim {
                let to_aim = Vec2::new(aim.x - self.position.x, aim.z - self.position.y);
                if to_aim.length_squared() > 0.04 {
                    self.yaw = to_aim.x.atan2(to_aim.y);
                }
            } else if speed > 0.5 {
                self.yaw = self.velocity.x.atan2(self.velocity.y);
            }
        }

        // Shooting (LMB)
        if trigger && self.fire_cooldown <= 0.0 && self.reload_timer <= 0.0 {
            if !self.inventory.consume_ammo() {
                self.ammo = 0;
                self.reload_timer = self.reload_duration;
                return None;
            }

            self.ammo = self.inventory.active_ammo();
            self.fire_cooldown = stats.fire_interval;
            self.muzzle_flash = 1.0;
            self.recoil = (self.recoil + 0.24).min(1.0);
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
            let max_spread = stats.spread * move_mult * (0.55 + self.recoil * 1.25) * (1.0 - 0.82 * self.sights);
            let damage = stats.damage * self.damage_multiplier();

            let (muzzle, origin, base) = if camera.is_fps() {
                let fwd = camera.fps_forward().normalize_or(Vec3::Z);
                let right = camera.fps_right().normalize_or(Vec3::X);
                let hip = 1.0 - self.sights;
                let eye = camera.eye_position();
                (eye + fwd * 0.65 + right * 0.14 * hip - Vec3::Y * (0.05 + 0.07 * hip), eye, fwd)
            } else {
                let muzzle = soldier::muzzle_world(self.world_pos(), self.yaw, self.inventory.active);
                let forward = self.forward_xz();
                let mut dir = Vec3::new(forward.x, 0.0, forward.y);
                if let Some(aim) = aim {
                    let to = aim - muzzle;
                    // A target at arm's length must not tilt the barrel into the ground.
                    dir.y = (to.y / Vec2::new(to.x, to.z).length().max(1.5)).clamp(-1.2, 1.2);
                }
                (muzzle, muzzle, dir.normalize())
            };
            let side = base.cross(Vec3::Y).normalize_or(Vec3::X);
            let mut off = || rng.gen_range(-max_spread..max_spread);
            let dir = (base + side * off() + side.cross(base) * off()).normalize_or(base);
            let grip = 1.0 - 0.45 * self.sights;
            let kick = Vec2::new(rng.gen_range(-1.0..1.0) * stats.kick[1], rng.gen_range(0.75..1.25) * stats.kick[0]) * grip;

            return Some(ShotFired {
                muzzle,
                origin,
                dir,
                damage,
                shake: stats.shake * grip,
                kick,
                is_flame: stats.is_flame,
                range: stats.range,
            });
        }

        None
    }

    pub fn render(&self, renderer: &mut Renderer, camera: &TacticalCamera) {
        let stats = self.inventory.active_stats();
        let weapon = self.inventory.active;
        let flash_col = [1.65, 0.35, 0.25, 1.0];
        let stride = (self.velocity.length() / Self::WALK_SPEED).clamp(0.0, 1.35);
        let fps = camera.is_fps();

        let weapon_mat = if fps {
            if !self.alive {
                return;
            }
            let fwd = camera.fps_forward().normalize_or(Vec3::Z);
            let right = camera.fps_right().normalize_or(Vec3::X);
            let up = right.cross(fwd).normalize_or(Vec3::Y);
            // Eye space (-right, up, forward): determinant +1 keeps front-face winding.
            let view = Mat4::from_cols((-right).extend(0.0), up.extend(0.0), fwd.extend(0.0), camera.eye_position().extend(1.0));

            let bob = (self.walk_phase * 2.0).sin() * 0.010 * stride;
            let sway = self.walk_phase.sin() * 0.008 * stride;
            let hip = 1.0 - 0.85 * self.sights;
            let dip = (self.reload_progress() * std::f32::consts::PI).sin().max(0.0);
            let base = match weapon {
                WeaponKind::Pistol => Vec3::new(-0.105, -0.155, 0.42),
                WeaponKind::Flamethrower | WeaponKind::M249 => Vec3::new(-0.150, -0.225, 0.34),
                _ => Vec3::new(-0.125, -0.190, 0.34),
            };
            let sight_y = if self.outfit.weapon(weapon) == MeshId::WeaponCarbine { 0.139 } else { weapon.sight_height() };
            let k = self.sights * self.sights * (3.0 - 2.0 * self.sights);
            let base = base.lerp(Vec3::new(0.0, -sight_y, if weapon == WeaponKind::Pistol { 0.44 } else { 0.26 }), k);
            let local = Mat4::from_translation(base + Vec3::new(sway * hip, -bob * hip - dip * 0.07, -self.recoil_kick * 0.045))
                * Mat4::from_rotation_x(-self.recoil_kick * 0.05 * hip - dip * 0.35)
                * Mat4::from_rotation_z(dip * 0.45);
            soldier::submit_viewmodel(renderer, view, local, weapon, self.reload_progress(), self.outfit, lerp_col([1.0; 4], flash_col, self.hit_flash * 0.5))
        } else {
            let tint = if self.alive { lerp_col([1.0; 4], flash_col, self.hit_flash) } else { [0.62, 0.55, 0.54, 1.0] };
            if self.inspect_weapon {
                let at = self.world_pos() + Vec3::Y * 1.4;
                let model = Mat4::from_translation(at) * Mat4::from_rotation_y(self.yaw);
                return renderer.submit(self.outfit.weapon(weapon), InstanceRaw::new(model, tint), at, 1.0);
            }
            if self.bind_pose {
                return soldier::submit_bind_pose(renderer, self.world_pos(), self.yaw, self.outfit, tint);
            }
            soldier::submit_soldier(
                renderer,
                &SoldierPose {
                    ground: self.world_pos(),
                    yaw: self.yaw,
                    stride,
                    phase: self.walk_phase,
                    move_angle: self.velocity.x.atan2(self.velocity.y) - self.yaw,
                    lean: if self.dash_timer > 0.0 { 0.38 } else { 0.10 * stride },
                    recoil: self.recoil_kick,
                    reload: self.reload_progress(),
                    death: self.death_progress,
                    weapon,
                    unarmed: None,
                    seated: false,
                    outfit: self.outfit,
                    tint,
                },
            )
        };

        if self.muzzle_flash > 0.05 && self.alive {
            let (size, color) = if stats.is_flame {
                (0.16 + self.muzzle_flash * 0.24, [1.0, 0.52, 0.10, 2.8])
            } else {
                (0.07 + self.muzzle_flash * if fps { 0.11 } else { 0.20 }, [1.0, 0.85, 0.28, 2.4])
            };
            let m = soldier::flash_matrix(weapon_mat, weapon, size, self.muzzle_flash * 3.1);
            renderer.submit(MeshId::Particle, InstanceRaw::new(m, color), weapon_mat.w_axis.truncate(), 1.6);
        }
    }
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
