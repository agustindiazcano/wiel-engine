//! Turns game events into sounds: who is heard, from where and how loud.

pub mod bank;

use glam::{Vec2, Vec3};

use toaster_engine::audio::{Audio, Play, RATE};
use crate::game::models::terrain_height;
use crate::game::ids::MapId;
use crate::game::hud;
use crate::game::sound::bank::{Loop, Sfx};
use crate::game::weapons::WeaponKind;
use crate::game::world::SirenKind;
use crate::game::zombie::ZombieKind;
use crate::game::Game;

/// Voices of the mixer, see `BUS_VOICES`.
const SHOTS: usize = 0;
const IMPACTS: usize = 1;
const STEPS: usize = 2;
const CREATURES: usize = 3;
const BIG: usize = 4;

/// Copies of one sound that may start in the same frame.
const PER_FRAME: u8 = 2;
/// Quieter than this is not worth a voice.
const INAUDIBLE: f32 = 0.012;
const SPEED_OF_SOUND: f32 = 343.0;
/// Idle voices are heard up to this distance.
const IDLE_RANGE: f32 = 24.0;
/// Continuous sounds under the pause menu and the shop.
const PAUSED: f32 = 0.3;

impl Sfx {
    /// Bus, gain, distance in meters where it falls to half, and random pitch spread.
    fn mix(self) -> (usize, f32, f32, f32) {
        match self {
            Self::Pistol => (SHOTS, 0.50, 20.0, 0.04),
            Self::Smg => (SHOTS, 0.38, 20.0, 0.05),
            Self::Rifle => (SHOTS, 0.52, 24.0, 0.05),
            Self::M249 => (SHOTS, 0.55, 26.0, 0.04),
            Self::Reload => (IMPACTS, 0.35, 8.0, 0.03),
            Self::HitFlesh => (IMPACTS, 0.32, 10.0, 0.18),
            Self::HitMetal => (IMPACTS, 0.28, 13.0, 0.15),
            Self::HitWall => (IMPACTS, 0.30, 12.0, 0.18),
            Self::Hurt => (BIG, 0.60, 10.0, 0.06),
            Self::Dash => (STEPS, 0.30, 8.0, 0.08),
            Self::StepDirt => (STEPS, 0.16, 7.0, 0.14),
            Self::StepHard => (STEPS, 0.18, 8.0, 0.12),
            Self::ZombieIdle | Self::XenoIdle => (CREATURES, 0.30, 9.0, 0.20),
            Self::MachineIdle => (CREATURES, 0.16, 9.0, 0.20),
            Self::BeastIdle => (CREATURES, 0.40, 13.0, 0.15),
            Self::ZombieAttack | Self::XenoAttack | Self::MachineAttack => (CREATURES, 0.42, 10.0, 0.15),
            Self::ZombieDeath | Self::XenoDeath | Self::MachineDeath => (CREATURES, 0.40, 12.0, 0.15),
            Self::BeastAttack | Self::BeastDeath => (CREATURES, 0.55, 16.0, 0.10),
            Self::Boom => (BIG, 0.85, 45.0, 0.05),
            Self::Thunder => (BIG, 0.80, 70.0, 0.12),
            Self::Click => (BIG, 0.25, 10.0, 0.0),
            Self::Blip => (BIG, 0.13, 10.0, 0.0),
        }
    }
}

fn weapon_sound(weapon: WeaponKind) -> Option<Sfx> {
    match weapon {
        WeaponKind::Pistol => Some(Sfx::Pistol),
        WeaponKind::Smg => Some(Sfx::Smg),
        WeaponKind::AssaultRifle => Some(Sfx::Rifle),
        WeaponKind::M249 => Some(Sfx::M249),
        // Continuous, see `Loop::Flame`.
        WeaponKind::Flamethrower => None,
    }
}

/// Idle, attack and death voices of a hostile. The classic kinds are xenomorphs on LV-426.
fn voices(kind: ZombieKind, map: MapId) -> [Sfx; 3] {
    match kind {
        ZombieKind::Soldier => [Sfx::StepDirt, Sfx::Rifle, Sfx::Hurt],
        k if k.is_machine() => [Sfx::MachineIdle, Sfx::MachineAttack, Sfx::MachineDeath],
        k if k.beast().is_some() => [Sfx::BeastIdle, Sfx::BeastAttack, Sfx::BeastDeath],
        k if k.is_xeno(map) => [Sfx::XenoIdle, Sfx::XenoAttack, Sfx::XenoDeath],
        _ => [Sfx::ZombieIdle, Sfx::ZombieAttack, Sfx::ZombieDeath],
    }
}

/// Big bodies sound lower.
fn body_pitch(kind: ZombieKind) -> f32 {
    match kind {
        ZombieKind::Runner | ZombieKind::Raptor | ZombieKind::Sentinel => 1.25,
        ZombieKind::Brute | ZombieKind::Juggernaut | ZombieKind::Squid => 0.75,
        ZombieKind::Rex | ZombieKind::Walker => 0.6,
        _ => 1.0,
    }
}

fn on_ground(p: Vec2) -> Vec3 {
    Vec3::new(p.x, terrain_height(p.x, p.y), p.y)
}

/// Equal-power left and right gains of a source `offset` away from the listener.
fn pan(offset: Vec3, right: Vec3) -> [f32; 2] {
    // Close sources stay near the center instead of jumping between the speakers.
    let side = offset.dot(right) / offset.length().max(4.0) * 0.8;
    let a = (side + 1.0) * std::f32::consts::FRAC_PI_4;
    [a.cos(), a.sin()]
}

pub struct Soundscape {
    pub audio: Audio,
    listener: Vec3,
    right: Vec3,
    rng: u32,
    started: [u8; Sfx::ALL.len()],
    ally_phases: Vec<f32>,
    player_phase: f32,
    reloading: bool,
    idle_timer: f32,
    flame_timer: f32,
    strikes: u32,
    sweep: u32,
    airborne: bool,
}

impl Soundscape {
    pub fn new() -> Self {
        Self {
            audio: Audio::new(),
            listener: Vec3::ZERO,
            right: Vec3::X,
            rng: 0x2545_F491,
            started: [0; Sfx::ALL.len()],
            ally_phases: Vec::with_capacity(64),
            player_phase: 0.0,
            reloading: false,
            idle_timer: 1.0,
            flame_timer: 0.0,
            strikes: 0,
            sweep: 0,
            airborne: false,
        }
    }

    fn rand01(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
    }

    pub fn play(&mut self, sfx: Sfx, pos: Vec3) {
        self.play_as(sfx, pos, 1.0, 1.0);
    }

    fn play_as(&mut self, sfx: Sfx, pos: Vec3, gain: f32, pitch: f32) {
        let (bus, level, half, spread) = sfx.mix();
        let offset = pos - self.listener;
        let distance = offset.length();
        let near = 1.0 / (1.0 + (distance / half) * (distance / half));
        let gain = gain * level * near;
        if gain < INAUDIBLE || self.started[sfx as usize] >= PER_FRAME {
            return;
        }
        self.started[sfx as usize] += 1;
        let [l, r] = pan(offset, self.right);
        let pitch = pitch * (1.0 + (self.rand01() * 2.0 - 1.0) * spread);
        self.audio.play(Play {
            sound: sfx as usize,
            bus,
            gain: [l * gain, r * gain],
            pitch,
            cutoff: RATE * 0.5 * near.max(0.04),
            delay: distance / SPEED_OF_SOUND,
        });
    }

    /// Feedback of the menus: no position.
    pub fn click(&mut self) {
        self.play(Sfx::Click, self.listener);
    }

    pub fn gunshot(&mut self, weapon: WeaponKind, muzzle: Vec3) {
        match weapon_sound(weapon) {
            Some(sfx) => self.play(sfx, muzzle),
            None => self.flame_timer = 0.12,
        }
    }

    /// A bullet or flame that reached a hostile.
    pub fn hit(&mut self, pos: Vec3, kind: ZombieKind, killed: bool, map: MapId, flame: bool) {
        if !flame {
            self.play(if kind.is_machine() { Sfx::HitMetal } else { Sfx::HitFlesh }, pos);
        }
        if killed {
            self.play_as(voices(kind, map)[2], pos, 1.0, body_pitch(kind));
        }
    }

    fn set_loop(&self, l: Loop, gain: f32) {
        self.audio.set_loop(l as usize, [gain * 0.7; 2], 1.0);
    }

    fn set_loop_at(&self, l: Loop, pos: Vec3, gain: f32, half: f32, pitch: f32) {
        let offset = pos - self.listener;
        let d = offset.length() / half;
        let [a, b] = pan(offset, self.right).map(|g| g * gain / (1.0 + d * d));
        self.audio.set_loop(l as usize, [a, b], pitch);
    }
}

impl Game {
    /// Follows the state of the game after each update: steps, idle voices, weather and engines.
    pub(super) fn update_sound(&mut self, dt: f32) {
        let paused = self.menu.open || self.shop.open;
        let sound = &mut self.sound;
        sound.started.fill(0);
        sound.audio.set_volume(self.menu.gain());

        // The tactical camera is far above the fight: the player's position hears better.
        let scripted = self.camera.cinematic.is_some();
        sound.listener = if scripted || self.camera.is_fps() {
            self.camera.eye_position()
        } else if self.camera.is_command() {
            self.camera.target + Vec3::Y * 1.5
        } else { self.player.eye_world_pos() };
        sound.right = self.camera.view_matrix().row(0).truncate();

        let level = if paused { PAUSED } else { 1.0 };
        let map = self.world.map_id;
        for (l, on, gain) in [
            (Loop::Wind, matches!(map, MapId::EarthOutpost | MapId::Refinery | MapId::Carrier | MapId::Jungle | MapId::Antarctica | MapId::Fortress) && !scripted, if map == MapId::Antarctica { 0.45 } else { 0.22 }),
            (Loop::Hive, map == MapId::AlienHive, 0.45),
            (Loop::City, map == MapId::NeonCity, 0.35),
            (Loop::Storm, map == MapId::Blackstorm, 0.15 + 0.30 * self.storm.storm),
        ] {
            sound.set_loop(l, if on { gain * level } else { 0.0 });
        }

        let listener = sound.listener;
        let siren = self.world.sirens.iter().filter(|s| self.world.alarm || matches!(s.kind, SirenKind::Police | SirenKind::Ambulance)).map(|s| s.pos).min_by(|a, b| a.distance_squared(listener).total_cmp(&b.distance_squared(listener)));
        match siren {
            Some(pos) => sound.set_loop_at(Loop::Siren, pos, self.outbreak.siren_gain() * level, 14.0, if self.world.alarm { 0.72 } else { 1.0 }),
            None => sound.set_loop(Loop::Siren, 0.0),
        }

        // Dropship in its landing, bombers in the opening of BLACKSTORM.
        let lv2 = self.arrival.active;
        let (ship, thrust) = if lv2 { self.arrival.engine() } else { self.cinematic.engine() };
        if let Some((ship, power)) = self.insertion.engine(sound.listener) {
            // The chop of the blades: the same engine, slower.
            sound.set_loop_at(Loop::Engine, ship, 1.2 * power * level, 26.0, 0.62);
        } else if let Some((at, power, pitch)) = self.assault.engine(sound.listener) {
            sound.set_loop_at(Loop::Engine, at, power * level, 60.0, pitch);
        } else if let Some((at, thrust)) = self.jets.engine(sound.listener).filter(|j| self.vehicles.engine(sound.listener).map_or(true, |v| j.0.distance(sound.listener) < v.0.distance(sound.listener) * 2.0)) {
            // Jets carry much farther than rotors.
            sound.set_loop_at(Loop::Engine, at, 1.3 * thrust * level, 85.0, 1.55);
        } else if let Some((at, power, boat)) = self.vehicles.engine(sound.listener) {
            let (gain, pitch) = if boat { (0.75, 1.0 + 0.55 * power) } else { (1.2, 0.35 + 0.27 * power) };
            sound.set_loop_at(Loop::Engine, at, gain * power * level, 24.0, pitch);
        } else if self.cinematic.active || lv2 {
            sound.set_loop_at(Loop::Engine, ship, 1.1 * thrust * level, 30.0, 0.8 + 0.3 * thrust);
        } else {
            sound.set_loop(Loop::Engine, if self.storm.active { 0.22 * level } else { 0.0 });
        }
        let airborne = self.cinematic.active && self.cinematic.airborne() || self.arrival.airborne();
        if std::mem::replace(&mut sound.airborne, airborne) && (self.cinematic.active || lv2) && !airborne {
            sound.play(Sfx::Boom, ship);
        }

        let strikes = self.storm.strikes;
        if std::mem::replace(&mut sound.strikes, strikes) != strikes {
            sound.play(Sfx::Thunder, self.storm.last_strike());
        }

        sound.flame_timer = (sound.flame_timer - dt).max(0.0);
        let flame = if sound.flame_timer > 0.0 && !paused { 0.75 } else { 0.0 };
        sound.set_loop_at(Loop::Flame, self.player.eye_world_pos(), flame, 10.0, 1.0);
        if paused {
            return;
        }

        // The tracker beeps once per sweep, higher as the contact gets closer.
        let sweep = (self.elapsed / hud::SWEEP) as u32;
        if std::mem::replace(&mut sound.sweep, sweep) != sweep && !scripted {
            if let Some(d) = hud::closest_motion(&self.contacts) {
                let near = 1.0 - d / hud::TRACKER_RANGE;
                sound.play_as(Sfx::Blip, sound.listener, 0.45 + 0.55 * near, 0.8 + 0.7 * near);
            }
        }

        let step = if matches!(map, MapId::NeonCity | MapId::Carrier) { Sfx::StepHard } else { Sfx::StepDirt };
        // Each half turn of the gait puts one foot down.
        let foot_down = |before: f32, now: f32| (before / std::f32::consts::PI).floor() != (now / std::f32::consts::PI).floor();
        let phase = self.player.walk_phase;
        let before = std::mem::replace(&mut sound.player_phase, phase);
        if self.player.alive && self.player.is_moving && self.player.dash_timer <= 0.0 && foot_down(before, phase) {
            sound.play(step, on_ground(self.player.position));
        }
        sound.ally_phases.resize(self.allies.allies.len(), 0.0);
        for (i, ally) in self.allies.allies.iter().enumerate() {
            let before = std::mem::replace(&mut sound.ally_phases[i], ally.walk_phase);
            if foot_down(before, ally.walk_phase) {
                sound.play_as(step, on_ground(ally.pos), 0.7, 1.0);
            }
        }

        let reloading = self.player.is_reloading();
        if reloading && !sound.reloading {
            sound.play(Sfx::Reload, self.player.eye_world_pos());
        }
        sound.reloading = reloading;

        if let Some((kind, pos)) = self.zombies.last_attack.take() {
            sound.play_as(voices(kind, map)[1], on_ground(pos), 1.0, body_pitch(kind));
        }
        // One random hostile speaks at a time, more often in a crowd.
        sound.idle_timer -= dt;
        if sound.idle_timer <= 0.0 && !scripted {
            let crowd = self.zombies.alive_count() as f32;
            sound.idle_timer = (0.35 + 0.9 * sound.rand01()) * (1.0 + 6.0 / (crowd + 1.0));
            let pick = sound.rand01();
            if let Some((kind, pos)) = self.zombies.near(pick, self.player.position, IDLE_RANGE) {
                sound.play_as(voices(kind, map)[0], on_ground(pos), 1.0, body_pitch(kind));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pan_follows_the_side_with_constant_power() {
        let [l, r] = pan(Vec3::new(10.0, 0.0, 0.0), Vec3::X);
        assert!(r > 2.0 * l && (l * l + r * r - 1.0).abs() < 1e-5);
        let [l, r] = pan(Vec3::ZERO, Vec3::X);
        assert!((l - r).abs() < 1e-5);
    }

    #[test]
    fn far_sounds_and_repeats_are_dropped() {
        let mut s = Soundscape::new();
        s.play(Sfx::StepDirt, Vec3::new(200.0, 0.0, 0.0));
        assert_eq!(s.started[Sfx::StepDirt as usize], 0);
        (0..9).for_each(|_| s.play(Sfx::Rifle, Vec3::ZERO));
        assert_eq!(s.started[Sfx::Rifle as usize], PER_FRAME);
    }

    #[test]
    fn hostiles_use_the_voice_of_their_species() {
        assert_eq!(voices(ZombieKind::Runner, MapId::AlienHive)[0], Sfx::XenoIdle);
        assert_eq!(voices(ZombieKind::Runner, MapId::EarthOutpost)[0], Sfx::ZombieIdle);
        assert_eq!(voices(ZombieKind::Rex, MapId::NeonCity)[2], Sfx::BeastDeath);
        assert_eq!(voices(ZombieKind::Walker, MapId::Blackstorm)[1], Sfx::MachineAttack);
    }
}
