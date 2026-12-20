pub mod effects;
pub mod menu;
pub mod player;
pub mod world;
pub mod zombie;

use glam::Vec3;
use rand::Rng;
use winit::keyboard::KeyCode;

use crate::engine::camera::TacticalCamera;
use crate::engine::input::InputState;
use crate::engine::mesh::terrain_height;
use crate::engine::renderer::Renderer;
use crate::engine::types::{GraphicsMode, RenderStats, TimeOfDay};
use crate::game::effects::Effects;
use crate::game::menu::{MenuAction, PauseMenu};
use crate::game::player::Player;
use crate::game::world::World;
use crate::game::zombie::{ZombieKind, ZombieManager};

pub struct Game {
    pub world: World,
    pub player: Player,
    pub zombies: ZombieManager,
    pub effects: Effects,
    pub camera: TacticalCamera,
    pub input: InputState,
    pub menu: PauseMenu,
    pub should_exit: bool,
    pub elapsed: f32,
    muzzle_light_timer: f32,
    screen_w: f32,
    screen_h: f32,
}

impl Game {
    pub fn new(width: f32, height: f32) -> Self {
        let aspect = (width / height.max(1.0)).max(0.1);
        Self {
            world: World::generate(),
            player: Player::new(),
            zombies: ZombieManager::new(),
            effects: Effects::new(),
            camera: TacticalCamera::new(aspect),
            input: InputState::new(),
            menu: PauseMenu::new(),
            should_exit: false,
            elapsed: 0.0,
            muzzle_light_timer: 0.0,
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
        self.zombies.reset();
        self.effects.reset();
        self.camera.follow_target(self.player.world_pos(), 1.0);
    }

    pub fn update(&mut self, raw_dt: f32, screen_w: f32, screen_h: f32) {
        let dt = raw_dt.clamp(0.0, 0.05);
        self.screen_w = screen_w.max(1.0);
        self.screen_h = screen_h.max(1.0);

        // Toggle Escape Pause Menu
        if self.input.is_key_just_pressed(KeyCode::Escape) {
            self.menu.toggle();
            self.input.end_frame();
            return;
        }

        // When Pause Menu is open, pause gameplay simulation and handle menu input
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

        self.elapsed += dt;
        self.muzzle_light_timer = (self.muzzle_light_timer - dt).max(0.0);

        // Camera orbit via Q/E keys
        let mut dyaw = 0.0_f32;
        if self.input.is_key_down(KeyCode::KeyQ) {
            dyaw += 2.1 * dt;
        }
        if self.input.is_key_down(KeyCode::KeyE) {
            dyaw -= 2.1 * dt;
        }

        // Camera orbit via RMB drag
        let mut dpitch = 0.0_f32;
        if self.input.right_down {
            dyaw -= self.input.mouse_delta.x * 0.0065;
            dpitch -= self.input.mouse_delta.y * 0.0045;
        }
        if dyaw.abs() > 1e-6 || dpitch.abs() > 1e-6 {
            self.camera.orbit(dyaw, dpitch);
        }

        // Camera zoom via scroll wheel (scroll up = zoom in)
        if self.input.scroll_delta.abs() > 1e-4 {
            self.camera.zoom(-self.input.scroll_delta * 2.2);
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

        // Track dash start for dust puff
        let was_dashing = self.player.dash_timer > 0.0;

        // Player update (movement, aiming, firing)
        let shot = self.player.update(
            dt,
            &self.input,
            &self.camera,
            &self.world,
            self.screen_w,
            self.screen_h,
        );

        if !was_dashing && self.player.dash_timer > 0.0 {
            self.effects.spawn_dash_dust(self.player.position, self.player.dash_dir);
        }

        // Resolve gunshot raycast against obstacles & zombies (closest wins)
        if let Some(shot) = shot {
            self.muzzle_light_timer = 0.085;
            self.effects.spawn_muzzle_flash(shot.muzzle_world, shot.dir_xz);
            self.camera.add_shake(0.11, 0.07);

            let obs_t = self.world.raycast_obstacles(shot.start_xz, shot.end_xz);
            let max_t = obs_t.unwrap_or(1.0);

            let mut rng = rand::thread_rng();
            let dmg = rng.gen_range(24.0..30.0);

            if let Some(hit) = self
                .zombies
                .raycast_and_hit(shot.start_xz, shot.end_xz, max_t, dmg, shot.dir_xz)
            {
                let hit_y = terrain_height(hit.pos_xz.x, hit.pos_xz.y) + 1.05;
                let hit_world = Vec3::new(hit.pos_xz.x, hit_y, hit.pos_xz.y);
                self.effects.spawn_tracer(shot.muzzle_world, hit_world, true);
                self.effects.spawn_blood(hit_world, shot.dir_xz, hit.killed);
                self.effects.trigger_hit_marker(hit.killed);

                if hit.killed {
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
            self.effects.trigger_damage((dmg_taken / 28.0).clamp(0.28, 0.95));
            self.camera.add_shake(if died { 0.85 } else { 0.34 }, 0.22);
            let p_world = self.player.world_pos() + Vec3::new(0.0, 1.0, 0.0);
            self.effects.spawn_blood(p_world, -self.player.forward_xz(), died);
        }

        // Particles & tracers physics
        self.effects.update(dt);

        // Camera follows player smoothly
        let follow_pos = self.player.world_pos() + Vec3::new(0.0, 0.9, 0.0);
        self.camera.follow_target(follow_pos, dt);
        self.camera.update(dt);

        self.input.end_frame();
    }

    pub fn render(&mut self, renderer: &mut Renderer) -> Result<RenderStats, wgpu::SurfaceError> {
        let target = self.player.world_pos() + Vec3::new(0.0, 0.9, 0.0);
        let eye = self.camera.eye_position();
        let vp = self.camera.view_proj();
        let frustum = self.camera.frustum();

        let fwd = self.player.forward_xz();
        let flash_pos = self.player.world_pos()
            + Vec3::new(fwd.x * 0.65, 1.25, fwd.y * 0.65);
        let flash_dir = Vec3::new(fwd.x, -0.14, fwd.y).normalize_or(Vec3::Z);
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
        self.player.render(renderer);
        self.effects.render(renderer);
        self.effects.submit_hud(
            renderer,
            &self.camera,
            &self.player,
            &self.zombies,
            self.input.mouse_pos,
            self.screen_w,
            self.screen_h,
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
