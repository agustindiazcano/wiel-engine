pub mod allies;
pub mod blackstorm;
pub mod cinematic;
pub mod console;
pub mod effects;
pub mod menu;
pub mod player;
pub mod shop;
pub mod soldier;
pub mod sound;
#[cfg(test)]
mod terrain_tests;
pub mod weapons;
pub mod world;
pub mod zombie;

use glam::{Mat4, Quat, Vec2, Vec3};
use winit::keyboard::KeyCode;

use crate::engine::camera::TacticalCamera;
use crate::engine::input::InputState;
use crate::engine::mesh::terrain_height;
use crate::engine::renderer::Renderer;
use crate::engine::font::{draw_text_centered};
use crate::engine::types::{GraphicsMode, InstanceRaw, MapId, MeshId, RenderStats, TimeOfDay};
use crate::game::blackstorm::StormDirector;
use crate::game::cinematic::{CinematicEvent, DropshipCinematic};
use crate::game::allies::{AllyManager, AllyShot};
use crate::game::effects::Effects;
use crate::game::menu::{MenuAction, PauseMenu};
use crate::game::player::Player;
use crate::game::shop::{ShopAction, ShopMenu, MEDKIT_COST, SOLDIER_COST, XP_AMOUNT, XP_COST};
use crate::game::sound::bank::Sfx;
use crate::game::sound::Soundscape;
use crate::game::world::World;
use crate::game::weapons::WeaponKind;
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
    /// Props changed since the last rendered frame.
    world_changed: bool,
    ally_shots_buf: Vec<AllyShot>,
    flame_hits_buf: Vec<BulletHit>,
    screen_w: f32,
    screen_h: f32,
    pub cinematic: DropshipCinematic,
    /// OPERATION BLACKSTORM opening, storm ceiling and lightning.
    pub storm: StormDirector,
    pub sound: Soundscape,
    /// Debug console: player ignores incoming damage.
    pub god_mode: bool,
    /// Sandbox captures without HUD.
    pub hide_hud: bool,
    pending_skip: bool,
    // RTS squad control state
    prev_left_down: bool,
    prev_right_down: bool,
    select_drag_start: Option<Vec2>,
    right_press_pos: Vec2,
    order_marker: Vec3,
    order_marker_timer: f32,
}

/// Pixels the mouse may travel and still count as a click (vs. a drag).
const CLICK_SLOP_PX: f32 = 6.0;

impl Game {
    pub fn new(width: f32, height: f32) -> Self {
        let aspect = (width / height.max(1.0)).max(0.1);
        let zombies = ZombieManager::new();
        let last_wave = zombies.wave;
        Self {
            world: World::generate(MapId::EarthOutpost),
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
            world_changed: false,
            last_wave,
            ally_shots_buf: Vec::with_capacity(16),
            flame_hits_buf: Vec::with_capacity(32),
            screen_w: width.max(1.0),
            screen_h: height.max(1.0),
            cinematic: DropshipCinematic::new(),
            storm: StormDirector::new(),
            sound: Soundscape::new(),
            god_mode: false,
            hide_hud: false,
            pending_skip: false,
            prev_left_down: false,
            prev_right_down: false,
            select_drag_start: None,
            right_press_pos: Vec2::ZERO,
            order_marker: Vec3::ZERO,
            order_marker_timer: 0.0,
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.screen_w = width.max(1) as f32;
        self.screen_h = height.max(1) as f32;
        self.camera.resize(width, height);
    }

    /// Requests the active cinematic to jump to its end on the next update.
    pub fn skip_cinematic(&mut self) {
        self.pending_skip = self.cinematic_active();
    }

    /// Any scripted sequence (dropship insertion or Operation Blackstorm) is playing.
    pub fn cinematic_active(&self) -> bool {
        self.cinematic.active || self.storm.active
    }

    pub fn map_id(&self) -> MapId {
        self.world.map_id
    }

    /// Rebuilds the battlefield for `map` and (on LV-426) plays the dropship insertion.
    pub fn switch_map(&mut self, map: MapId) {
        crate::engine::mesh::set_ground_profile(match map {
            MapId::NeonCity => crate::engine::mesh::GroundProfile::City,
            _ => crate::engine::mesh::GroundProfile::Rolling,
        });
        if map == MapId::NeonCity {
            // The square is built for the night: neon, sirens and lit windows.
            self.menu.time_of_day = TimeOfDay::Night;
        }
        self.world = World::generate(map);
        self.zombies.set_map(map);
        self.menu.map_id = map;
        self.restart();
        if map == MapId::AlienHive {
            // Fresh insertion: replace the instant deploy with the full cinematic.
            self.allies.reset();
            self.player.position = DropshipCinematic::ramp_foot() + Vec2::new(0.0, 1.5);
            self.cinematic.start();
        }
        if map == MapId::Blackstorm {
            self.storm.start();
        }
    }

    /// Places the player and a 4-marine squad on the ramp, marching into a firing arc.
    fn deploy_marines(&mut self) {
        let foot = DropshipCinematic::ramp_foot();
        self.player.position = foot + Vec2::new(0.0, 1.5);
        self.player.yaw = 0.0;
        let first = self.allies.allies.len();
        self.allies.spawn_marine_squad(foot, &self.world);
        for (k, ally) in self.allies.allies[first..].iter_mut().enumerate() {
            let goal = ally.pos;
            ally.order_pos = Some(goal);
            // Start in a column on the ramp so they visibly walk out of the bay.
            ally.pos = foot + Vec2::new(if k % 2 == 0 { -0.6 } else { 0.6 }, -0.4 - k as f32 * 0.5);
        }
    }

    pub fn restart(&mut self) {
        self.world_changed = true;
        self.player.reset();
        self.allies.reset();
        self.zombies.reset();
        self.effects.reset();
        self.effects.acid_blood = self.world.map_id == MapId::AlienHive;
        self.cinematic.settle();
        self.storm.settle(self.world.map_id == MapId::Blackstorm);
        self.camera.cinematic = None;
        self.select_drag_start = None;
        self.order_marker_timer = 0.0;
        if self.world.map_id == MapId::AlienHive {
            self.deploy_marines();
            for ally in &mut self.allies.allies {
                ally.order_pos = None;
            }
        }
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
            ZombieKind::Warrior => (32, 26),
            ZombieKind::Brute => (65, 55),
            ZombieKind::Raptor => (28, 22),
            ZombieKind::Squid => (60, 48),
            ZombieKind::Rex => (140, 110),
            ZombieKind::Android => (18, 14),
            ZombieKind::Juggernaut => (70, 55),
            ZombieKind::Sentinel => (30, 24),
            ZombieKind::Walker => (260, 200),
        }
    }

    pub fn update(&mut self, raw_dt: f32, screen_w: f32, screen_h: f32) {
        self.step(raw_dt, screen_w, screen_h);
        self.update_sound(raw_dt.clamp(0.0, 0.05));
    }

    /// Opens the sound device. Without this call the game is silent.
    pub fn start_sound(&mut self) {
        self.sound.audio.start(sound::bank::build);
    }

    fn step(&mut self, raw_dt: f32, screen_w: f32, screen_h: f32) {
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
            let before = (self.menu.selected, self.menu.volume, self.menu.muted);
            let action = self.menu.update(&self.input, self.screen_w, self.screen_h);
            if before != (self.menu.selected, self.menu.volume, self.menu.muted) || action != MenuAction::None {
                self.sound.click();
            }
            match action {
                MenuAction::Resume => {
                    self.menu.open = false;
                }
                MenuAction::Restart => {
                    self.restart();
                    self.menu.open = false;
                }
                MenuAction::ChangeMap(map) => {
                    self.switch_map(map);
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

        // Operation Blackstorm opening (SPACE / ENTER skips)
        if self.storm.active {
            let skip = self.input.is_key_just_pressed(KeyCode::Space)
                || self.input.is_key_just_pressed(KeyCode::Enter)
                || std::mem::take(&mut self.pending_skip);
            self.elapsed += dt;
            if self.storm.update(dt, skip, self.player.position, &mut self.camera) {
                self.camera.target = self.player.world_pos() + Vec3::new(0.0, 0.9, 0.0);
            }
            self.effects.update(dt);
            self.camera.update(dt);
            self.input.end_frame();
            return;
        }

        // Dropship insertion cinematic (SPACE / ENTER skips)
        if self.cinematic.active {
            let skip = self.input.is_key_just_pressed(KeyCode::Space)
                || self.input.is_key_just_pressed(KeyCode::Enter)
                || std::mem::take(&mut self.pending_skip);
            self.elapsed += dt;
            match self
                .cinematic
                .update(dt, skip, &mut self.camera, &mut self.effects)
            {
                CinematicEvent::Deploy => self.deploy_marines(),
                CinematicEvent::Finished => {
                    if self.allies.count() == 0 {
                        self.deploy_marines();
                    }
                    for ally in &mut self.allies.allies {
                        ally.order_pos = None;
                    }
                    self.camera.target = self.player.world_pos() + Vec3::new(0.0, 0.9, 0.0);
                }
                CinematicEvent::None => {}
            }
            self.allies.update(
                dt,
                self.player.position,
                &self.world,
                &self.zombies,
                &mut self.ally_shots_buf,
            );
            self.effects.update(dt);
            self.camera.update(dt);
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

        // RTS squad control (selection + move orders). Suppresses firing while selecting.
        let rts_consumed_fire = self.update_rts(dt);
        let saved_left = (self.input.left_down, self.input.left_just_pressed);
        if rts_consumed_fire {
            self.input.left_down = false;
            self.input.left_just_pressed = false;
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
        self.input.left_down = saved_left.0;
        self.input.left_just_pressed = saved_left.1;

        if !was_dashing && self.player.dash_timer > 0.0 {
            self.effects
                .spawn_dash_dust(self.player.position, self.player.dash_dir);
            self.sound.play(Sfx::Dash, self.player.world_pos());
        }

        // Resolve player shot (Flamethrower cone OR ballistic raycast)
        if let Some(shot) = shot {
            self.muzzle_light_timer = if shot.is_flame { 0.14 } else { 0.085 };
            self.camera.add_shake(shot.shake, 0.07);
            self.sound.gunshot(self.player.inventory.active, shot.muzzle_world);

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
                    self.effects.spawn_hit(hit_world, shot.dir_xz, hit.killed, hit.kind.is_machine());
                    self.sound.hit(hit_world, hit.kind, hit.killed, self.world.map_id, true);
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
                    self.effects.spawn_hit(hit_world, shot.dir_xz, hit.killed, hit.kind.is_machine());
                    self.sound.hit(hit_world, hit.kind, hit.killed, self.world.map_id, false);
                    self.effects.trigger_hit_marker(hit.killed);

                    if hit.killed {
                        let (g, xp) = Self::kill_reward(hit.kind);
                        self.player.add_reward(g, xp);
                        let shake = if hit.kind.is_heavy() {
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
                    self.sound.play(Sfx::HitWall, hit_world);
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
            self.sound.gunshot(WeaponKind::AssaultRifle, ashot.muzzle_world);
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
                self.effects.spawn_hit(hit_world, ashot.dir_xz, hit.killed, hit.kind.is_machine());
                self.sound.hit(hit_world, hit.kind, hit.killed, self.world.map_id, false);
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
        if dmg_taken > 0.0 && !self.god_mode {
            let died = self.player.take_damage(dmg_taken);
            self.effects
                .trigger_damage((dmg_taken / 28.0).clamp(0.28, 0.95));
            self.sound.play(Sfx::Hurt, self.player.eye_world_pos());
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
        self.storm.on_wave(self.zombies.wave);
        self.storm.update(dt, false, self.player.position, &mut self.camera);

        // Particles & tracers physics
        self.effects.update(dt);

        // Sync camera position
        let follow_pos = self.player.world_pos() + Vec3::new(0.0, 0.9, 0.0);
        self.camera.follow_target(follow_pos, dt);
        self.camera.set_fps_eye(self.player.eye_world_pos());
        self.camera.update(dt);

        self.input.end_frame();
    }

    pub fn render(&mut self, renderer: &mut Renderer) -> RenderStats {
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

        if std::mem::take(&mut self.world_changed) {
            renderer.invalidate_static_shadows();
        }
        renderer.storm = self.storm.storm;
        renderer.lightning = self.storm.flash;
        renderer.begin_frame(
            eye,
            target,
            vp,
            frustum,
            self.menu.graphics_mode,
            self.menu.time_of_day,
            self.world.map_id,
            self.elapsed,
            flash_pos,
            flash_dir,
            muzzle_intensity,
        );
        self.world.render(renderer, self.elapsed);
        if self.world.map_id == MapId::AlienHive {
            self.cinematic.render(renderer);
        }
        self.storm.render(renderer);
        self.zombies.render(renderer);
        self.allies.render(renderer);
        if self.cinematic.marines_visible() {
            self.player.render(renderer, &self.camera);
        }
        self.effects.render(renderer);
        self.render_order_marker(renderer);
        if !self.hide_hud {
            self.effects.submit_hud(
                renderer,
                &self.camera,
                &self.player,
                &self.zombies,
                &self.allies,
                self.input.mouse_pos,
                self.screen_w,
                self.screen_h,
                self.menu.open || self.shop.open || self.cinematic_active(),
            );
            self.render_rts_hud(renderer);
        }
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

    /// Projects the mouse cursor (or FPS crosshair) onto the terrain.
    fn pick_ground(&self) -> Option<Vec2> {
        let ray = if self.camera.is_fps() {
            crate::engine::math::Ray {
                origin: self.camera.eye_position(),
                dir: self.camera.fps_forward(),
            }
        } else {
            self.camera.screen_to_ray(
                self.input.mouse_pos.x,
                self.input.mouse_pos.y,
                self.screen_w,
                self.screen_h,
            )
        };
        // Two refinement steps against the analytic height field.
        let mut p = ray.intersect_ground_y(0.0)?;
        for _ in 0..2 {
            p = ray.intersect_ground_y(terrain_height(p.x, p.z))?;
        }
        Some(Vec2::new(p.x, p.z))
    }

    /// RTS controls:
    /// - CTRL + LMB click / drag: select soldier / box-select (SHIFT adds)
    /// - RMB click: move selected soldiers there (RMB drag still orbits the camera)
    /// - F1: select whole squad, F2: deselect, G: selected regroup on the player
    /// Returns `true` when the left mouse button is being used for selection.
    fn update_rts(&mut self, dt: f32) -> bool {
        self.order_marker_timer = (self.order_marker_timer - dt).max(0.0);
        let left = self.input.left_down;
        let right = self.input.right_down;
        let mouse = self.input.mouse_pos;
        let ctrl = self.input.is_key_down(KeyCode::ControlLeft)
            || self.input.is_key_down(KeyCode::ControlRight);
        let shift = self.input.is_key_down(KeyCode::ShiftLeft)
            || self.input.is_key_down(KeyCode::ShiftRight);

        if self.input.is_key_just_pressed(KeyCode::F1) {
            self.allies.select_all();
        }
        if self.input.is_key_just_pressed(KeyCode::F2) {
            self.allies.deselect_all();
        }
        if self.input.is_key_just_pressed(KeyCode::KeyG) {
            self.allies.command_follow_selected();
        }

        let mut consumed = false;
        if !self.camera.is_fps() {
            if left && !self.prev_left_down && ctrl {
                self.select_drag_start = Some(mouse);
            }
            if let Some(start) = self.select_drag_start {
                consumed = true;
                if !left {
                    if (mouse - start).length() < CLICK_SLOP_PX {
                        if let Some(g) = self.pick_ground() {
                            if !self.allies.select_near_world(g, 1.6, shift) && !shift {
                                self.allies.deselect_all();
                            }
                        }
                    } else {
                        let inv = Vec2::new(1.0 / self.screen_w, 1.0 / self.screen_h);
                        self.allies
                            .select_in_screen_rect(start * inv, mouse * inv, &self.camera, shift);
                    }
                    self.select_drag_start = None;
                }
            }
        }

        if right && !self.prev_right_down {
            self.right_press_pos = mouse;
        }
        let right_released = !right && self.prev_right_down;
        let is_click = self.camera.is_fps() || (mouse - self.right_press_pos).length() < CLICK_SLOP_PX;
        if right_released && is_click && self.allies.selected_count() > 0 {
            if let Some(g) = self.pick_ground() {
                let g = self.world.resolve_circle(g, 0.5);
                self.allies.command_move_selected(g);
                self.order_marker = Vec3::new(g.x, terrain_height(g.x, g.y), g.y);
                self.order_marker_timer = 1.0;
            }
        }

        self.prev_left_down = left;
        self.prev_right_down = right;
        consumed
    }

    fn render_order_marker(&self, renderer: &mut Renderer) {
        if self.order_marker_timer <= 0.0 {
            return;
        }
        let k = self.order_marker_timer;
        let r = 0.6 + (1.0 - k) * 0.9;
        let m = Mat4::from_scale_rotation_translation(
            Vec3::new(r, 0.03, r),
            Quat::IDENTITY,
            self.order_marker + Vec3::Y * 0.05,
        );
        renderer.submit(
            MeshId::Cylinder,
            InstanceRaw::new(m, [0.2, 1.2, 0.35, 1.0 + 1.2 * k]),
            self.order_marker,
            r + 0.5,
        );
    }

    fn render_rts_hud(&self, renderer: &mut Renderer) {
        // Cinematic letterbox + caption
        let lb = self.cinematic.letterbox();
        if lb > 0.0 {
            let h = 0.11 * lb;
            renderer.submit_hud_rect(0.0, 0.0, 1.0, h, [0.0, 0.0, 0.0, 1.0]);
            renderer.submit_hud_rect(0.0, 1.0 - h, 1.0, h, [0.0, 0.0, 0.0, 1.0]);
            let a = lb.min(1.0);
            draw_text_centered(renderer, "LV-426  -  COLONIAL MARINES INSERTION", 0.5, 1.0 - h + 0.03, 0.0105, 0.026, [0.62, 0.95, 0.70, a]);
            draw_text_centered(renderer, "SPACE / ENTER: SKIP", 0.5, 0.035, 0.0068, 0.017, [0.70, 0.72, 0.66, 0.8 * a]);
            return;
        }
        let lb = self.storm.letterbox();
        if lb > 0.0 {
            let h = 0.11 * lb;
            renderer.submit_hud_rect(0.0, 0.0, 1.0, h, [0.0, 0.0, 0.0, 1.0]);
            renderer.submit_hud_rect(0.0, 1.0 - h, 1.0, h, [0.0, 0.0, 0.0, 1.0]);
            let a = lb.min(1.0);
            draw_text_centered(renderer, self.storm.caption(), 0.5, 1.0 - h + 0.03, 0.0105, 0.026, [0.95, 0.42, 0.30, a]);
            draw_text_centered(renderer, "SPACE / ENTER: SKIP", 0.5, 0.035, 0.0068, 0.017, [0.70, 0.72, 0.66, 0.8 * a]);
            return;
        }
        if self.menu.open || self.shop.open {
            return;
        }
        if let Some((text, a)) = self.storm.banner() {
            draw_text_centered(renderer, "THE MACHINES ADAPT", 0.5, 0.16, 0.0075, 0.019, [0.90, 0.88, 0.84, 0.85 * a]);
            draw_text_centered(renderer, text, 0.5, 0.20, 0.012, 0.03, [1.0, 0.30, 0.18, a]);
        }

        // Box selection rectangle
        if let Some(start) = self.select_drag_start {
            let inv = Vec2::new(1.0 / self.screen_w, 1.0 / self.screen_h);
            let a = start * inv;
            let b = self.input.mouse_pos * inv;
            let lo = a.min(b);
            let size = (a.max(b) - lo).max(Vec2::splat(0.001));
            let c = [0.30, 1.0, 0.45, 0.9];
            let t = 0.002;
            renderer.submit_hud_rect(lo.x, lo.y, size.x, size.y, [0.2, 0.9, 0.35, 0.12]);
            renderer.submit_hud_rect(lo.x, lo.y, size.x, t * 1.6, c);
            renderer.submit_hud_rect(lo.x, lo.y + size.y - t * 1.6, size.x, t * 1.6, c);
            renderer.submit_hud_rect(lo.x, lo.y, t, size.y, c);
            renderer.submit_hud_rect(lo.x + size.x - t, lo.y, t, size.y, c);
        }

        if self.allies.count() > 0 {
            draw_text_centered(
                renderer,
                "CTRL+DRAG SELECT   RMB MOVE   F1 ALL   F2 NONE   G REGROUP",
                0.5,
                0.928,
                0.0062,
                0.016,
                [0.62, 0.86, 0.66, 0.85],
            );
        }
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
