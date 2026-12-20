pub mod allies;
pub mod effects;
pub mod menu;
pub mod player;
pub mod shop;
pub mod weapons;
pub mod world;
pub mod zombie;

use glam::Vec3;
use winit::keyboard::KeyCode;

use crate::engine::camera::TacticalCamera;
use crate::engine::input::InputState;
use crate::engine::mesh::terrain_height;
use crate::engine::renderer::Renderer;
use crate::engine::types::{GraphicsMode, RenderStats, TimeOfDay};
use crate::game::allies::{AllyManager, AllyShot};
use crate::game::effects::Effects;
use crate::game::menu::{MenuAction, PauseMenu};
use crate::game::player::Player;
use crate::game::shop::{ShopAction, ShopMenu, MEDKIT_COST, SOLDIER_COST, XP_AMOUNT, XP_COST};
use crate::game::world::World;
use crate::game::zombie::{BulletHit, ZombieKind, ZombieManager};

pub struct Game {
    pub world: World,
    pub player: Player,
    pub allies: AllyManager,
    pub zombies: ZombieManager,
    pub effects: Effects,
    pub camera: TacticalCamera,
    pub input: InputState,
    pub menu: PauseMenu,
    pub shop: ShopMenu,
    pub should_exit: bool,
    pub elapsed: f32,
    muzzle_light_timer: f32,
    last_wave: u32,
    ally_shots_buf: Vec<AllyShot>,
    flame_hits_buf: Vec<BulletHit>,
    screen_w: f32,
    screen_h: f32,
}

impl Game {
    pub fn new(width: f32, height: f32) -> Self {
        let aspect = (width / height.max(1.0)).max(0.1);
        let zombies = ZombieManager::new();
        let last_wave = zombies.wave;
        Self {
            world: World::generate(),
            player: Player::new(),
            allies: AllyManager::new(),
            zombies,
            effects: Effects::new(),
            camera: TacticalCamera::new(aspect),
            input: InputState::new(),
            menu: PauseMenu::new(),
            shop: ShopMenu::new(),
            should_exit: false,
            elapsed: 0.0,
            muzzle_light_timer: 0.0,
            last_wave,
            ally_shots_buf: Vec::with_capacity(16),
            flame_hits_buf: Vec::with_capacity(32),
            screen_w: width.max(1.0),
            screen_h: height.max(1.0),
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.screen_w = width.max(1) as f32;
        self.screen_h = height.max(1) as f32;
        self.camera.resize(width, height);
    }

    pub fn restart(&mut self) {
        self.player.reset();
        self.allies.reset();
        self.zombies.reset();
        self.effects.reset();
        self.last_wave = self.zombies.wave;
        self.muzzle_light_timer = 0.0;
        self.camera.follow_target(self.player.world_pos(), 1.0);
        self.camera.set_fps_eye(self.player.eye_world_pos());
    }

    /// True when actively playing in First-Person mode with no overlay menu open.
    pub fn wants_cursor_lock(&self) -> bool {
        self.camera.is_fps() && !self.menu.open && !self.shop.open
    }

    fn kill_reward(kind: ZombieKind) -> (u32, u32) {
        match kind {
            ZombieKind::Shambler => (15, 12),
            ZombieKind::Runner => (22, 18),
            ZombieKind::Brute => (65, 55),
        }
    }

    pub fn update(&mut self, raw_dt: f32, screen_w: f32, screen_h: f32) {
        let dt = raw_dt.clamp(0.0, 0.05);
        self.screen_w = screen_w.max(1.0);
        self.screen_h = screen_h.max(1.0);

        // Escape closes shop if open, otherwise toggles the Pause Menu
        if self.input.is_key_just_pressed(KeyCode::Escape) {
            if self.shop.open {
                self.shop.open = false;
            } else {
                self.menu.toggle();
            }
            self.input.end_frame();
            return;
        }

        // B or Tab toggles the Armory & Squad Shop (when Pause Menu is closed)
        if !self.menu.open
            && (self.input.is_key_just_pressed(KeyCode::KeyB)
                || self.input.is_key_just_pressed(KeyCode::Tab))
        {
            self.shop.toggle();
            self.input.end_frame();
            return;
        }

        // Pause Menu handling
        if self.menu.open {
            match self.menu.update(&self.input, self.screen_w, self.screen_h) {
                MenuAction::Resume => {
                    self.menu.open = false;
                }
                MenuAction::Restart => {
                    self.restart();
                    self.menu.open = false;
                }
                MenuAction::Exit => {
                    self.should_exit = true;
                }
                MenuAction::None => {}
            }
            self.input.end_frame();
            return;
        }

        // Shop Menu handling (pauses simulation while shopping)
        if self.shop.open {
            match self.shop.update(&self.input, self.screen_w, self.screen_h) {
                ShopAction::BuyOrEquipWeapon(w) => {
                    if self.player.inventory.is_owned(w) {
                        self.player.equip_weapon(w);
                    } else {
                        let cost = w.stats().cost;
                        if self.player.gold >= cost {
                            self.player.gold -= cost;
                            self.player.inventory.unlock_and_equip(w);
                            self.player.equip_weapon(w);
                        }
                    }
                }
                ShopAction::HireSoldier => {
                    if self.player.gold >= SOLDIER_COST {
                        self.player.gold -= SOLDIER_COST;
                        self.allies.spawn_near(self.player.position, &self.world);
                    }
                }
                ShopAction::BuyXp => {
                    if self.player.gold >= XP_COST {
                        self.player.gold -= XP_COST;
                        self.player.add_reward(0, XP_AMOUNT);
                    }
                }
                ShopAction::BuyMedkit => {
                    if self.player.gold >= MEDKIT_COST && self.player.hp < self.player.max_hp - 0.5
                    {
                        self.player.gold -= MEDKIT_COST;
                        self.player.hp = (self.player.hp + 50.0).min(self.player.max_hp);
                    }
                }
                ShopAction::Close => {
                    self.shop.open = false;
                }
                ShopAction::None => {}
            }
            self.input.end_frame();
            return;
        }

        // Toggle 3rd-Person <-> First-Person camera with C
        if self.input.is_key_just_pressed(KeyCode::KeyC) {
            self.camera
                .toggle_mode(self.player.eye_world_pos(), self.player.yaw);
        }

        self.elapsed += dt;
        self.muzzle_light_timer = (self.muzzle_light_timer - dt).max(0.0);

        // Camera controls depending on active CameraMode
        if self.camera.is_fps() {
            let look = if self.input.raw_mouse_delta.length_squared() > 1e-6 {
                self.input.raw_mouse_delta
            } else {
                self.input.mouse_delta
            };
            if look.x.abs() > 1e-4 || look.y.abs() > 1e-4 {
                self.camera.fps_look(look.x, look.y);
            }
        } else {
            let mut dyaw = 0.0_f32;
            if self.input.is_key_down(KeyCode::KeyQ) {
                dyaw += 2.1 * dt;
            }
            if self.input.is_key_down(KeyCode::KeyE) {
                dyaw -= 2.1 * dt;
            }
            let mut dpitch = 0.0_f32;
            if self.input.right_down {
                dyaw -= self.input.mouse_delta.x * 0.0065;
                dpitch -= self.input.mouse_delta.y * 0.0045;
            }
            if dyaw.abs() > 1e-6 || dpitch.abs() > 1e-6 {
                self.camera.orbit(dyaw, dpitch);
            }
            if self.input.scroll_delta.abs() > 1e-4 {
                self.camera.zoom(-self.input.scroll_delta * 2.2);
            }
        }

        // Restart prompt when dead
        if !self.player.alive
            && (self.input.is_key_just_pressed(KeyCode::KeyR)
                || self.input.is_key_just_pressed(KeyCode::Enter))
        {
            self.restart();
            self.input.end_frame();
            return;
        }

        let was_dashing = self.player.dash_timer > 0.0;

        // Player update (movement, aiming, weapons, firing)
        let shot = self.player.update(
            dt,
            &self.input,
            &self.camera,
            &self.world,
            self.screen_w,
            self.screen_h,
        );

        if !was_dashing && self.player.dash_timer > 0.0 {
            self.effects
                .spawn_dash_dust(self.player.position, self.player.dash_dir);
        }

        // Resolve player shot (Flamethrower cone OR ballistic raycast)
        if let Some(shot) = shot {
            self.muzzle_light_timer = if shot.is_flame { 0.14 } else { 0.085 };
            self.camera.add_shake(shot.shake, 0.07);

            if shot.is_flame {
                self.effects.spawn_flame_jet(shot.muzzle_world, shot.dir_3d);
                self.zombies.damage_in_cone(
                    shot.start_xz,
                    shot.dir_xz,
                    shot.range,
                    0.82,
                    shot.damage,
                    &mut self.flame_hits_buf,
                );
                let mut any_hit = false;
                let mut any_kill = false;
                for i in 0..self.flame_hits_buf.len() {
                    let hit = &self.flame_hits_buf[i];
                    any_hit = true;
                    let hit_y = terrain_height(hit.pos_xz.x, hit.pos_xz.y) + 1.05;
                    let hit_world = Vec3::new(hit.pos_xz.x, hit_y, hit.pos_xz.y);
                    self.effects.spawn_blood(hit_world, shot.dir_xz, hit.killed);
                    if hit.killed {
                        any_kill = true;
                        let (g, xp) = Self::kill_reward(hit.kind);
                        self.player.add_reward(g, xp);
                    }
                }
                if any_hit {
                    self.effects.trigger_hit_marker(any_kill);
                }
            } else {
                self.effects.spawn_muzzle_flash(shot.muzzle_world, shot.dir_xz);
                let obs_t = self.world.raycast_obstacles(shot.start_xz, shot.end_xz);
                let max_t = obs_t.unwrap_or(1.0);

                if let Some(hit) = self.zombies.raycast_and_hit(
                    shot.start_xz,
                    shot.end_xz,
                    max_t,
                    shot.damage,
                    shot.dir_xz,
                ) {
                    let hit_y = terrain_height(hit.pos_xz.x, hit.pos_xz.y) + 1.05;
                    let hit_world = Vec3::new(hit.pos_xz.x, hit_y, hit.pos_xz.y);
                    self.effects.spawn_tracer(shot.muzzle_world, hit_world, true);
                    self.effects.spawn_blood(hit_world, shot.dir_xz, hit.killed);
                    self.effects.trigger_hit_marker(hit.killed);

                    if hit.killed {
                        let (g, xp) = Self::kill_reward(hit.kind);
                        self.player.add_reward(g, xp);
                        let shake = if hit.kind == ZombieKind::Brute {
                            0.42
                        } else {
                            0.16
                        };
                        self.camera.add_shake(shake, 0.14);
                    }
                } else if let Some(t) = obs_t {
                    let hit_xz = shot.start_xz.lerp(shot.end_xz, t);
                    let hit_y = terrain_height(hit_xz.x, hit_xz.y) + 1.02;
                    let hit_world = Vec3::new(hit_xz.x, hit_y, hit_xz.y);
                    self.effects.spawn_tracer(shot.muzzle_world, hit_world, false);
                    self.effects.spawn_sparks(hit_world, -shot.dir_xz, 7);
                } else {
                    let end_world = Vec3::new(
                        shot.end_xz.x,
                        terrain_height(shot.end_xz.x, shot.end_xz.y) + 1.02,
                        shot.end_xz.y,
                    );
                    self.effects.spawn_tracer(shot.muzzle_world, end_world, false);
                }
            }
        }

        // Allied squad AI & gunfire
        self.allies.update(
            dt,
            self.player.position,
            &self.world,
            &self.zombies,
            &mut self.ally_shots_buf,
        );
        for i in 0..self.ally_shots_buf.len() {
            let ashot = self.ally_shots_buf[i].clone();
            self.effects.spawn_muzzle_flash(ashot.muzzle_world, ashot.dir_xz);
            let obs_t = self.world.raycast_obstacles(ashot.start_xz, ashot.end_xz);
            let max_t = obs_t.unwrap_or(1.0);
            if let Some(hit) = self.zombies.raycast_and_hit(
                ashot.start_xz,
                ashot.end_xz,
                max_t,
                ashot.damage,
                ashot.dir_xz,
            ) {
                let hit_y = terrain_height(hit.pos_xz.x, hit.pos_xz.y) + 1.05;
                let hit_world = Vec3::new(hit.pos_xz.x, hit_y, hit.pos_xz.y);
                self.effects.spawn_tracer(ashot.muzzle_world, hit_world, true);
                self.effects.spawn_blood(hit_world, ashot.dir_xz, hit.killed);
                if hit.killed {
                    let (g, xp) = Self::kill_reward(hit.kind);
                    self.player.add_reward(g, xp);
                }
            } else {
                let end_xz = ashot.start_xz.lerp(ashot.end_xz, max_t);
                let end_world = Vec3::new(
                    end_xz.x,
                    terrain_height(end_xz.x, end_xz.y) + 1.02,
                    end_xz.y,
                );
                self.effects.spawn_tracer(ashot.muzzle_world, end_world, false);
            }
        }

        // Zombie AI, crowd separation, obstacle collisions, and melee damage
        let dmg_taken = self.zombies.update(
            dt,
            self.player.position,
            self.player.radius,
            self.player.alive,
            &self.world,
        );
        if dmg_taken > 0.0 {
            let died = self.player.take_damage(dmg_taken);
            self.effects
                .trigger_damage((dmg_taken / 28.0).clamp(0.28, 0.95));
            self.camera.add_shake(if died { 0.85 } else { 0.34 }, 0.22);
            let p_world = self.player.world_pos() + Vec3::new(0.0, 1.0, 0.0);
            self.effects
                .spawn_blood(p_world, -self.player.forward_xz(), died);
        }

        // Wave-clear bonus
        if self.zombies.wave > self.last_wave {
            self.last_wave = self.zombies.wave;
            self.player.add_reward(100, 50);
        }

        // Particles & tracers physics
        self.effects.update(dt);

        // Sync camera position
        let follow_pos = self.player.world_pos() + Vec3::new(0.0, 0.9, 0.0);
        self.camera.follow_target(follow_pos, dt);
        self.camera.set_fps_eye(self.player.eye_world_pos());
        self.camera.update(dt);

        self.input.end_frame();
    }

    pub fn render(&mut self, renderer: &mut Renderer) -> Result<RenderStats, wgpu::SurfaceError> {
        let target = self.player.world_pos() + Vec3::new(0.0, 0.9, 0.0);
        let eye = self.camera.eye_position();
        let vp = self.camera.view_proj();
        let frustum = self.camera.frustum();

        let (flash_pos, flash_dir) = if self.camera.is_fps() {
            let fwd = self.camera.fps_forward();
            (eye + fwd * 0.45 - Vec3::Y * 0.12, fwd)
        } else {
            let fwd = self.player.forward_xz();
            (
                self.player.world_pos() + Vec3::new(fwd.x * 0.65, 1.25, fwd.y * 0.65),
                Vec3::new(fwd.x, -0.14, fwd.y).normalize_or(Vec3::Z),
            )
        };
        let muzzle_intensity = (self.muzzle_light_timer / 0.085).clamp(0.0, 1.0);

        renderer.begin_frame(
            eye,
            target,
            vp,
            frustum,
            self.menu.graphics_mode,
            self.menu.time_of_day,
            self.elapsed,
            flash_pos,
            flash_dir,
            muzzle_intensity,
        );
        self.world.render(renderer);
        self.zombies.render(renderer);
        self.allies.render(renderer);
        self.player.render(renderer, &self.camera);
        self.effects.render(renderer);
        self.effects.submit_hud(
            renderer,
            &self.camera,
            &self.player,
            &self.zombies,
            &self.allies,
            self.input.mouse_pos,
            self.screen_w,
            self.screen_h,
            self.menu.open || self.shop.open,
        );
        self.shop.render(
            renderer,
            self.player.gold,
            self.player.level,
            self.player.xp,
            self.player.xp_to_next,
            self.allies.count(),
            &self.player.inventory,
            self.player.hp,
            self.player.max_hp,
        );
        self.menu.render(renderer);
        renderer.render()
    }

    pub fn graphics_mode(&self) -> GraphicsMode {
        self.menu.graphics_mode
    }

    pub fn time_of_day(&self) -> TimeOfDay {
        self.menu.time_of_day
    }

    pub fn wave(&self) -> u32 {
        self.zombies.wave
    }

    pub fn kills(&self) -> u32 {
        self.zombies.kills
    }

    pub fn alive_zombies(&self) -> u32 {
        self.zombies.alive_count()
    }

    pub fn player_hp(&self) -> i32 {
        self.player.hp.ceil() as i32
    }

    pub fn player_ammo(&self) -> u32 {
        self.player.ammo
    }
}
