use glam::{Vec2, Vec3};
use rand::Rng;

use crate::game::models::terrain_height;
use toaster_engine::renderer::Renderer;
use toaster_engine::spatial::SpatialGrid;
use toaster_engine::types::CreatureInstance;
use crate::game::ids::MapId;
use crate::game::content::CreatureId;
use crate::game::ballistics::{self, Zone};
use crate::game::nav::Nav;
use crate::game::soldier::{self, Outfit, SoldierPose};
use crate::game::weapons::WeaponKind;
use crate::game::world::{cell_for, Surface, World};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ZombieKind {
    Shambler,
    Runner,
    Brute,
    Warrior,
    Raptor,
    Rex,
    Squid,
    Android,
    Juggernaut,
    Sentinel,
    Walker,
    /// Human with a rifle: stops and shoots when it sees somebody.
    Soldier,
}

impl ZombieKind {
    /// Rig drawn by the beast pipeline, if this kind is not a classic zombie / xenomorph.
    pub fn beast(self) -> Option<CreatureId> {
        match self {
            Self::Raptor => Some(CreatureId::Raptor),
            Self::Rex => Some(CreatureId::Rex),
            Self::Squid => Some(CreatureId::Squid),
            Self::Android => Some(CreatureId::Android),
            Self::Juggernaut => Some(CreatureId::Juggernaut),
            Self::Sentinel => Some(CreatureId::Sentinel),
            Self::Walker => Some(CreatureId::Walker),
            _ => None,
        }
    }

    /// Drawn as a xenomorph instead of an infected human on this map.
    pub fn is_xeno(self, map: MapId) -> bool {
        let infected = map == MapId::Refinery && self == Self::Shambler;
        matches!(map, MapId::AlienHive | MapId::Refinery) && !infected && self.beast().is_none()
    }

    /// Machines spark instead of bleeding.
    pub fn is_machine(self) -> bool {
        matches!(self, Self::Android | Self::Juggernaut | Self::Sentinel | Self::Walker)
    }

    /// Large hostiles that shake the camera on death.
    pub fn is_heavy(self) -> bool {
        matches!(self, Self::Brute | Self::Rex | Self::Squid | Self::Juggernaut | Self::Walker)
    }
}

/// Static per-kind tuning. The same kind can be a different species per map.
struct Profile {
    hp: f32,
    speed: (f32, f32),
    radius: f32,
    damage: f32,
    scale: (f32, f32),
    /// Gait phase advance per metre travelled.
    anim_rate: f32,
    /// Seconds between melee hits.
    cooldown: f32,
    knockback: f32,
    /// Health-bar anchor height above the ground (unscaled).
    head_h: f32,
}

#[rustfmt::skip]
fn profile(map: MapId, kind: ZombieKind) -> Profile {
    use ZombieKind::*;
    let map = if kind.is_xeno(map) { MapId::AlienHive } else { map };
    let (hp, speed, radius, damage, scale, head_h) = match (map, kind) {
        // LV-426: drone, bipedal warrior, quadruped runner, praetorian
        (MapId::AlienHive, Shambler) => (55.0, (2.60, 3.20), 0.48, 11.0, (0.96, 1.08), 1.92),
        (MapId::AlienHive, Warrior) => (92.0, (3.10, 3.70), 0.56, 15.0, (1.14, 1.22), 2.15),
        (MapId::AlienHive, Runner) => (44.0, (5.05, 5.75), 0.46, 10.0, (0.92, 1.04), 1.18),
        (MapId::AlienHive, Brute) => (245.0, (2.10, 2.65), 0.85, 28.0, (1.58, 1.72), 2.75),
        (_, Shambler) => (55.0, (2.25, 2.85), 0.48, 11.0, (0.96, 1.08), 1.88),
        (_, Warrior) => (85.0, (2.85, 3.35), 0.54, 14.0, (1.12, 1.20), 2.08),
        (_, Runner) => (36.0, (4.35, 5.15), 0.42, 8.5, (0.88, 0.98), 1.72),
        (_, Brute) => (175.0, (1.75, 2.20), 0.76, 22.0, (1.38, 1.52), 2.45),
        // Lost Valley: young and grown raptors in the same pack
        (MapId::Jungle, Raptor) => (52.0, (5.4, 6.6), 0.52, 12.0, (0.72, 1.32), 1.65),
        // NEON SQUARE beasts
        (_, Raptor) => (48.0, (5.6, 6.4), 0.50, 12.0, (0.95, 1.10), 1.65),
        (_, Rex) => (420.0, (2.6, 3.1), 1.25, 34.0, (2.20, 2.45), 3.70),
        (_, Squid) => (140.0, (2.0, 2.5), 1.00, 18.0, (1.20, 1.40), 3.10),
        // BLACKSTORM machine evolution
        (_, Android) => (60.0, (2.6, 3.0), 0.46, 12.0, (1.00, 1.06), 1.95),
        (_, Juggernaut) => (230.0, (1.9, 2.3), 0.80, 26.0, (1.32, 1.42), 2.60),
        (_, Sentinel) => (70.0, (5.0, 5.8), 0.60, 14.0, (1.00, 1.10), 2.40),
        (_, Soldier) => (58.0, (3.5, 4.3), 0.42, 5.5, (0.99, 1.01), 1.98),
        (_, Walker) => (900.0, (1.7, 2.0), 2.40, 45.0, (1.00, 1.10), 4.20),
    };
    let (anim_rate, cooldown, knockback) = match kind {
        Runner => (3.0, 0.65, 5.2),
        Warrior => (2.45, 0.78, 3.0),
        Brute => (1.55, 1.15, 1.8),
        Shambler => (2.15, 0.90, 3.8),
        Raptor => (2.6, 0.60, 4.0),
        Rex => (1.1, 1.40, 0.6),
        Squid => (1.8, 0.95, 1.5),
        Android => (2.3, 0.85, 3.0),
        Juggernaut => (1.7, 1.20, 1.0),
        Sentinel => (1.6, 0.70, 4.5),
        Walker => (0.75, 1.60, 0.2),
        Soldier => (1.9, 0.12, 1.2),
    };
    Profile { hp, speed, radius, damage, scale, anim_rate, cooldown, knockback, head_h }
}

/// Somebody the hostiles hunt.
#[derive(Copy, Clone, Debug)]
pub struct Prey {
    pub pos: Vec2,
    pub radius: f32,
}

/// How far a soldier shoots, and how many of them fight at once.
const RIFLE_RANGE: f32 = 36.0;
const MAX_SOLDIERS: u32 = 32;
/// Chance that a bullet hits somebody next to the muzzle; it falls with the distance.
const RIFLE_LUCK: f32 = 0.20;

/// A bullet fired by a hostile; whoever it hits is in `bites`.
#[derive(Copy, Clone, Debug)]
pub struct EnemyShot {
    pub muzzle: Vec3,
    pub end: Vec3,
}

/// A melee hit on `Prey` number `prey`.
#[derive(Copy, Clone, Debug)]
pub struct Bite {
    pub prey: usize,
    pub damage: f32,
}

#[derive(Copy, Clone, Debug)]
pub struct BulletHit {
    pub pos: Vec3,
    pub killed: bool,
    pub kind: ZombieKind,
    pub zone: Zone,
}

/// Structure-of-Arrays (SoA) zombie storage for L1/L2 cache locality and SIMD auto-vectorization.
/// Hot physics/steering fields are kept in tightly packed parallel arrays separate from warm
/// gameplay/render attributes. Alive zombies have `death_timer[i] < 0.0` (typically `-1.0`);
/// collapsing corpses have `death_timer[i] >= 0.0` (avoids `Option<f32>` 8-byte padding).
pub struct ZombieManager {
    // Hot physics/steering arrays
    pos_x: Vec<f32>,
    pos_z: Vec<f32>,
    vel_x: Vec<f32>,
    vel_z: Vec<f32>,
    radius: Vec<f32>,
    speed: Vec<f32>,
    yaw: Vec<f32>,
    hp: Vec<f32>,
    max_hp: Vec<f32>,
    death_timer: Vec<f32>,

    // Warm gameplay/render arrays
    kind: Vec<ZombieKind>,
    damage: Vec<f32>,
    scale: Vec<f32>,
    tint_var: Vec<f32>,
    walk_phase: Vec<f32>,
    hit_flash: Vec<f32>,
    attack_cooldown: Vec<f32>,
    /// Seconds a soldier keeps its position to shoot.
    hold_fire: Vec<f32>,

    alive_cached: u32,

    pub map_id: MapId,
    pub grid: SpatialGrid,
    /// Set when entries were added or removed outside `update`'s own rebuild.
    grid_stale: bool,
    pub wave: u32,
    pub kills: u32,
    pub spawn_timer: f32,
    pub to_spawn: u32,
    pub total_wave_zombies: u32,
    pub wave_pause: f32,
    /// Waves wait for an event of the map.
    pub hold: bool,
    /// A hostile that struck somebody in the last update.
    pub last_attack: Option<(ZombieKind, Vec2)>,
    /// Bullets fired in the last update.
    pub shots: Vec<EnemyShot>,
}

impl Default for ZombieManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ZombieManager {
    const CORPSE_LIFETIME: f32 = 2.6;
    const INITIAL_CAPACITY: usize = 256;

    pub fn new() -> Self {
        let cap = Self::INITIAL_CAPACITY;
        let mut mgr = Self {
            pos_x: Vec::with_capacity(cap),
            pos_z: Vec::with_capacity(cap),
            vel_x: Vec::with_capacity(cap),
            vel_z: Vec::with_capacity(cap),
            radius: Vec::with_capacity(cap),
            speed: Vec::with_capacity(cap),
            yaw: Vec::with_capacity(cap),
            hp: Vec::with_capacity(cap),
            max_hp: Vec::with_capacity(cap),
            death_timer: Vec::with_capacity(cap),

            kind: Vec::with_capacity(cap),
            damage: Vec::with_capacity(cap),
            scale: Vec::with_capacity(cap),
            tint_var: Vec::with_capacity(cap),
            walk_phase: Vec::with_capacity(cap),
            hit_flash: Vec::with_capacity(cap),
            attack_cooldown: Vec::with_capacity(cap),
            hold_fire: Vec::with_capacity(cap),

            alive_cached: 0,

            map_id: MapId::EarthOutpost,
            grid: SpatialGrid::new(2.5),
            grid_stale: true,
            wave: 0,
            kills: 0,
            spawn_timer: 0.0,
            to_spawn: 0,
            total_wave_zombies: 0,
            wave_pause: 0.0,
            hold: false,
            last_attack: None,
            shots: Vec::with_capacity(32),
        };
        mgr.start_next_wave();
        mgr
    }

    pub fn set_map(&mut self, world: &World) {
        self.map_id = world.map_id;
        self.grid = SpatialGrid::new(cell_for(world.arena_half_size, 2.5));
        self.reset();
    }

    pub fn reset(&mut self) {
        self.pos_x.clear();
        self.pos_z.clear();
        self.vel_x.clear();
        self.vel_z.clear();
        self.radius.clear();
        self.speed.clear();
        self.yaw.clear();
        self.hp.clear();
        self.max_hp.clear();
        self.death_timer.clear();

        self.kind.clear();
        self.damage.clear();
        self.scale.clear();
        self.tint_var.clear();
        self.walk_phase.clear();
        self.hit_flash.clear();
        self.attack_cooldown.clear();
        self.hold_fire.clear();
        self.shots.clear();

        self.alive_cached = 0;

        self.grid.clear();
        self.grid_stale = true;
        self.wave = 0;
        self.kills = 0;
        self.spawn_timer = 0.0;
        self.to_spawn = 0;
        self.total_wave_zombies = 0;
        self.wave_pause = 0.0;
        self.hold = false;
        self.start_next_wave();
    }

    #[inline]
    fn swap_remove_zombie(&mut self, idx: usize) {
        if self.death_timer[idx] < 0.0 {
            self.alive_cached = self.alive_cached.saturating_sub(1);
        }
        self.pos_x.swap_remove(idx);
        self.pos_z.swap_remove(idx);
        self.vel_x.swap_remove(idx);
        self.vel_z.swap_remove(idx);
        self.radius.swap_remove(idx);
        self.speed.swap_remove(idx);
        self.yaw.swap_remove(idx);
        self.hp.swap_remove(idx);
        self.max_hp.swap_remove(idx);
        self.death_timer.swap_remove(idx);

        self.kind.swap_remove(idx);
        self.damage.swap_remove(idx);
        self.scale.swap_remove(idx);
        self.tint_var.swap_remove(idx);
        self.walk_phase.swap_remove(idx);
        self.hit_flash.swap_remove(idx);
        self.attack_cooldown.swap_remove(idx);
        self.hold_fire.swap_remove(idx);
    }

    #[inline]
    pub fn alive_count(&self) -> u32 {
        self.alive_cached
    }

    #[inline]
    pub fn remaining_in_wave(&self) -> u32 {
        self.alive_count() + self.to_spawn
    }

    /// Zero-allocation iterator helper invoking `f(head_world_pos, hp_ratio)` for every
    /// alive zombie that has taken damage.
    #[inline]
    pub fn for_each_damaged(&self, mut f: impl FnMut(Vec3, f32)) {
        let len = self.death_timer.len();
        for i in 0..len {
            if self.death_timer[i] >= 0.0 {
                continue;
            }
            let max_hp = self.max_hp[i];
            let hp = self.hp[i];
            if hp >= max_hp - 0.1 {
                continue;
            }
            let x = self.pos_x[i];
            let z = self.pos_z[i];
            let h = profile(self.map_id, self.kind[i]).head_h;
            let head_pos = Vec3::new(x, terrain_height(x, z) + h, z);
            let hp_ratio = (hp / max_hp.max(0.001)).clamp(0.0, 1.0);
            f(head_pos, hp_ratio);
        }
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

    /// Debug console: spawns `n` extra hostiles of the current wave mix at the arena edge.
    pub fn debug_spawn(&mut self, n: u32, world: &World, player_pos: Vec2) {
        for _ in 0..n {
            self.spawn_one(world, player_pos);
        }
    }

    /// Frame a live hostile in its own forward/right basis, even on sloping terrain.
    pub fn portrait(&self, index: usize) -> Option<(Vec3, Vec3)> {
        let i = self.death_timer.iter().enumerate().filter(|(_, t)| **t < 0.0).nth(index)?.0;
        let (x, z) = (self.pos_x[i], self.pos_z[i]);
        let (sin, cos) = self.yaw[i].sin_cos();
        let fwd = Vec3::new(sin, 0.0, cos);
        let right = Vec3::new(cos, 0.0, -sin);
        let scale = self.scale[i];
        let runner = self.kind[i].is_xeno(self.map_id) && self.kind[i] == ZombieKind::Runner;
        let beast = self.kind[i].beast().is_some();
        let head = profile(self.map_id, self.kind[i]).head_h;
        let height = if runner { 0.61 } else if beast { head * 0.55 } else { 1.04 };
        let reach = if beast { (head / 1.9).max(1.0) } else { 1.0 };
        let target = Vec3::new(x, terrain_height(x, z) + height * scale, z);
        Some((target + (fwd * 2.05 + right * 1.16 + Vec3::Y * 0.38) * scale * reach, target))
    }

    fn spawn_one(&mut self, world: &World, player_pos: Vec2) {
        let mut rng = rand::thread_rng();
        let mut pos = if self.map_id == MapId::Refinery {
            // The first wave comes out of the containers; later ones also over the crater rim.
            let n = if self.wave == 1 { crate::game::world::refinery::BREACHES } else { world.spawn_points.len() };
            world.spawn_points[rng.gen_range(0..n)] + Vec2::new(rng.gen_range(-0.7..0.7), rng.gen_range(-0.7..0.7))
        } else if world.spawn_points.is_empty() {
            let angle = rng.gen_range(0.0..std::f32::consts::TAU);
            let dist = world.arena_half_size * rng.gen_range(0.77..0.93);
            Vec2::new(angle.cos() * dist, angle.sin() * dist)
        } else {
            // Prefer entry points away from the player (on big maps, at walking distance), jittered across the street width.
            let n = world.spawn_points.len();
            let mut best = world.spawn_points[rng.gen_range(0..n)];
            let big = world.arena_half_size > 60.0;
            let score = |p: Vec2| {
                let d = p.distance(player_pos);
                if big { -(d - 56.0).abs() } else { d }
            };
            for _ in 0..if big { 5 } else { 2 } {
                let cand = world.spawn_points[rng.gen_range(0..n)];
                if score(cand) > score(best) {
                    best = cand;
                }
            }
            let lateral = Vec2::new(best.y, best.x).normalize_or(Vec2::X);
            best + lateral * rng.gen_range(-6.0..6.0) - best.normalize_or(Vec2::Y) * rng.gen_range(0.0..4.0)
        };

        // Make sure we never pop directly on top of the player if they camp the edge.
        if world.spawn_points.is_empty() && (pos - player_pos).length() < 20.0 {
            let away = (pos - player_pos).normalize_or(Vec2::X);
            pos = player_pos + away * 32.0;
        }
        pos = world.resolve_circle(pos, 0.75);

        let kind = match self.map_id {
            MapId::AlienHive => match self.wave {
                // Immediately showcase Drones, Bipedal Warriors, and 4-legged Runners on Wave 1!
                1 => {
                    let roll: f32 = rng.gen();
                    if roll < 0.40 {
                        ZombieKind::Shambler
                    } else if roll < 0.72 {
                        ZombieKind::Warrior
                    } else {
                        ZombieKind::Runner
                    }
                }
                // Introduce giant Praetorians by Wave 2.
                2 => {
                    let roll: f32 = rng.gen();
                    if roll < 0.14 {
                        ZombieKind::Brute
                    } else if roll < 0.42 {
                        ZombieKind::Warrior
                    } else if roll < 0.70 {
                        ZombieKind::Runner
                    } else {
                        ZombieKind::Shambler
                    }
                }
                _ => {
                    let brute_chance = (0.14 + (self.wave as f32 - 2.0) * 0.025).min(0.24);
                    let warrior_chance = 0.28;
                    let runner_chance = (0.28 + (self.wave as f32 - 2.0) * 0.015).min(0.34);
                    let roll: f32 = rng.gen();
                    if roll < brute_chance {
                        ZombieKind::Brute
                    } else if roll < brute_chance + warrior_chance {
                        ZombieKind::Warrior
                    } else if roll < brute_chance + warrior_chance + runner_chance {
                        ZombieKind::Runner
                    } else {
                        ZombieKind::Shambler
                    }
                }
            },
            MapId::Blackstorm => {
                // The machines evolve: humanoids, war frames, hunter-seekers, siege walkers.
                let w = self.wave as f32;
                let (walker, sentinel, jugg) = match self.wave {
                    1 => (0.0, 0.0, 0.0),
                    2 => (0.0, 0.0, 0.25),
                    3 => (0.0, 0.45, 0.25),
                    4 => (0.08, 0.55, 0.25),
                    _ => ((0.12 + (w - 5.0) * 0.02).min(0.18), 0.58, 0.22),
                };
                let roll: f32 = rng.gen();
                if roll < walker {
                    ZombieKind::Walker
                } else if roll < walker + sentinel {
                    ZombieKind::Sentinel
                } else if roll < walker + sentinel + jugg {
                    ZombieKind::Juggernaut
                } else {
                    ZombieKind::Android
                }
            }
            MapId::NeonCity => {
                // Zombies first, then raptor packs, land squids and finally the rex.
                let w = self.wave as f32;
                let rex = if self.wave >= 4 { (0.06 + (w - 4.0) * 0.02).min(0.14) } else { 0.0 };
                let squid = if self.wave >= 3 { (0.12 + (w - 3.0) * 0.02).min(0.2) } else { 0.0 };
                let raptor = if self.wave >= 2 { (0.22 + (w - 2.0) * 0.02).min(0.3) } else { 0.0 };
                let runner = 0.28;
                let roll: f32 = rng.gen();
                if roll < rex {
                    ZombieKind::Rex
                } else if roll < rex + squid {
                    ZombieKind::Squid
                } else if roll < rex + squid + raptor {
                    ZombieKind::Raptor
                } else if roll < rex + squid + raptor + runner {
                    ZombieKind::Runner
                } else {
                    ZombieKind::Shambler
                }
            }
            // Contaminated staff first, then what grew in the containers.
            MapId::Refinery => {
                let w = self.wave as f32;
                let brute = if self.wave >= 3 { (0.06 + 0.02 * w).min(0.18) } else { 0.0 };
                let (warrior, runner) = ((0.08 + 0.06 * w).min(0.30), (0.12 + 0.05 * w).min(0.30));
                let roll: f32 = rng.gen();
                if roll < brute {
                    ZombieKind::Brute
                } else if roll < brute + warrior {
                    ZombieKind::Warrior
                } else if roll < brute + warrior + runner {
                    ZombieKind::Runner
                } else {
                    ZombieKind::Shambler
                }
            }
            // Raptor packs, then the rex.
            MapId::Jungle => {
                let rex = match self.wave {
                    1 => 0.0,
                    w => (0.03 + 0.025 * (w as f32 - 1.0)).min(0.14),
                };
                if rng.gen::<f32>() < rex { ZombieKind::Rex } else { ZombieKind::Raptor }
            }
            // The frozen crew, then the thing they dug up.
            MapId::Antarctica => {
                let w = self.wave as f32;
                let squid = if self.wave >= 2 { (0.05 + 0.025 * w).min(0.18) } else { 0.0 };
                let brute = if self.wave >= 3 { (0.04 + 0.02 * w).min(0.16) } else { 0.0 };
                let runner = (0.12 + 0.06 * w).min(0.38);
                let roll: f32 = rng.gen();
                if roll < squid {
                    ZombieKind::Squid
                } else if roll < squid + brute {
                    ZombieKind::Brute
                } else if roll < squid + brute + runner {
                    ZombieKind::Runner
                } else {
                    ZombieKind::Shambler
                }
            }
            MapId::Fortress => ZombieKind::Soldier,
            MapId::EarthOutpost | MapId::Carrier => match self.wave {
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
            },
        };

        self.spawn_kind(pos, player_pos, kind, &mut rng);
    }

    /// Sandbox lineup on the open approach to the player. Use the normal instance path.
    pub fn lineup(&mut self, player: Vec2) {
        use rand::{SeedableRng, rngs::StdRng};
        let mut rng = StdRng::seed_from_u64(426);
        let kinds: &[ZombieKind] = match self.map_id {
            MapId::NeonCity => &[ZombieKind::Shambler, ZombieKind::Raptor, ZombieKind::Squid, ZombieKind::Rex],
            MapId::Blackstorm => &[ZombieKind::Android, ZombieKind::Juggernaut, ZombieKind::Sentinel, ZombieKind::Walker],
            MapId::Jungle => &[ZombieKind::Raptor, ZombieKind::Raptor, ZombieKind::Raptor, ZombieKind::Rex],
            MapId::Antarctica => &[ZombieKind::Shambler, ZombieKind::Runner, ZombieKind::Brute, ZombieKind::Squid],
            MapId::Fortress => &[ZombieKind::Soldier; 4],
            _ => &[ZombieKind::Shambler, ZombieKind::Runner, ZombieKind::Brute, ZombieKind::Warrior],
        };
        let spacing = match self.map_id {
            MapId::NeonCity => 5.0,
            MapId::Jungle => 4.5,
            MapId::Antarctica => 4.0,
            MapId::Blackstorm => 6.0,
            _ => 3.0,
        };
        for (i, &kind) in kinds.iter().enumerate() {
            let pos = player + Vec2::new((i as f32 - 1.5) * spacing, 6.0);
            self.spawn_kind(pos, player, kind, &mut rng);
        }
    }

    fn spawn_kind(&mut self, pos: Vec2, player_pos: Vec2, kind: ZombieKind, rng: &mut impl Rng) {
        let hp_scale = 1.0 + (self.wave.saturating_sub(1) as f32) * 0.08;
        let pr = profile(self.map_id, kind);
        let (hp, speed, radius, damage, scale) = (
            pr.hp * hp_scale,
            rng.gen_range(pr.speed.0..pr.speed.1),
            pr.radius,
            pr.damage,
            rng.gen_range(pr.scale.0..pr.scale.1),
        );

        let to_player = (player_pos - pos).normalize_or(Vec2::Y);
        self.pos_x.push(pos.x);
        self.pos_z.push(pos.y);
        self.vel_x.push(0.0);
        self.vel_z.push(0.0);
        self.radius.push(radius);
        self.speed.push(speed);
        self.yaw.push(to_player.x.atan2(to_player.y));
        self.hp.push(hp);
        self.max_hp.push(hp);
        self.death_timer.push(-1.0);

        self.kind.push(kind);
        self.damage.push(damage);
        self.scale.push(scale);
        self.tint_var.push(rng.gen_range(0.86..1.14));
        self.walk_phase.push(rng.gen_range(0.0..std::f32::consts::TAU));
        self.hit_flash.push(0.0);
        self.attack_cooldown.push(rng.gen_range(0.0..0.3));
        self.hold_fire.push(0.0);

        self.alive_cached += 1;
        self.grid_stale = true;
    }

    /// Indexes the alive zombies at their current positions.
    fn rebuild_grid(&mut self) {
        self.grid.clear();
        for i in 0..self.death_timer.len() {
            if self.death_timer[i] < 0.0 {
                self.grid.insert(i, Vec2::new(self.pos_x[i], self.pos_z[i]));
            }
        }
        self.grid.finalize();
        self.grid_stale = false;
    }

    /// Updates spawning, SpatialGrid rebuild, steering + separation, collision resolution,
    /// and corpse collapse timers. Each hostile hunts the closest of `prey`; hits go to `bites`.
    pub fn update(
        &mut self,
        dt: f32,
        player_pos: Vec2,
        prey: &[Prey],
        world: &World,
        nav: &Nav,
        bites: &mut Vec<Bite>,
    ) {
        self.last_attack = None;
        self.shots.clear();
        bites.clear();
        // Wave spawning cadence scales up so huge hordes flood in smoothly.
        if self.hold {
            // Nothing comes yet.
        } else if self.to_spawn > 0 {
            self.spawn_timer -= dt;
            let spawn_interval = (0.55 / (1.0 + (self.wave as f32 - 1.0) * 0.65)).max(0.055);
            let max_per_frame = 4;
            let mut spawned = 0;
            while self.spawn_timer <= 0.0 && self.to_spawn > 0 && spawned < max_per_frame {
                if self.map_id == MapId::Fortress && self.alive_cached >= MAX_SOLDIERS {
                    self.spawn_timer = 0.5;
                    break;
                }
                self.spawn_one(world, player_pos);
                self.to_spawn -= 1;
                self.spawn_timer += spawn_interval;
                spawned += 1;
            }
        } else if self.alive_count() == 0 && !prey.is_empty() {
            if self.wave_pause <= 0.0 {
                self.wave_pause = 2.6;
            } else {
                self.wave_pause -= dt;
                if self.wave_pause <= 0.0 {
                    self.start_next_wave();
                }
            }
        }

        // The grid from the end of the previous tick stays valid unless zombies were added since.
        // Zombies killed since then are skipped by their `death_timer`.
        if self.grid_stale {
            self.rebuild_grid();
        }
        let len = self.death_timer.len();

        // Compute steering & separation forces over tightly packed SoA slices.
        let blend = 1.0 - (-8.0 * dt).exp();
        let yaw_blend = (10.0 * dt).min(1.0);
        for i in 0..len {
            let death_t = self.death_timer[i];
            if death_t >= 0.0 {
                self.death_timer[i] = death_t + dt;
                self.hit_flash[i] = (self.hit_flash[i] - dt * 5.0).max(0.0);
                continue;
            }

            let px = self.pos_x[i];
            let pz = self.pos_z[i];
            let pos = Vec2::new(px, pz);
            let radius = self.radius[i];
            let speed = self.speed[i];
            let kind = self.kind[i];
            let damage = self.damage[i];

            self.hit_flash[i] = (self.hit_flash[i] - dt * 5.5).max(0.0);
            self.attack_cooldown[i] = (self.attack_cooldown[i] - dt).max(0.0);

            // O(1) spatial grid neighbor query for crowd separation
            let sep_radius = radius * 2.35;
            let mut sep_x = 0.0_f32;
            let mut sep_z = 0.0_f32;
            self.grid.for_each_in_radius(pos, sep_radius, |j| {
                if j == i || j >= len || self.death_timer[j] >= 0.0 {
                    return;
                }
                let dx = px - self.pos_x[j];
                let dz = pz - self.pos_z[j];
                let min_dist = radius + self.radius[j];
                let dist_sq = dx * dx + dz * dz;
                if dist_sq > 1e-6 && dist_sq < min_dist * min_dist {
                    let dist = dist_sq.sqrt();
                    let factor = ((min_dist - dist) / min_dist) * (4.5 / dist);
                    sep_x += dx * factor;
                    sep_z += dz * factor;
                } else if dist_sq <= 1e-6 {
                    let angle = i as f32;
                    sep_x += angle.cos() * 0.5;
                    sep_z += angle.sin() * 0.5;
                }
            });

            let mut target = None;
            let mut best = f32::INFINITY;
            for (k, p) in prey.iter().enumerate() {
                let d2 = p.pos.distance_squared(pos);
                if d2 < best {
                    (target, best) = (Some(k), d2);
                }
            }
            let target_pos = target.map_or(pos, |k| prey[k].pos);
            let dist_to_target = best.sqrt();
            let dir_to_target = (target_pos - pos).normalize_or(Vec2::Y);

            let mut aiming = false;
            if kind == ZombieKind::Soldier {
                self.hold_fire[i] = (self.hold_fire[i] - dt).max(0.0);
                if let Some(k) = target.filter(|_| dist_to_target < RIFLE_RANGE && self.attack_cooldown[i] <= 0.0) {
                    self.shoot_rifle(i, pos, k, target_pos, world, bites);
                }
                aiming = self.hold_fire[i] > 0.0;
            }

            let seek_vel = if aiming {
                Vec2::ZERO
            } else if target.is_some() {
                nav.hunt(pos, target_pos) * speed
            } else {
                // Slow dramatic milling when nobody is left
                let wander = (self.walk_phase[i] * 0.25).sin();
                Vec2::new(wander.cos(), wander.sin()) * (speed * 0.28)
            };

            let desired_vel = seek_vel + Vec2::new(sep_x, sep_z) * (speed * 0.55);
            let cur_vel = Vec2::new(self.vel_x[i], self.vel_z[i]);
            let vel = cur_vel.lerp(desired_vel, blend);
            let max_speed = speed * 1.3;
            let vel_len_sq = vel.length_squared();
            let clamped_vel = if vel_len_sq > max_speed * max_speed {
                vel * (max_speed / vel_len_sq.sqrt())
            } else {
                vel
            };

            let new_pos = world.resolve_circle(pos + clamped_vel * dt, radius);
            self.vel_x[i] = clamped_vel.x;
            self.vel_z[i] = clamped_vel.y;
            self.pos_x[i] = new_pos.x;
            self.pos_z[i] = new_pos.y;

            let move_speed = clamped_vel.length();
            let pr = profile(self.map_id, kind);
            let anim_rate = pr.anim_rate;
            self.walk_phase[i] += dt * move_speed.max(0.5) * anim_rate;

            let face_dir = if dist_to_target < 5.0 || aiming {
                dir_to_target
            } else if move_speed > 0.25 {
                clamped_vel / move_speed
            } else {
                dir_to_target
            };
            let target_yaw = face_dir.x.atan2(face_dir.y);
            self.yaw[i] = lerp_angle(self.yaw[i], target_yaw, yaw_blend);

            // Melee attack check
            if let Some(k) = target.filter(|&k| kind != ZombieKind::Soldier && dist_to_target <= radius + prey[k].radius + 0.42 && self.attack_cooldown[i] <= 0.0) {
                bites.push(Bite { prey: k, damage });
                self.attack_cooldown[i] = pr.cooldown;
                self.last_attack = Some((kind, new_pos));
            }
        }

        // Despawn fully decayed corpses in O(1) each via swap_remove
        let mut i = 0;
        while i < self.death_timer.len() {
            if self.death_timer[i] >= Self::CORPSE_LIFETIME {
                self.swap_remove_zombie(i);
            } else {
                i += 1;
            }
        }

        // Re-sync grid after movement & removals so bullet raycasts right after update stay exact.
        self.rebuild_grid();
    }

    /// Soldier `i` fires at prey `k` if no wall is in between.
    fn shoot_rifle(&mut self, i: usize, pos: Vec2, k: usize, target: Vec2, world: &World, bites: &mut Vec<Bite>) {
        let mut rng = rand::thread_rng();
        let on_ground = |p: Vec2| Vec3::new(p.x, terrain_height(p.x, p.y), p.y);
        let d = target - pos;
        let muzzle = soldier::muzzle_world(on_ground(pos), d.x.atan2(d.y), WeaponKind::AssaultRifle);
        let chest = on_ground(target) + Vec3::Y * 1.2;
        let to = chest - muzzle;
        let range = to.length().max(0.1);
        if matches!(world.trace(muzzle, to / range, range - 0.6), Some((_, Surface::Wall))) {
            self.hold_fire[i] = 0.0;
            self.attack_cooldown[i] = 0.35;
            return;
        }
        let hit = rng.gen::<f32>() < RIFLE_LUCK * (1.0 - range / 60.0).max(0.1);
        let end = if hit {
            bites.push(Bite { prey: k, damage: self.damage[i] });
            chest
        } else {
            let mut off = || rng.gen_range(-1.3..1.3_f32);
            muzzle + (to + Vec3::new(off(), off() * 0.7 + 0.3, off())) * 1.25
        };
        self.shots.push(EnemyShot { muzzle, end });
        self.hold_fire[i] = 1.6;
        // Short bursts
        self.attack_cooldown[i] = if rng.gen_bool(0.24) { rng.gen_range(0.8..2.0) } else { 0.12 };
    }

    /// The first living hostile that a ray reaches within `range`: index, zone and distance.
    pub fn trace(&self, origin: Vec3, dir: Vec3, range: f32) -> Option<(usize, Zone, f32)> {
        /// Reach of the largest body around its feet.
        const REACH: f32 = 3.6;
        const STEP: f32 = 3.0;
        let len = self.death_timer.len();
        let mut best: Option<(usize, Zone, f32)> = None;
        let mut s = 0.0;
        while s <= range + STEP {
            if best.is_some_and(|b| b.2 < s - REACH) {
                break;
            }
            let p = origin + dir * s;
            self.grid.for_each_in_radius(Vec2::new(p.x, p.z), REACH, |i| {
                if i >= len || self.death_timer[i] >= 0.0 {
                    return;
                }
                let (body, ground) = self.volumes(i);
                if let Some((zone, t)) = ballistics::hit(&body, ground, self.yaw[i], self.scale[i], origin, dir) {
                    if t <= range && best.map_or(true, |b| t < b.2) {
                        best = Some((i, zone, t));
                    }
                }
            });
            s += STEP;
        }
        best
    }

    fn volumes(&self, i: usize) -> (ballistics::Body, Vec3) {
        let (x, z) = (self.pos_x[i], self.pos_z[i]);
        (ballistics::body(self.map_id, self.kind[i]), Vec3::new(x, terrain_height(x, z), z))
    }

    /// Where to aim to hit a zone of hostile `i`.
    pub fn aim_point(&self, i: usize, zone: Zone) -> Vec3 {
        let (body, ground) = self.volumes(i);
        ballistics::aim_point(&body, ground, self.yaw[i], self.scale[i], zone)
    }

    /// Fires a bullet along `dir`: damage depends on the zone it reaches.
    pub fn shoot(&mut self, origin: Vec3, dir: Vec3, range: f32, damage: f32) -> Option<BulletHit> {
        let (i, zone, t) = self.trace(origin, dir, range)?;
        let kind = self.kind[i];
        let kb = profile(self.map_id, kind).knockback;
        self.vel_x[i] += dir.x * kb;
        self.vel_z[i] += dir.z * kb;
        let killed = self.hurt(i, damage * zone.damage());
        Some(BulletHit { pos: origin + dir * t, killed, kind, zone })
    }

    /// Returns true if the damage killed hostile `i`.
    fn hurt(&mut self, i: usize, damage: f32) -> bool {
        self.hp[i] -= damage;
        self.hit_flash[i] = 1.0;
        let killed = self.hp[i] <= 0.0;
        if killed {
            self.hp[i] = 0.0;
            self.death_timer[i] = 0.0;
            self.alive_cached = self.alive_cached.saturating_sub(1);
            self.kills += 1;
        }
        killed
    }

    /// Explosion at `center`: full damage in the middle, a third at the edge.
    pub fn blast(&mut self, center: Vec3, radius: f32, damage: f32, out_hits: &mut Vec<BulletHit>) {
        out_hits.clear();
        let c = Vec2::new(center.x, center.z);
        for i in 0..self.death_timer.len() {
            let d = self.position(i).distance(c) - self.radius[i];
            if self.death_timer[i] >= 0.0 || d > radius {
                continue;
            }
            let push = (self.position(i) - c).normalize_or(Vec2::Y) * profile(self.map_id, self.kind[i]).knockback * 1.6;
            self.vel_x[i] += push.x;
            self.vel_z[i] += push.y;
            let killed = self.hurt(i, damage * (1.0 - 0.67 * (d / radius).clamp(0.0, 1.0)));
            out_hits.push(BulletHit { pos: self.aim_point(i, Zone::Torso), killed, kind: self.kind[i], zone: Zone::Torso });
        }
    }

    /// AoE cone damage (used by Flamethrower) hitting all alive zombies inside `(range, cos_half_angle)`.
    /// Appends every hit to `out_hits` (caller clears or reuses `out_hits`).
    pub fn damage_in_cone(
        &mut self,
        origin: Vec2,
        dir_xz: Vec2,
        range: f32,
        cos_half_angle: f32,
        damage: f32,
        out_hits: &mut Vec<BulletHit>,
    ) {
        out_hits.clear();
        let fwd = dir_xz.normalize_or(Vec2::Y);
        let center = origin + fwd * (range * 0.5);
        let len = self.death_timer.len();
        let range_sq = range * range;
        self.grid.for_each_in_radius(center, range * 0.65 + 1.5, |idx| {
            if idx >= len || self.death_timer[idx] >= 0.0 {
                return;
            }
            let z_pos = Vec2::new(self.pos_x[idx], self.pos_z[idx]);
            let to_z = z_pos - origin;
            let dist_sq = to_z.length_squared();
            if dist_sq > range_sq || dist_sq < 1e-5 {
                return;
            }
            let to_dir = to_z / dist_sq.sqrt();
            if to_dir.dot(fwd) < cos_half_angle {
                return;
            }
            let kind = self.kind[idx];
            self.hp[idx] -= damage;
            self.hit_flash[idx] = 0.85;
            self.vel_x[idx] += fwd.x * 1.4;
            self.vel_z[idx] += fwd.y * 1.4;

            let killed = self.hp[idx] <= 0.0;
            if killed {
                self.hp[idx] = 0.0;
                self.death_timer[idx] = 0.0;
                self.alive_cached = self.alive_cached.saturating_sub(1);
                self.kills += 1;
            }
            out_hits.push(BulletHit {
                pos: Vec3::new(z_pos.x, terrain_height(z_pos.x, z_pos.y) + 1.05, z_pos.y),
                killed,
                kind,
                zone: Zone::Torso,
            });
        });
    }

    /// The first living hostile within `range` of `pos`, searching from a random entry (`pick` 0..1).
    pub fn near(&self, pick: f32, pos: Vec2, range: f32) -> Option<(ZombieKind, Vec2)> {
        let len = self.death_timer.len();
        let start = (pick * len as f32) as usize;
        (0..len).map(|k| (start + k) % len).find_map(|i| {
            let p = Vec2::new(self.pos_x[i], self.pos_z[i]);
            (self.death_timer[i] < 0.0 && p.distance_squared(pos) < range * range).then_some((self.kind[i], p))
        })
    }

    /// Position of every living hostile and whether it moves.
    pub fn for_each_alive(&self, mut f: impl FnMut(Vec2, bool)) {
        for i in 0..self.death_timer.len() {
            if self.death_timer[i] < 0.0 {
                let speed = Vec2::new(self.vel_x[i], self.vel_z[i]).length_squared();
                f(self.position(i), speed > 0.09);
            }
        }
    }

    pub fn nth_alive(&self, n: usize) -> Option<usize> {
        self.death_timer.iter().enumerate().filter(|(_, t)| **t < 0.0).nth(n).map(|(i, _)| i)
    }

    pub fn position(&self, i: usize) -> Vec2 {
        Vec2::new(self.pos_x[i], self.pos_z[i])
    }

    /// Finds the closest living hostile within `max_range` of `pos` (zero allocations).
    pub fn find_nearest_alive(&self, pos: Vec2, max_range: f32) -> Option<usize> {
        let len = self.death_timer.len();
        let mut best_dist_sq = max_range * max_range;
        let mut best = None;
        self.grid.for_each_in_radius(pos, max_range, |idx| {
            if idx >= len || self.death_timer[idx] >= 0.0 {
                return;
            }
            let z_pos = Vec2::new(self.pos_x[idx], self.pos_z[idx]);
            let d2 = (z_pos - pos).length_squared();
            if d2 < best_dist_sq {
                best_dist_sq = d2;
                best = Some(idx);
            }
        });
        best
    }

    pub fn render(&self, renderer: &mut Renderer) {
        let len = self.death_timer.len();
        for i in 0..len {
            let px = self.pos_x[i];
            let pz = self.pos_z[i];
            let base_y = terrain_height(px, pz);
            let scale = self.scale[i];
            let death_timer = self.death_timer[i];
            let death_t = if death_timer >= 0.0 {
                (death_timer / 0.45).clamp(0.0, 1.0)
            } else {
                0.0
            };

            let fade = if death_timer >= 0.0 { 0.68 } else { 1.0 };
            let flash = (self.hit_flash[i] * 255.0).clamp(0.0, 255.0) as u8;
            let cull_center = Vec3::new(px, base_y + 0.9 * scale, pz);
            let cull_radius = 1.45 * scale;

            if self.kind[i] == ZombieKind::Soldier {
                let vel = Vec2::new(self.vel_x[i], self.vel_z[i]);
                let stride = if death_timer >= 0.0 { 0.0 } else { (vel.length() / 5.0).clamp(0.0, 1.2) };
                let hurt = self.hit_flash[i];
                soldier::submit_soldier(renderer, &SoldierPose {
                    ground: Vec3::new(px, base_y, pz),
                    yaw: self.yaw[i],
                    stride,
                    phase: self.walk_phase[i],
                    move_angle: vel.x.atan2(vel.y) - self.yaw[i],
                    lean: 0.09 * stride,
                    recoil: if self.hold_fire[i] > 1.5 { 1.0 } else { 0.0 },
                    reload: 0.0,
                    death: death_t,
                    weapon: WeaponKind::AssaultRifle,
                    unarmed: None,
                    seated: false,
                    outfit: Outfit::Garrison,
                    tint: [1.0 + 0.6 * hurt, 1.0 - 0.6 * hurt, 1.0 - 0.7 * hurt, 1.0],
                });
            } else if let Some(beast) = self.kind[i].beast() {
                let mul = self.tint_var[i] * fade * 255.0;
                let tint = |c: f32| (c * mul).clamp(0.0, 255.0).round() as u8;
                let (r, g, b) = match self.kind[i] {
                    ZombieKind::Raptor => (0.98, 0.94, 0.86),
                    ZombieKind::Rex => (0.92, 0.94, 0.88),
                    ZombieKind::Android | ZombieKind::Juggernaut => (0.95, 0.96, 1.0),
                    ZombieKind::Sentinel | ZombieKind::Walker => (0.90, 0.92, 0.96),
                    _ => (0.96, 0.90, 0.94),
                };
                let reach = match self.kind[i] {
                    ZombieKind::Walker => 3.6,
                    ZombieKind::Sentinel => 2.6,
                    ZombieKind::Rex => 2.8,
                    ZombieKind::Squid => 2.2,
                    _ => 2.0,
                };
                let inst = CreatureInstance {
                    pos_scale: [px, base_y, pz, scale],
                    anim_params: [self.yaw[i], self.walk_phase[i], death_t],
                    color: [tint(r), tint(g), tint(b), flash],
                };
                renderer.submit_creature(beast, inst, cull_center, cull_radius * reach);
            } else if self.kind[i].is_xeno(self.map_id) {
                let kind = self.kind[i];
                let (base_r, base_g, base_b) = match kind {
                    ZombieKind::Shambler => (18.0_f32, 22.0_f32, 26.0_f32), // Drone: glossy pitch-black
                    ZombieKind::Warrior => (24.0_f32, 28.0_f32, 36.0_f32),  // Bipedal Black Warrior
                    ZombieKind::Runner => (38.0_f32, 30.0_f32, 26.0_f32),   // 4-legged Quadruped Runner
                    ZombieKind::Brute => (28.0_f32, 20.0_f32, 42.0_f32),    // Praetorian royal guard
                    _ => (24.0_f32, 24.0_f32, 24.0_f32),
                };
                let mul = self.tint_var[i] * fade;
                let r = (base_r * mul).clamp(0.0, 255.0).round() as u8;
                let g = (base_g * mul).clamp(0.0, 255.0).round() as u8;
                let b = (base_b * mul).clamp(0.0, 255.0).round() as u8;

                // CRITICAL: negative scale triggers 4-legged quadruped sprint posture in anim_xeno.wgsl!
                let packed_scale = if kind == ZombieKind::Runner {
                    -scale
                } else {
                    scale
                };
                let inst = CreatureInstance {
                    pos_scale: [px, base_y, pz, packed_scale],
                    anim_params: [self.yaw[i], self.walk_phase[i], death_t],
                    color: [r, g, b, flash],
                };
                renderer.submit_creature(CreatureId::Xenomorph, inst, cull_center, cull_radius);
            } else {
                let (base_r, base_g, base_b) = match self.kind[i] {
                    ZombieKind::Shambler => (0.80_f32, 0.86_f32, 0.70_f32),
                    ZombieKind::Warrior => (0.62_f32, 0.70_f32, 0.80_f32),
                    ZombieKind::Runner => (0.95_f32, 0.66_f32, 0.58_f32),
                    ZombieKind::Brute => (0.66_f32, 0.54_f32, 0.66_f32),
                    _ => (0.80_f32, 0.80_f32, 0.80_f32),
                };
                // Frost on the crew of the station
                let frost = if self.map_id == MapId::Antarctica { 0.55 } else { 0.0 };
                let (base_r, base_g, base_b) = (base_r + (0.72 - base_r) * frost, base_g + (0.88 - base_g) * frost, base_b + (1.0 - base_b) * frost);
                let mul = self.tint_var[i] * fade * 255.0;
                let r = (base_r * mul).clamp(0.0, 255.0).round() as u8;
                let g = (base_g * mul).clamp(0.0, 255.0).round() as u8;
                let b = (base_b * mul).clamp(0.0, 255.0).round() as u8;

                let inst = CreatureInstance {
                    pos_scale: [px, base_y, pz, scale],
                    anim_params: [self.yaw[i], self.walk_phase[i], death_t],
                    color: [r, g, b, flash],
                };
                renderer.submit_creature(CreatureId::Infected, inst, cull_center, cull_radius);
            }
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Every alive zombie is found once at its position, and no index is out of range.
    fn assert_grid_matches(mgr: &ZombieManager) {
        let mut seen = vec![0u32; mgr.death_timer.len()];
        mgr.grid.for_each_in_radius(Vec2::ZERO, 200.0, |i| seen[i] += 1);
        for (i, &n) in seen.iter().enumerate() {
            assert_eq!(n, u32::from(mgr.death_timer[i] < 0.0), "zombie {i}");
            if n == 1 {
                let pos = Vec2::new(mgr.pos_x[i], mgr.pos_z[i]);
                let mut found = false;
                mgr.grid.for_each_in_radius(pos, 0.0, |j| found |= j == i);
                assert!(found, "zombie {i} not in its cell");
            }
        }
    }

    #[test]
    fn grid_follows_spawns_kills_and_removals() {
        let world = World::generate(MapId::EarthOutpost);
        let player = Vec2::ZERO;
        let (nav, mut bites) = (Nav::new(&world), Vec::new());
        let prey = [Prey { pos: player, radius: 0.5 }];
        let mut mgr = ZombieManager::new();
        mgr.to_spawn = 0;
        mgr.debug_spawn(60, &world, player);
        assert!(mgr.grid_stale);
        mgr.update(0.016, player, &prey, &world, &nav, &mut bites);
        assert!(!mgr.grid_stale);
        assert_grid_matches(&mgr);

        let mut hits = Vec::new();
        mgr.damage_in_cone(player, Vec2::Y, 100.0, 0.0, 1e6, &mut hits);
        assert!(!hits.is_empty() && mgr.alive_count() > 0);

        // Run past the corpse lifetime so the dead are swap-removed.
        for _ in 0..200 {
            mgr.update(0.016, player, &prey, &world, &nav, &mut bites);
            assert_grid_matches(&mgr);
        }
        assert_eq!(mgr.death_timer.len() as u32, mgr.alive_count());

        mgr.reset();
        mgr.to_spawn = 0;
        mgr.update(0.016, player, &prey, &world, &nav, &mut bites);
        assert_grid_matches(&mgr);
    }
}
