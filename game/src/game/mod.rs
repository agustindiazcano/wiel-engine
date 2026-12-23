pub mod allies;
pub mod arrival;
pub mod assault;
pub mod ballistics;
pub mod blackstorm;
pub mod cinematic;
pub mod civilians;
pub mod console;
pub mod content;
pub mod drones;
pub mod effects;
pub mod flak;
pub mod hud;
pub mod ids;
pub mod insertion;
pub mod jets;
pub mod lighting;
pub mod menu;
pub mod models;
pub mod nav;
pub mod ordnance;
pub mod player;
pub mod shop;
pub mod soldier;
pub mod sound;
#[cfg(test)]
mod terrain_tests;
pub mod sea_route;
pub mod track;
pub mod vehicles;
pub mod weapons;
pub mod world;
pub mod zombie;

use glam::{Mat4, Quat, Vec2, Vec3};
use winit::keyboard::KeyCode;

use toaster_engine::camera::TacticalCamera;
use toaster_engine::input::InputState;
use crate::game::models::{raycast_ground, terrain_height};
use toaster_engine::renderer::Renderer;
use toaster_engine::font::{draw_text_centered};
use toaster_engine::types::{GraphicsMode, InstanceRaw, RenderStats, TimeOfDay};
use crate::game::ids::{MapId, MeshId};
use crate::game::blackstorm::StormDirector;
use crate::game::arrival::Arrival;
use crate::game::assault::Assault;
use crate::game::cinematic::{CinematicEvent, DropshipCinematic};
use crate::game::civilians::{Civilians, Incident, Outbreak, Stage};
use crate::game::ballistics::Zone;
use crate::game::allies::{AllyManager, AllyShot, Leader};
use crate::game::drones::{DroneKind, Drones, BLAST_DAMAGE, BLAST_RADIUS};
use crate::game::effects::Effects;
use crate::game::flak::Flak;
use crate::game::insertion::Insertion;
use crate::game::jets::Jets;
use crate::game::ordnance::Ordnance;
use crate::game::menu::{MenuAction, PauseMenu};
use crate::game::nav::Nav;
use crate::game::player::{Drive, Player};
use crate::game::shop::{ShopAction, ShopMenu, MEDKIT_COST, XP_AMOUNT, XP_COST};
use crate::game::sound::bank::Sfx;
use crate::game::sound::Soundscape;
use crate::game::vehicles::{Controls, Vehicles};
use crate::game::weapons::WeaponKind;
use crate::game::world::{fortress, refinery, Surface, World};

use crate::game::zombie::{Bite, BulletHit, Prey, ZombieKind, ZombieManager};

/// Who each entry of the prey list is.
#[derive(Copy, Clone, Debug)]
enum Victim {
    Player,
    Ally(usize),
    Civilian(usize),
}

pub struct Game {
    pub world: World,
    pub player: Player,
    pub allies: AllyManager,
    pub drones: Drones,
    pub civilians: Civilians,
    pub outbreak: Outbreak,
    nav: Nav,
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
    prey: Vec<Prey>,
    victims: Vec<Victim>,
    bites: Vec<Bite>,
    /// Hostiles and friends relative to the player, for the compass and the motion tracker.
    contacts: Vec<(Vec2, bool)>,
    friends: Vec<Vec2>,
    screen_w: f32,
    screen_h: f32,
    pub cinematic: DropshipCinematic,
    /// Helicopters that bring the squad to the maps on Earth.
    pub insertion: Insertion,
    pub jets: Jets,
    pub ordnance: Ordnance,
    pub flak: Flak,
    pub assault: Assault,
    /// Aircraft that the anti-aircraft guns see.
    air_targets: Vec<Vec3>,
    pub vehicles: Vehicles,
    /// Opening of LV-2, from the mothership to the refinery.
    pub arrival: Arrival,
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
    /// The player's own soldier in the command view.
    player_selected: bool,
    player_order: Option<Vec2>,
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
        let world = World::generate(MapId::EarthOutpost);
        Self {
            nav: Nav::new(&world),
            world,
            player: Player::new(),
            allies: AllyManager::new(),
            drones: Drones::default(),
            civilians: Civilians::default(),
            outbreak: Outbreak::new(),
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
            prey: Vec::with_capacity(64),
            victims: Vec::with_capacity(64),
            bites: Vec::with_capacity(64),
            contacts: Vec::with_capacity(512),
            friends: Vec::with_capacity(64),
            screen_w: width.max(1.0),
            screen_h: height.max(1.0),
            cinematic: DropshipCinematic::new(),
            insertion: Insertion::new(),
            vehicles: Vehicles::default(),
            jets: Jets::default(),
            ordnance: Ordnance::default(),
            flak: Flak::default(),
            air_targets: Vec::with_capacity(8),
            arrival: Arrival::new(),
            assault: Assault::new(),
            storm: StormDirector::new(),
            sound: Soundscape::new(),
            god_mode: false,
            hide_hud: false,
            pending_skip: false,
            prev_left_down: false,
            prev_right_down: false,
            select_drag_start: None,
            player_selected: false,
            player_order: None,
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

    pub fn screen_size(&self) -> Vec2 {
        Vec2::new(self.screen_w, self.screen_h)
    }

    /// Requests the active cinematic to jump to its end on the next update.
    pub fn skip_cinematic(&mut self) {
        self.pending_skip = self.cinematic_active();
    }

    /// Any scripted sequence (dropship insertion or Operation Blackstorm) is playing.
    pub fn cinematic_active(&self) -> bool {
        self.cinematic.active || self.storm.active || self.arrival.active || self.insertion.active || self.assault.active
    }

    pub fn map_id(&self) -> MapId {
        self.world.map_id
    }

    /// Rebuilds the battlefield for `map` and (on LV-426) plays the dropship insertion.
    pub fn switch_map(&mut self, map: MapId) {
        crate::game::models::set_ground_profile(match map {
            MapId::NeonCity => crate::game::models::GroundProfile::City,
            MapId::Refinery => crate::game::models::GroundProfile::Refinery,
            MapId::Carrier => crate::game::models::GroundProfile::Carrier,
            MapId::Antarctica => crate::game::models::GroundProfile::Antarctica,
            MapId::Jungle => crate::game::models::GroundProfile::Jungle,
            MapId::Fortress => crate::game::models::GroundProfile::Fortress,
            _ => crate::game::models::GroundProfile::Rolling,
        });
        let nocturnal = |m: MapId| matches!(m, MapId::NeonCity | MapId::Fortress);
        if nocturnal(map) {
            // Built for the night: neon and sirens, or tracers and fires.
            self.menu.time_of_day = TimeOfDay::Night;
        } else if nocturnal(self.world.map_id) {
            // That night belongs to those maps, not to the next one.
            self.menu.time_of_day = TimeOfDay::Day;
        }
        self.world = World::generate(map);
        self.nav.rebuild(&self.world);
        self.zombies.set_map(&self.world);
        self.camera.reach = self.world.arena_half_size + 2.0;
        self.camera.far = if matches!(map, MapId::Carrier | MapId::Fortress) { 1400.0 } else { 220.0 };
        self.camera.command_reach = match map {
            MapId::Carrier => 170.0,
            MapId::Fortress => 110.0,
            _ => 62.0,
        };
        self.menu.map_id = map;
        self.restart();
        if map == MapId::AlienHive {
            // Fresh insertion: replace the instant deploy with the full cinematic.
            self.allies.reset();
            self.player.position = DropshipCinematic::ramp_foot() + Vec2::new(0.0, 1.5);
            self.cinematic.start();
        }
        if Insertion::serves(map) {
            self.allies.reset();
            self.insertion.start(map);
        }
        if map == MapId::Blackstorm {
            self.storm.start();
        }
        if map == MapId::Refinery {
            self.allies.reset();
            self.drones.reset();
            self.arrival.start();
        }
        if map == MapId::Fortress {
            self.allies.reset();
            self.flak.reset(map);
            self.assault.start();
        }
    }

    /// Places the player and a 4-marine squad on the ramp, marching into a firing arc.
    fn deploy_marines(&mut self) {
        let lv2 = self.world.map_id == MapId::Refinery;
        let foot = if lv2 { refinery::RAMP } else { DropshipCinematic::ramp_foot() };
        self.player.position = foot + Vec2::new(0.0, 1.5);
        self.player.yaw = 0.0;
        let first = self.allies.allies.len();
        if lv2 {
            self.allies.spawn_platoon(foot);
            self.spawn_drone(DroneKind::Gun);
        } else {
            self.allies.spawn_marine_squad(foot, &self.world);
        }
        for (k, ally) in self.allies.allies[first..].iter_mut().enumerate() {
            let goal = ally.pos;
            ally.order(goal, goal);
            // Start in a column on the ramp so they visibly walk out of the bay.
            ally.pos = foot + Vec2::new(if k % 2 == 0 { -0.6 } else { 0.6 }, -0.4 - k as f32 * 0.5);
        }
    }

    fn land_on_beach(&mut self) {
        self.player.position = fortress::BEACH;
        self.player.yaw = 0.0;
        self.allies.spawn_platoon(fortress::BEACH);
    }

    /// The squad jumps out of the helicopters and spreads around them.
    fn deploy_from_helicopters(&mut self) {
        let map = self.world.map_id;
        let turn = |v: Vec2| {
            let r = Quat::from_rotation_y(Insertion::yaw(map)) * Vec3::new(v.x, 0.0, v.y);
            Vec2::new(r.x, r.z)
        };
        let pads = Insertion::pads(map);
        for (s, &pad) in pads.iter().enumerate() {
            for k in 0..insertion::LOAD {
                let side = if k % 2 == 0 { -1.0 } else { 1.0 };
                let row = (k / 2) as f32;
                let door = pad + turn(Vec2::new(side * (2.1 + 0.25 * row), 1.0 - row * 0.8));
                let post = pad + turn(Vec2::new(side * (7.0 + 0.8 * (row - 1.5).abs()), 5.0 - row * 3.2));
                let face = turn(Vec2::new(side, 0.0));
                self.allies.enlist(s * insertion::LOAD + k, door, face.x.atan2(face.y));
                if let Some(a) = self.allies.allies.last_mut() {
                    a.order(post, post);
                }
            }
        }
        self.player.position = pads[0] + turn(Vec2::new(-3.0, 3.4));
        self.player.yaw = Insertion::yaw(map);
    }

    /// Restart of the pause menu: on the fortress island it plays the assault again. After a death,
    /// `restart` goes straight back to the battle.
    pub fn restart_mission(&mut self) {
        if self.world.map_id == MapId::Fortress {
            self.switch_map(MapId::Fortress);
        } else {
            self.restart();
        }
    }

    pub fn restart(&mut self) {
        self.world_changed = true;
        self.player.reset();
        self.allies.reset();
        self.drones.reset();
        self.vehicles.reset(self.world.map_id, &mut self.allies);
        self.jets.reset(self.world.map_id);
        self.ordnance.clear();
        self.flak.reset(self.world.map_id);
        self.zombies.reset();
        self.effects.reset();
        self.effects.acid_blood = self.world.map_id == MapId::AlienHive;
        self.civilians.list.clear();
        self.outbreak = Outbreak::new();
        self.cinematic.settle();
        self.insertion.settle();
        self.arrival.settle();
        let fortress = self.world.map_id == MapId::Fortress;
        self.assault.settle(fortress);
        if fortress {
            Assault::ruined().for_each(|k| self.flak.destroy(k));
        }
        self.storm.settle(self.world.map_id == MapId::Blackstorm);
        self.camera.cinematic = None;
        self.select_drag_start = None;
        self.player_order = None;
        self.order_marker_timer = 0.0;
        if Insertion::serves(self.world.map_id) {
            self.deploy_from_helicopters();
        }
        if matches!(self.world.map_id, MapId::AlienHive | MapId::Refinery) {
            self.deploy_marines();
        }
        if self.world.map_id == MapId::Carrier {
            // Nobody attacks: the squad waits between the aircraft.
            self.zombies.hold = true;
            self.player.position = Vec2::new(12.0, 30.0);
            self.player.yaw = -0.5;
            self.allies.spawn_platoon(Vec2::new(14.0, 31.0));
            for k in 0..8 {
                self.allies.enlist(k, Vec2::new(6.5 + (k % 4) as f32 * 1.5, -29.0 - (k / 4) as f32 * 1.6), 0.0);
            }
        }
        if self.world.map_id == MapId::Fortress {
            self.land_on_beach();
        }
        if !self.allies.allies.is_empty() {
            for ally in &mut self.allies.allies {
                ally.order_pos = None;
            }
        }
        if self.world.map_id == MapId::Refinery {
            self.world.set_breached(false);
            self.zombies.hold = true;
            self.civilians.spawn(&self.nav);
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
            ZombieKind::Soldier => (20, 16),
        }
    }

    pub fn update(&mut self, raw_dt: f32, screen_w: f32, screen_h: f32) {
        self.step(raw_dt, screen_w, screen_h);
        self.collect_contacts();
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
                    self.restart_mission();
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
                ShopAction::Hire(role) => {
                    if self.player.gold >= role.cost() {
                        self.player.gold -= role.cost();
                        self.allies.spawn_near(role, self.player.position, &self.world);
                    }
                }
                ShopAction::BuyDrone(kind) => {
                    if self.player.gold >= shop::drone_cost(kind) && self.drones.spawn(kind, self.player.world_pos()) {
                        self.player.gold -= shop::drone_cost(kind);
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

        // Assault on the island (SPACE / ENTER skips)
        if self.assault.active {
            let skip = self.input.is_key_just_pressed(KeyCode::Space)
                || self.input.is_key_just_pressed(KeyCode::Enter)
                || std::mem::take(&mut self.pending_skip);
            self.elapsed += dt;
            let event = self.update_assault(dt, skip);
            if event == CinematicEvent::Finished {
                self.land_on_beach();
                self.camera.target = self.player.world_pos() + Vec3::new(0.0, 0.9, 0.0);
            }
            self.effects.update(dt);
            self.camera.update(dt);
            self.input.end_frame();
            return;
        }

        // Dropship insertion cinematic (SPACE / ENTER skips)
        if self.cinematic.active || self.arrival.active || self.insertion.active {
            let skip = self.input.is_key_just_pressed(KeyCode::Space)
                || self.input.is_key_just_pressed(KeyCode::Enter)
                || std::mem::take(&mut self.pending_skip);
            self.elapsed += dt;
            let event = if self.arrival.active {
                self.civilians.update(dt, &self.world, &mut self.nav, self.player.position);
                self.arrival.update(dt, skip, &mut self.camera, &mut self.effects)
            } else if self.insertion.active {
                self.insertion.update(dt, skip, &mut self.camera, &mut self.effects)
            } else {
                self.cinematic.update(dt, skip, &mut self.camera, &mut self.effects)
            };
            let by_air = Insertion::serves(self.world.map_id);
            match event {
                CinematicEvent::Deploy if by_air => self.deploy_from_helicopters(),
                CinematicEvent::Deploy => self.deploy_marines(),
                CinematicEvent::Finished => {
                    if self.allies.count() == 0 {
                        if by_air { self.deploy_from_helicopters() } else { self.deploy_marines() }
                    }
                    for ally in &mut self.allies.allies {
                        ally.order_pos = None;
                    }
                    self.camera.target = self.player.world_pos() + Vec3::new(0.0, 0.9, 0.0);
                }
                CinematicEvent::None => {}
            }
            let leader = self.leader();
            self.allies.update(dt, leader, &self.world, &self.zombies, &mut self.nav, &mut self.ally_shots_buf);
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

        // V enters and leaves the command view
        if self.input.is_key_just_pressed(KeyCode::KeyV) {
            self.toggle_command();
        }

        self.insertion.update(dt, false, &mut self.camera, &mut self.effects);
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
            let driving = self.vehicles.driving.is_some();
            if self.input.is_key_down(KeyCode::KeyQ) && !driving {
                dyaw += 2.1 * dt;
            }
            if self.input.is_key_down(KeyCode::KeyE) && !driving {
                dyaw -= 2.1 * dt;
            }
            let mut dpitch = 0.0_f32;
            let command = self.camera.is_command();
            if command {
                self.pan_command_view(dt);
            }
            if if command { self.input.middle_down } else { self.input.right_down } {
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

        self.update_vehicles(dt);
        if self.jets.any() {
            if self.input.is_key_just_pressed(KeyCode::KeyJ) {
                self.jets.toggle();
                self.sound.click();
            }
            self.jets.update(dt, &mut self.effects);
            self.player.position = self.assault.push_out(self.jets.push_out(self.player.position, self.player.radius), self.player.radius);
        }
        let was_dashing = self.player.dash_timer > 0.0;

        // Player update (movement, aiming, weapons, firing)
        let drive = self.camera.is_command().then(|| self.drive_player());
        let aim = if self.camera.is_fps() || drive.is_some() { None } else { self.cursor_aim() };
        let shot = if self.vehicles.driving.is_some() { None } else { self.player.update(dt, &self.input, &self.camera, &self.world, aim, drive) };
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
            if self.camera.is_fps() {
                self.camera.kick(shot.kick.x, shot.kick.y);
            }
            let weapon = self.player.inventory.active;
            self.sound.gunshot(weapon, shot.muzzle);

            if shot.is_flame {
                self.effects.spawn_flame_jet(shot.muzzle, shot.dir);
                let dir_xz = Vec2::new(shot.dir.x, shot.dir.z).normalize_or(Vec2::Y);
                let start = Vec2::new(shot.muzzle.x, shot.muzzle.z);
                self.zombies.damage_in_cone(start, dir_xz, shot.range, 0.82, shot.damage, &mut self.flame_hits_buf);
                let mut any_kill = false;
                for i in 0..self.flame_hits_buf.len() {
                    let hit = self.flame_hits_buf[i];
                    self.effects.acid_blood = hit.kind.is_xeno(self.world.map_id);
                    self.effects.spawn_hit(hit.pos, dir_xz, hit.killed, hit.kind.is_machine());
                    self.sound.hit(hit.pos, hit.kind, hit.killed, self.world.map_id, true);
                    if hit.killed {
                        any_kill = true;
                        let (g, xp) = Self::kill_reward(hit.kind);
                        self.player.add_reward(g, xp);
                    }
                }
                if !self.flame_hits_buf.is_empty() {
                    self.effects.trigger_hit_marker(any_kill, false);
                }
            } else if let Some(hit) = self.fire_bullet(shot.muzzle, shot.origin, shot.dir, shot.range, shot.damage) {
                self.effects.trigger_hit_marker(hit.killed, hit.zone == Zone::Head);
                if hit.killed {
                    let shake = if hit.kind.is_heavy() { 0.42 } else { 0.16 };
                    self.camera.add_shake(shake, 0.14);
                }
            }
        }

        // Allied squad AI & gunfire
        let leader = self.leader();
        let healed = self.allies.update(dt, leader, &self.world, &self.zombies, &mut self.nav, &mut self.ally_shots_buf);
        if self.player.alive {
            self.player.hp = (self.player.hp + healed).min(self.player.max_hp);
        }
        self.drones.update(dt, self.player.world_pos(), self.player.yaw, &self.zombies, &self.world, &mut self.nav, &mut self.ally_shots_buf, &mut self.effects);
        self.assault.support(dt, &self.zombies, &self.world, &mut self.ally_shots_buf);
        for i in 0..self.drones.launched.len() {
            self.sound.play(Sfx::Dash, self.drones.launched[i]);
        }
        for i in 0..self.drones.blasts.len() {
            self.explode(self.drones.blasts[i]);
        }
        for i in 0..self.ally_shots_buf.len() {
            let s = self.ally_shots_buf[i];
            self.sound.gunshot(s.weapon, s.muzzle);
            self.fire_bullet(s.muzzle, s.muzzle, s.dir, s.range, s.damage);
        }

        if self.world.map_id == MapId::Refinery {
            self.update_outbreak(dt);
        }

        // Zombie AI, crowd separation, obstacle collisions, and melee damage
        self.list_prey();
        if self.zombies.alive_count() > 0 {
            self.nav.update_prey(dt, self.prey.iter().map(|p| p.pos));
        }
        self.zombies.update(dt, self.player.position, &self.prey, &self.world, &self.nav, &mut self.bites);
        for i in 0..self.zombies.shots.len() {
            let s = self.zombies.shots[i];
            self.effects.spawn_enemy_tracer(s.muzzle, s.end);
            self.effects.spawn_muzzle_flash(s.muzzle, Vec2::new(s.end.x - s.muzzle.x, s.end.z - s.muzzle.z).normalize_or(Vec2::Y));
            self.sound.gunshot(WeaponKind::AssaultRifle, s.muzzle);
        }
        let mut dmg_taken = 0.0;
        for i in 0..self.bites.len() {
            let bite = self.bites[i];
            match self.victims[bite.prey] {
                Victim::Player => dmg_taken += bite.damage,
                Victim::Civilian(k) => {
                    let p = self.civilians.list[k].pos;
                    let at = Vec3::new(p.x, terrain_height(p.x, p.y) + 1.1, p.y);
                    let died = self.civilians.hurt(k, bite.damage);
                    self.effects.spawn_human_blood(at, Vec2::Y, died);
                    if died {
                        self.sound.play(Sfx::Hurt, at);
                    }
                }
                Victim::Ally(k) => {
                    let ally = &self.allies.allies[k];
                    let (at, back) = (Vec3::new(ally.pos.x, terrain_height(ally.pos.x, ally.pos.y) + 1.1, ally.pos.y), -ally.forward_xz());
                    if ally.is_up() {
                        let fell = self.allies.hurt(k, bite.damage);
                        self.effects.spawn_human_blood(at, back, fell);
                        if fell {
                            self.sound.play(Sfx::Hurt, at);
                        }
                    }
                }
            }
        }
        if dmg_taken > 0.0 && !self.god_mode {
            let died = self.player.take_damage(dmg_taken);
            self.effects
                .trigger_damage((dmg_taken / 28.0).clamp(0.28, 0.95));
            self.sound.play(Sfx::Hurt, self.player.eye_world_pos());
            self.camera.add_shake(if died { 0.85 } else { 0.34 }, 0.22);
            let p_world = self.player.world_pos() + Vec3::new(0.0, 1.0, 0.0);
            self.effects
                .spawn_human_blood(p_world, -self.player.forward_xz(), died);
        }

        // Wave-clear bonus
        if self.zombies.wave > self.last_wave {
            self.last_wave = self.zombies.wave;
            self.player.add_reward(100, 50);
        }
        self.storm.on_wave(self.zombies.wave);
        self.storm.update(dt, false, self.player.position, &mut self.camera);

        if self.world.map_id == MapId::Antarctica && dt > 0.0 {
            self.effects.blow_snow(if self.camera.is_command() { self.camera.target } else { self.player.world_pos() });
        }

        self.update_assault(dt, false);
        // Particles & tracers physics
        self.effects.update(dt);

        // Sync camera position
        let follow_pos = self.player.world_pos() + Vec3::new(0.0, 0.9, 0.0);
        if !self.camera.is_command() {
            self.camera.follow_target(follow_pos, dt);
        }
        self.camera.set_fps_eye(self.player.eye_world_pos());
        self.camera.sights = self.player.sights;
        self.camera.sight_fov = self.player.inventory.active_stats().sight_fov;
        self.camera.update(dt);

        self.input.end_frame();
    }

    fn collect_contacts(&mut self) {
        let at = self.player.position;
        self.contacts.clear();
        self.friends.clear();
        self.zombies.for_each_alive(|p, moving| self.contacts.push((p - at, moving)));
        self.friends.extend(self.allies.allies.iter().filter(|a| a.is_up()).map(|a| a.pos - at));
        self.friends.extend(self.civilians.list.iter().filter(|c| c.exposed()).map(|c| c.pos - at));
        self.friends.extend(self.drones.positions().map(|p| Vec2::new(p.x, p.z) - at));
    }

    pub fn render(&mut self, renderer: &mut Renderer) -> RenderStats {
        // Shadows and light follow what the opening shows, far from the player.
        let target = if let Some((_, look)) = self.camera.cinematic.filter(|_| self.arrival.active || self.assault.active) {
            look
        } else if self.camera.is_command() { self.camera.target } else { self.player.world_pos() + Vec3::new(0.0, 0.9, 0.0) };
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
        let look = lighting::look(self.menu.time_of_day, self.world.map_id, self.storm.storm, self.storm.flash, self.arrival.space(), self.assault.view());
        renderer.begin_frame(
            eye,
            target,
            vp,
            frustum,
            self.menu.graphics_mode,
            &look,
            self.elapsed,
            flash_pos,
            flash_dir,
            muzzle_intensity,
        );
        // From above, the warehouse opens like a doll's house when the view is inside it.
        self.world.roof_hidden = self.world.map_id == MapId::Refinery && self.camera.cinematic.is_none() && !self.camera.is_fps() && refinery::inside(Vec2::new(target.x, target.z));
        self.world.render(renderer, self.elapsed);
        if self.world.map_id == MapId::AlienHive {
            self.cinematic.render(renderer);
        }
        if self.world.map_id == MapId::Refinery {
            self.arrival.render(renderer);
        }
        self.insertion.render(renderer);
        self.vehicles.render(renderer);
        if !self.assault.active {
            self.jets.render(renderer);
        }
        self.assault.render(renderer);
        self.flak.render(renderer);
        self.ordnance.render(renderer, self.assault.thermal());
        self.storm.render(renderer);
        self.zombies.render(renderer);
        self.allies.render(renderer);
        self.drones.render(renderer);
        self.civilians.render(renderer);
        if !self.assault.active && self.cinematic.marines_visible() && self.arrival.marines_visible() && !self.insertion.player_hidden() && self.vehicles.driving.map_or(true, |v| !self.vehicles.list[v].kind.flies() && !self.camera.is_fps()) {
            self.player.render(renderer, &self.camera);
        }
        if self.camera.is_command() && self.player_selected && self.player.alive {
            let at = self.player.world_pos() + Vec3::Y * 0.04;
            let m = Mat4::from_scale_rotation_translation(Vec3::new(1.05, 0.04, 1.05), Quat::IDENTITY, at);
            renderer.submit(MeshId::Cylinder, InstanceRaw::new(m, [0.25, 0.75, 1.5, 1.8]), at, 1.2);
        }
        self.effects.render(renderer);
        self.render_order_marker(renderer);
        if !self.hide_hud {
            if !self.arrival.active && !self.assault.active {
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
            }
            if !(self.menu.open || self.shop.open || self.cinematic_active()) {
                let contacts = hud::Contacts {
                    heading: hud::bearing(self.camera.forward_xz()),
                    time: self.elapsed,
                    aspect: (self.screen_w / self.screen_h).max(0.5),
                    hostiles: &self.contacts,
                    friends: &self.friends,
                };
                hud::compass(renderer, &contacts);
                hud::motion_tracker(renderer, &contacts);
            }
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
            [self.drones.count(DroneKind::Gun), self.drones.count(DroneKind::Missile)],
        );
        self.menu.render(renderer);
        renderer.render()
    }

    fn leader(&self) -> Leader {
        let health = if self.player.alive { self.player.hp / self.player.max_hp } else { 0.0 };
        Leader { pos: self.player.position, health }
    }

    /// X gets in and out of a vehicle, Z calls the squad aboard or sends it out, and the movement
    /// keys drive.
    fn update_vehicles(&mut self, dt: f32) {
        if self.vehicles.list.is_empty() {
            return;
        }
        if self.input.is_key_just_pressed(KeyCode::KeyX) && self.player.alive {
            self.board_or_leave();
        }
        if self.input.is_key_just_pressed(KeyCode::KeyZ) {
            if self.camera.is_command() {
                self.vehicles.load_or_unload_selected(&mut self.allies, &self.world);
            } else if let Some(v) = self.vehicles.driving.or_else(|| self.vehicles.near(self.player.position, &self.world)) {
                self.vehicles.load_or_unload(v, &mut self.allies, &self.world);
            }
        }
        let axis = |plus: &[KeyCode], minus: &[KeyCode]| {
            let down = |keys: &[KeyCode]| keys.iter().any(|&k| self.input.is_key_down(k)) as i32 as f32;
            down(plus) - down(minus)
        };
        // The command view uses the same keys to move over the map.
        let controls = if self.camera.is_command() { Controls::default() } else {
            Controls {
                forward: axis(&[KeyCode::KeyW, KeyCode::ArrowUp], &[KeyCode::KeyS, KeyCode::ArrowDown]),
                strafe: axis(&[KeyCode::KeyQ], &[KeyCode::KeyE]),
                turn: axis(&[KeyCode::KeyA, KeyCode::ArrowLeft], &[KeyCode::KeyD, KeyCode::ArrowRight]),
                lift: axis(&[KeyCode::Space], &[KeyCode::ShiftLeft, KeyCode::ShiftRight]),
            }
        };
        let heading = |g: &Self| g.vehicles.driving.map(|v| g.vehicles.list[v].yaw);
        let before = heading(self);
        self.vehicles.update(dt, controls, &self.world, &mut self.allies, &mut self.effects);
        if let Some(v) = self.vehicles.driving {
            let car = &self.vehicles.list[v];
            let helm = car.helm();
            self.player.aboard = Some(helm);
            self.player.position = Vec2::new(helm.x, helm.z);
            self.player.yaw = car.yaw;
            self.player.velocity = Vec2::ZERO;
            self.player.is_moving = false;
            // First person turns with the vehicle; the chase view swings behind it.
            self.camera.fps_yaw += car.yaw - before.unwrap_or(car.yaw);
            if !self.input.right_down && !self.camera.is_command() {
                self.camera.chase(car.yaw, dt);
            }
        } else {
            self.player.position = self.vehicles.push_out(self.player.position, self.player.radius, &self.world);
        }
    }

    fn board_or_leave(&mut self) {
        if let Some(v) = self.vehicles.driving {
            if self.vehicles.list[v].docked(&self.world) {
                self.player.aboard = None;
                self.player.position = self.vehicles.exit(v, 0, &self.world);
                self.vehicles.driving = None;
                self.camera.distance = self.camera.distance.min(22.0);
                self.camera.pitch = self.camera.pitch.max(0.80);
                // Who was left waiting follows again.
                for a in self.allies.allies.iter_mut().filter(|a| a.seat.is_none() && a.boarding.is_none()) {
                    a.order_pos = None;
                }
            }
        } else if let Some(v) = self.vehicles.near(self.player.position, &self.world) {
            self.vehicles.driving = Some(v);
            self.player_order = None;
            self.camera.distance = self.camera.distance.max(30.0);
            self.camera.pitch = 0.36;
            self.camera.fps_yaw = self.vehicles.list[v].yaw;
            // The rest of the squad waits here instead of running after the vehicle.
            for a in self.allies.allies.iter_mut().filter(|a| a.seat.is_none() && a.boarding.is_none() && a.order_pos.is_none()) {
                a.order(a.pos, a.pos);
            }
        }
    }

    /// What the keys do near or inside a vehicle.
    fn render_vehicle_hud(&self, renderer: &mut Renderer) {
        use std::fmt::Write;
        let mut text = toaster_engine::font::StackText::<96>::new();
        if self.camera.is_command() {
            for (k, v) in self.vehicles.selected().take(3).enumerate() {
                let car = &self.vehicles.list[v];
                let state = if car.ordered() { "EN CAMINO" } else if car.docked(&self.world) { "EN TIERRA" } else { "ESPERANDO" };
                let _ = write!(text, "{}{} {}/{} {}", if k > 0 { "   " } else { "" }, car.spec().name, self.vehicles.aboard(v, &self.allies), car.seats().len(), if car.kind.flies() || car.ordered() { state } else { "LISTA" });
            }
            if !text.as_str().is_empty() {
                renderer.submit_hud_rect(0.14, 0.112, 0.72, 0.036, [0.03, 0.05, 0.07, 0.55]);
                draw_text_centered(renderer, text.as_str(), 0.5, 0.121, 0.0068, 0.018, [0.62, 1.0, 0.70, 0.95]);
            }
            return;
        }
        if let Some(v) = self.vehicles.driving {
            let car = &self.vehicles.list[v];
            let (on, seats) = (self.vehicles.aboard(v, &self.allies), car.seats().len());
            let knots = car.speed() * 1.944;
            let _ = match car.kind.flies() {
                true => write!(text, "ALTURA {:.0} M   VELOCIDAD {knots:.0} KT   A BORDO {on}/{seats}", (car.pos.y - terrain_height(car.pos.x, car.pos.z)).max(0.0)),
                false => write!(text, "VELOCIDAD {knots:.0} KT   A BORDO {on}/{seats}"),
            };
            renderer.submit_hud_rect(0.28, 0.105, 0.44, 0.040, [0.03, 0.05, 0.07, 0.55]);
            draw_text_centered(renderer, text.as_str(), 0.5, 0.115, 0.0080, 0.020, [0.62, 0.92, 1.0, 0.95]);
            renderer.submit_hud_rect(0.16, 0.922, 0.68, 0.028, [0.03, 0.05, 0.07, 0.55]);
            let keys = if car.kind.flies() { "W/S VOLAR   A/D GIRAR   Q/E LADEAR   SPACE SUBIR   SHIFT BAJAR   Z ESCUADRA   X SALIR" } else { "W/S MOTOR   A/D TIMON   Z ESCUADRA   X SALIR" };
            draw_text_centered(renderer, keys, 0.5, 0.928, 0.0062, 0.016, [0.92, 0.92, 0.84, 0.9]);
        } else if let Some(v) = self.vehicles.near(self.player.position, &self.world) {
            let name = self.vehicles.list[v].spec().name;
            renderer.submit_hud_rect(0.24, 0.105, 0.52, 0.040, [0.03, 0.05, 0.07, 0.55]);
            let _ = write!(text, "X: PILOTAR {name}   Z: SUBIR / BAJAR ESCUADRA ({})", self.vehicles.aboard(v, &self.allies));
            draw_text_centered(renderer, text.as_str(), 0.5, 0.115, 0.0080, 0.020, [0.62, 0.92, 1.0, 0.95]);
        }
    }

    /// Everybody the hostiles can hunt this frame.
    fn list_prey(&mut self) {
        self.prey.clear();
        self.victims.clear();
        if self.player.alive && self.player.aboard.is_none() {
            self.prey.push(Prey { pos: self.player.position, radius: self.player.radius });
            self.victims.push(Victim::Player);
        }
        for (i, a) in self.allies.allies.iter().enumerate().filter(|(_, a)| a.is_up() && a.seat.is_none()) {
            self.prey.push(Prey { pos: a.pos, radius: 0.42 });
            self.victims.push(Victim::Ally(i));
        }
        for (i, c) in self.civilians.list.iter().enumerate().filter(|(_, c)| c.exposed()) {
            self.prey.push(Prey { pos: c.pos, radius: civilians::RADIUS });
            self.victims.push(Victim::Civilian(i));
        }
    }

    /// LV-2: calm in the warehouse, then the sirens, then what was in the containers.
    fn update_outbreak(&mut self, dt: f32) {
        const RESCUE_GOLD: u32 = 15;
        let rescued = self.civilians.update(dt, &self.world, &mut self.nav, self.player.position);
        if rescued > 0 {
            self.player.add_reward(RESCUE_GOLD * rescued, 5 * rescued);
        }
        match self.outbreak.update(dt, refinery::inside(self.player.position)) {
            Some(Incident::Alarm) => {
                self.world.alarm = true;
                self.civilians.panic();
            }
            Some(Incident::Breach) => {
                self.world.set_breached(true);
                self.world_changed = true;
                self.zombies.hold = false;
                for i in 0..refinery::BREACHES {
                    let p = self.world.spawn_points[i];
                    let at = Vec3::new(p.x, 1.2, p.y);
                    self.effects.spawn_sparks(at, Vec2::Y, 14);
                    self.effects.spawn_smoke(at, 1.6);
                    self.sound.play(Sfx::Boom, at);
                }
                self.camera.add_shake(0.5, 0.5);
            }
            None => {}
        }
    }

    /// A missile goes off at `at`.
    /// The landing on the island and the fire around it.
    fn update_assault(&mut self, dt: f32, skip: bool) -> CinematicEvent {
        let event = self.assault.update(dt, skip, &mut self.camera, &mut self.effects, &mut self.ordnance, &mut self.flak);
        self.air_targets.clear();
        if self.assault.active {
            self.assault.targets(&mut self.air_targets);
        } else {
            self.air_targets.extend(self.jets.flying());
            if self.flak.alive() > 0 {
                self.jets.evade(dt, &mut self.ordnance);
            }
        }
        self.update_barrage(dt);
        for i in 0..self.assault.noises.len() {
            let (sfx, at) = self.assault.noises[i];
            self.sound.play(sfx, at);
        }
        event
    }

    /// Guns, shells and rockets in the sky, with their noise. `air_targets` is what they shoot at.
    fn update_barrage(&mut self, dt: f32) {
        self.flak.update(dt, &self.air_targets, &mut self.ordnance);
        self.ordnance.update(dt);
        for i in 0..self.flak.noises.len() {
            let (sfx, at) = self.flak.noises[i];
            self.sound.play(sfx, at);
        }
        for i in 0..self.ordnance.bursts.len() {
            let b = self.ordnance.bursts[i];
            self.sound.play(Sfx::Boom, b.pos);
            if b.size >= 1.0 {
                let ear = self.camera.eye_position();
                self.camera.add_shake(0.5 * (1.0 - (ear.distance(b.pos) / 90.0).min(1.0)), 0.3);
            }
        }
    }

    fn explode(&mut self, at: Vec3) {
        if self.flak.blast(at, BLAST_RADIUS + 1.5) > 0 {
            self.ordnance.explosion(at, 1.4);
            self.player.add_reward(80, 60);
        }
        self.effects.spawn_explosion(at);
        self.sound.play(Sfx::Boom, at);
        let near = 1.0 - (at.distance(self.player.world_pos()) / 30.0).min(1.0);
        self.camera.add_shake(0.45 * near, 0.25);
        self.zombies.blast(at, BLAST_RADIUS, BLAST_DAMAGE, &mut self.flame_hits_buf);
        for i in 0..self.flame_hits_buf.len() {
            let hit = self.flame_hits_buf[i];
            if hit.killed {
                let (g, xp) = Self::kill_reward(hit.kind);
                self.player.add_reward(g, xp);
                self.sound.hit(hit.pos, hit.kind, true, self.world.map_id, true);
            }
        }
    }

    pub fn spawn_drone(&mut self, kind: DroneKind) -> bool {
        self.drones.spawn(kind, self.player.world_pos())
    }

    /// Traces a bullet, applies its damage, effects and reward. `muzzle` is where the tracer starts.
    fn fire_bullet(&mut self, muzzle: Vec3, origin: Vec3, dir: Vec3, range: f32, damage: f32) -> Option<BulletHit> {
        let dir_xz = Vec2::new(dir.x, dir.z).normalize_or(Vec2::Y);
        self.effects.spawn_muzzle_flash(muzzle, dir_xz);
        let stop = self.world.trace(origin, dir, range);
        let reach = stop.map_or(range, |(t, _)| t);
        if let Some(hit) = self.zombies.shoot(origin, dir, reach, damage) {
            self.effects.spawn_tracer(muzzle, hit.pos, true);
            self.effects.acid_blood = hit.kind.is_xeno(self.world.map_id);
            self.effects.spawn_hit(hit.pos, dir_xz, hit.killed, hit.kind.is_machine());
            self.sound.hit(hit.pos, hit.kind, hit.killed, self.world.map_id, false);
            if hit.killed {
                let (g, xp) = Self::kill_reward(hit.kind);
                self.player.add_reward(g, xp);
            }
            return Some(hit);
        }
        let end = origin + dir * reach;
        self.effects.spawn_tracer(muzzle, end, false);
        match stop {
            Some((_, Surface::Wall)) => {
                self.effects.spawn_sparks(end, -dir_xz, 7);
                self.sound.play(Sfx::HitWall, end);
            }
            Some((_, Surface::Ground)) => self.effects.spawn_dirt(end),
            None => {}
        }
        None
    }

    pub fn toggle_command(&mut self) {
        self.camera.toggle_command(self.player.world_pos() + Vec3::Y * 0.9);
        self.player_order = None;
        self.player_selected = self.camera.is_command() && self.vehicles.driving.is_none();
        self.vehicles.select(self.vehicles.driving.filter(|_| self.camera.is_command()), false);
        self.select_drag_start = None;
    }

    /// Keys, arrows and the edges of the screen move the command view; SPACE returns to the player.
    fn pan_command_view(&mut self, dt: f32) {
        const EDGE: f32 = 6.0;
        let key = |a, b| self.input.is_key_down(a) || self.input.is_key_down(b);
        let m = self.input.mouse_pos;
        // A cursor that never moved sits at the corner.
        let edges = m != Vec2::ZERO && self.select_drag_start.is_none();
        let axis = |plus: bool, minus: bool| plus as i32 as f32 - minus as i32 as f32;
        let step = Vec2::new(
            axis(key(KeyCode::KeyD, KeyCode::ArrowRight) || edges && m.x >= self.screen_w - EDGE, key(KeyCode::KeyA, KeyCode::ArrowLeft) || edges && m.x <= EDGE),
            axis(key(KeyCode::KeyW, KeyCode::ArrowUp) || edges && m.y <= EDGE, key(KeyCode::KeyS, KeyCode::ArrowDown) || edges && m.y >= self.screen_h - EDGE),
        );
        self.camera.pan(step.normalize_or_zero() * 0.85 * dt);
        if self.input.is_key_down(KeyCode::Space) {
            self.camera.follow_target(self.player.world_pos() + Vec3::Y * 0.9, dt);
        }
    }

    /// In the command view the player's soldier walks to its order and fires at what it sees.
    fn drive_player(&mut self) -> Drive {
        let at = self.player.position;
        let left = self.player_order.map_or(0.0, |g| g.distance(at));
        if left < 0.35 {
            self.player_order = None;
        }
        let dir = self.player_order.map_or(Vec2::ZERO, |g| self.nav.steer(at, g));
        let muzzle = self.player.world_pos() + Vec3::Y * 1.35;
        let range = self.player.inventory.active_stats().range.min(28.0);
        let aim = self.zombies.find_nearest_alive(at, range).map(|i| self.zombies.aim_point(i, Zone::Torso)).filter(|&p| {
            let to = p - muzzle;
            let d = to.length().max(0.01);
            !matches!(self.world.trace(muzzle, to / d, d - 0.6), Some((_, Surface::Wall)))
        });
        Drive { dir, run: left > 5.0 && aim.is_none(), aim, fire: aim.is_some() }
    }

    /// What the cursor points at in the tactical view: the exact spot of a hostile (so its head and
    /// legs can be aimed at), or chest height over the ground.
    fn cursor_aim(&self) -> Option<Vec3> {
        let m = self.input.mouse_pos;
        let ray = self.camera.screen_to_ray(m.x, m.y, self.screen_w, self.screen_h);
        if let Some((_, _, t)) = self.zombies.trace(ray.origin, ray.dir, 120.0) {
            // A little past the surface, so the bullet does not graze it.
            return Some(ray.origin + ray.dir * (t + 0.08));
        }
        let mut p = ray.intersect_ground_y(terrain_height(self.player.position.x, self.player.position.y) + 1.15)?;
        p = ray.intersect_ground_y(terrain_height(p.x, p.z) + 1.15).unwrap_or(p);
        Some(p)
    }

    /// Sandbox: points the view (or the cursor, in the tactical camera) at the `n`-th live hostile.
    pub fn aim_at(&mut self, n: usize, zone: Zone) -> bool {
        let Some(i) = self.zombies.nth_alive(n) else { return false };
        let at = self.zombies.aim_point(i, zone);
        if self.camera.is_fps() {
            let d = at - self.camera.eye_position();
            self.camera.fps_yaw = d.x.atan2(d.z);
            self.camera.fps_pitch = d.y.atan2(Vec2::new(d.x, d.z).length());
        } else if let Some(uv) = self.camera.world_to_screen01(at) {
            self.input.mouse_pos = uv * Vec2::new(self.screen_w, self.screen_h);
        }
        true
    }

    /// Projects the mouse cursor (or FPS crosshair) onto the terrain.
    fn pick_ground(&self) -> Option<Vec2> {
        let ray = if self.camera.is_fps() {
            toaster_engine::math::Ray {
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
        raycast_ground(&ray, 900.0).map(|p| Vec2::new(p.x, p.z))
    }

    fn vehicle_at_cursor(&self) -> Option<usize> {
        if !self.camera.is_command() {
            return None;
        }
        let m = self.input.mouse_pos;
        self.vehicles.pick(&self.camera.screen_to_ray(m.x, m.y, self.screen_w, self.screen_h))
    }

    /// Where an order at the cursor sends the units: the ground, or firing distance of a hostile.
    fn order_target(&self) -> Option<Vec2> {
        const FIRING_DISTANCE: f32 = 13.0;
        if self.camera.is_command() {
            let m = self.input.mouse_pos;
            let ray = self.camera.screen_to_ray(m.x, m.y, self.screen_w, self.screen_h);
            if let Some((i, _, _)) = self.zombies.trace(ray.origin, ray.dir, 140.0) {
                let foe = self.zombies.position(i);
                let from = self.player.position - foe;
                return Some(foe + from.clamp_length_max(FIRING_DISTANCE));
            }
        }
        self.pick_ground()
    }

    /// RTS controls:
    /// - V: command view. LMB selects without CTRL, the player included; H holds the position
    /// - CTRL + LMB click / drag: select soldier / box-select (SHIFT adds)
    /// - RMB click (F in first person): move selected soldiers there (RMB drag still orbits the camera)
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
            self.player_selected = true;
        }
        if self.input.is_key_just_pressed(KeyCode::F2) {
            self.allies.deselect_all();
            self.vehicles.select(None, false);
            self.player_selected = false;
        }
        if self.input.is_key_just_pressed(KeyCode::KeyG) {
            self.allies.command_follow_selected();
        }
        let command = self.camera.is_command();
        if command && self.input.is_key_just_pressed(KeyCode::KeyH) {
            self.allies.command_hold_selected();
            self.vehicles.halt_selected();
            if self.player_selected {
                self.player_order = None;
            }
        }

        let mut consumed = false;
        if !self.camera.is_fps() {
            if left && !self.prev_left_down && (ctrl || command) {
                self.select_drag_start = Some(mouse);
            }
            if let Some(start) = self.select_drag_start {
                consumed = true;
                if !left {
                    if (mouse - start).length() < CLICK_SLOP_PX {
                        let car = self.vehicle_at_cursor();
                        // A soldier next to a vehicle only answers to a click right on it.
                        let near: f32 = if car.is_some() { 0.7 } else { 1.6 };
                        if let Some(g) = self.pick_ground() {
                            let me = command && self.player.aboard.is_none() && g.distance(self.player.position) < near.min(1.2);
                            let found = !me && self.allies.select_near_world(g, near, shift);
                            self.vehicles.select(car.filter(|_| !me && !found), shift);
                            if !found && !shift {
                                self.allies.deselect_all();
                            }
                            self.player_selected = me || shift && self.player_selected;
                        }
                    } else {
                        let inv = Vec2::new(1.0 / self.screen_w, 1.0 / self.screen_h);
                        self.allies
                            .select_in_screen_rect(start * inv, mouse * inv, &self.camera, shift);
                        let (lo, hi) = ((start * inv).min(mouse * inv), (start * inv).max(mouse * inv));
                        let inside = self.camera.world_to_screen01(self.player.world_pos() + Vec3::Y * 0.9).is_some_and(|p| p.cmpge(lo).all() && p.cmple(hi).all());
                        self.player_selected = inside && self.player.aboard.is_none() || shift && self.player_selected;
                        if command {
                            self.vehicles.select_in_rect(lo, hi, &self.camera, shift);
                        }
                    }
                    self.select_drag_start = None;
                }
            }
        }

        if right && !self.prev_right_down {
            self.right_press_pos = mouse;
        }
        let right_released = !right && self.prev_right_down;
        // In first person the right button raises the sights, so F gives the order.
        let ordered = if self.camera.is_fps() {
            self.input.is_key_just_pressed(KeyCode::KeyF)
        } else {
            right_released && (mouse - self.right_press_pos).length() < CLICK_SLOP_PX
        };
        let lead = command && self.player_selected;
        let troops = self.allies.selected_count() > 0;
        let fleet = command && self.vehicles.selected().next().is_some();
        // Soldiers sent to a vehicle get on it; the leader alone sends whoever is near.
        let boarded = ordered && (lead || troops) && self.vehicle_at_cursor().is_some_and(|v| {
            let v_docked = self.vehicles.list[v].docked(&self.world);
            v_docked && self.vehicles.call(v, &mut self.allies) > 0
        });
        if ordered && fleet && !boarded {
            if let Some(g) = self.pick_ground() {
                self.vehicles.send_selected(g, &self.world);
                self.order_marker = Vec3::new(g.x, terrain_height(g.x, g.y), g.y);
                self.order_marker_timer = 1.0;
            }
        }
        if ordered && !boarded && (lead || troops) {
            if let Some(g) = self.order_target() {
                let g = self.world.resolve_circle(g, 0.5);
                self.allies.command_move_selected(g);
                if lead {
                    self.player_order = Some(g);
                }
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
        let lb = self.insertion.letterbox();
        if lb > 0.0 {
            let h = 0.11 * lb;
            renderer.submit_hud_rect(0.0, 0.0, 1.0, h, [0.0, 0.0, 0.0, 1.0]);
            renderer.submit_hud_rect(0.0, 1.0 - h, 1.0, h, [0.0, 0.0, 0.0, 1.0]);
            draw_text_centered(renderer, self.insertion.title(), 0.5, 1.0 - h + 0.03, 0.0105, 0.026, [0.70, 0.88, 1.0, lb]);
            draw_text_centered(renderer, "SPACE / ENTER: SKIP", 0.5, 0.035, 0.0068, 0.017, [0.70, 0.72, 0.66, 0.8 * lb]);
            return;
        }
        let lb = self.arrival.letterbox();
        if self.arrival.active {
            renderer.submit_hud_rect(0.0, 0.0, 1.0, 1.0, [0.0, 0.0, 0.0, self.arrival.fade()]);
            let h = 0.11 * lb;
            renderer.submit_hud_rect(0.0, 0.0, 1.0, h, [0.0, 0.0, 0.0, 1.0]);
            renderer.submit_hud_rect(0.0, 1.0 - h, 1.0, h, [0.0, 0.0, 0.0, 1.0]);
            draw_text_centered(renderer, self.arrival.caption(), 0.5, 1.0 - h + 0.03, 0.0105, 0.026, [0.95, 0.78, 0.46, lb]);
            draw_text_centered(renderer, "SPACE / ENTER: SKIP", 0.5, 0.035, 0.0068, 0.017, [0.70, 0.72, 0.66, 0.8 * lb]);
            return;
        }
        if self.assault.active {
            if self.assault.optics_hud(renderer, self.screen_w / self.screen_h) {
                return;
            }
            let lb = self.assault.letterbox();
            renderer.submit_hud_rect(0.0, 0.0, 1.0, 1.0, [0.0, 0.0, 0.0, self.assault.fade()]);
            let h = 0.11 * lb;
            renderer.submit_hud_rect(0.0, 0.0, 1.0, h, [0.0, 0.0, 0.0, 1.0]);
            renderer.submit_hud_rect(0.0, 1.0 - h, 1.0, h, [0.0, 0.0, 0.0, 1.0]);
            draw_text_centered(renderer, self.assault.caption(), 0.5, 1.0 - h + 0.03, 0.0105, 0.026, [0.95, 0.84, 0.60, lb]);
            draw_text_centered(renderer, "SPACE / ENTER: SKIP", 0.5, 0.035, 0.0068, 0.017, [0.70, 0.72, 0.66, 0.8 * lb]);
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

        if self.world.map_id == MapId::Refinery {
            self.render_mission_hud(renderer);
        }
        self.render_vehicle_hud(renderer);
        if self.jets.any() && self.vehicles.driving.is_none() && !self.camera.is_command() {
            draw_text_centered(renderer, if self.jets.active { "J: CAZAS EN PATRULLA (ORDENAR ATERRIZAR)" } else { "J: CAZAS EN TIERRA (ORDENAR DESPEGAR)" }, 0.5, 0.900, 0.0062, 0.016, [0.62, 0.92, 1.0, 0.8]);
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

        if self.camera.is_command() {
            draw_text_centered(renderer, "COMMAND VIEW", 0.5, 0.085, 0.0080, 0.020, [0.45, 0.85, 1.0, 0.9]);
            draw_text_centered(
                renderer,
                if self.vehicles.list.is_empty() {
                    "DRAG SELECT   RMB MOVE/ATTACK   H HOLD   G FOLLOW   F1 ALL   SPACE CENTER   V EXIT"
                } else {
                    "CLICK ELEGIR   CLICK DER. ENVIAR/ABORDAR   Z CARGAR/DESCARGAR   H ALTO   V SALIR"
                },
                0.5,
                0.928,
                0.0062,
                0.016,
                [0.62, 0.84, 0.98, 0.9],
            );
        } else if self.allies.count() > 0 && self.vehicles.driving.is_none() {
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

    fn render_mission_hud(&self, renderer: &mut Renderer) {
        if let Some(a) = self.outbreak.banner() {
            renderer.submit_hud_rect(0.0, 0.17, 1.0, 0.125, [0.30, 0.02, 0.01, 0.62 * a]);
            for y in [0.17, 0.289] {
                renderer.submit_hud_rect(0.0, y, 1.0, 0.006, [1.0, 0.45, 0.06, a]);
            }
            draw_text_centered(renderer, "ALERTA DE CONTAMINACION", 0.5, 0.188, 0.0190, 0.046, [1.0, 0.20, 0.10, a]);
            draw_text_centered(renderer, "CONTENCION ACTIVADA", 0.5, 0.249, 0.0115, 0.028, [1.0, 0.62, 0.16, a]);
        } else {
            let task = match self.outbreak.stage {
                Stage::Approach => "OBJETIVO: ENTRAR AL GALPON PRINCIPAL",
                Stage::Calm(_) => "OBJETIVO: INSPECCIONAR EL GALPON",
                Stage::Alarm(_) if self.civilians.tally()[0] > 0 => "OBJETIVO: CUBRIR LA EVACUACION",
                Stage::Alarm(_) => "OBJETIVO: CONTENER LA INFECCION",
            };
            draw_text_centered(renderer, task, 0.5, 0.115, 0.0070, 0.018, [0.95, 0.80, 0.46, 0.92]);
        }
        if let Stage::Alarm(_) = self.outbreak.stage {
            use std::fmt::Write;
            let [out, safe, lost] = self.civilians.tally();
            let mut text = toaster_engine::font::StackText::<48>::new();
            let _ = write!(text, "CIVILES {out}   A SALVO {safe}   BAJAS {lost}");
            draw_text_centered(renderer, text.as_str(), 0.5, 0.142, 0.0062, 0.016, [0.84, 0.88, 0.86, 0.9]);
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

#[cfg(test)]
mod mission_tests {
    use super::*;

    #[test]
    fn restarting_the_island_plays_the_assault_and_dying_does_not() {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::Fortress);
        assert!(game.cinematic_active());
        let settle = |g: &mut Game| {
            g.skip_cinematic();
            g.step(0.016, 1280.0, 720.0);
        };
        settle(&mut game);
        assert!(!game.cinematic_active() && game.allies.count() == 10);
        game.restart();
        assert!(!game.cinematic_active() && game.allies.count() == 10);
        game.restart_mission();
        assert!(game.cinematic_active() && game.allies.count() == 0);
        settle(&mut game);
        assert!(!game.cinematic_active() && game.allies.count() == 10);
    }
}
