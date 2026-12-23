//! OPERATION BLACKSTORM director: the scorched-sky cinematic, the permanent storm ceiling,
//! lightning strikes and the machine-evolution stage banners.
//!
//! Timeline (seconds): 0-4 wide shot of the machine city under a clear sky; 4-11 the bomber
//! wing crosses overhead seeding black nanocloud; 6-13 the sky darkens; 11-15 the first strikes
//! and the sun is gone; 15-22 the first humanoid machine column marches on the trench line.
//! Everything is analytic in `t`: no per-frame allocation, skip simply jumps `t` to the end.
use glam::{Mat4, Quat, Vec2, Vec3};

use crate::game::models::terrain_height;
use toaster_engine::renderer::Renderer;
use toaster_engine::types::{CreatureInstance, InstanceRaw};
use crate::game::ids::MeshId;
use crate::game::content::CreatureId;
use toaster_engine::TacticalCamera;
use crate::game::world::MACHINE_CITY_Z;

const T_BOMBERS: f32 = 4.0;
const T_STORM_START: f32 = 6.0;
const T_STORM_FULL: f32 = 13.0;
const T_SEVERED: f32 = 11.0;
const T_COLUMN: f32 = 15.0;
const T_END: f32 = 22.0;

const BOMBERS: usize = 5;
const PUFFS_PER_BOMBER: usize = 40;
const PUFF_START: f32 = 0.6;
const PUFF_STEP: f32 = 0.18;
const BOMBER_SPEED: f32 = 42.0;
const BOMBER_Z0: f32 = -190.0;

const COLUMN_COLS: usize = 5;
const COLUMN_ROWS: usize = 7;
const COLUMN_SPEED: f32 = 2.8;

const BOLT_POINTS: usize = 10;
const BOLT_LIFE: f32 = 0.5;
const SCRIPTED_BOLTS: [(f32, f32, f32); 4] = [(11.5, -14.0, 58.0), (12.6, 22.0, 44.0), (14.2, -4.0, 30.0), (17.5, 12.0, 40.0)];

pub const STAGE_NAMES: [&str; 4] = [
    "STAGE I: HUMANOID UNITS",
    "STAGE II: WAR FRAMES",
    "STAGE III: HUNTER-SEEKERS",
    "STAGE IV: SIEGE WALKERS",
];

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub struct StormDirector {
    /// Cinematic currently playing.
    pub active: bool,
    /// BLACKSTORM map loaded (storm ceiling + random lightning).
    enabled: bool,
    t: f32,
    /// Sky darkening (0 clear .. 1 scorched), fed to `Renderer::storm`.
    pub storm: f32,
    /// Lightning flash envelope, fed to `Renderer::lightning`.
    pub flash: f32,
    bolt: [Vec3; BOLT_POINTS],
    bolt_age: f32,
    /// Bolts so far.
    pub strikes: u32,
    next_bolt: f32,
    scripted_idx: usize,
    rng: u32,
    stage: usize,
    banner_timer: f32,
}

impl StormDirector {
    pub fn new() -> Self {
        Self {
            active: false,
            enabled: false,
            t: 0.0,
            storm: 0.0,
            flash: 0.0,
            bolt: [Vec3::ZERO; BOLT_POINTS],
            bolt_age: BOLT_LIFE,
            strikes: 0,
            next_bolt: 6.0,
            scripted_idx: 0,
            rng: 0x9E37_79B9,
            stage: 0,
            banner_timer: 0.0,
        }
    }

    /// Plays the full Operation Blackstorm opening.
    pub fn start(&mut self) {
        self.enabled = true;
        self.active = true;
        self.t = 0.0;
        self.storm = 0.0;
        self.scripted_idx = 0;
        self.bolt_age = BOLT_LIFE;
        self.stage = 0;
        self.banner_timer = 0.0;
    }

    /// Jumps straight into the scorched-sky gameplay state (map restart, other maps disable it).
    pub fn settle(&mut self, enabled: bool) {
        self.enabled = enabled;
        self.active = false;
        self.t = T_END;
        self.storm = if enabled { 1.0 } else { 0.0 };
        self.flash = 0.0;
        self.bolt_age = BOLT_LIFE;
        self.next_bolt = 4.0;
        self.stage = 0;
        self.banner_timer = if enabled { 4.0 } else { 0.0 };
    }

    fn rand01(&mut self) -> f32 {
        // xorshift32: deterministic, allocation-free.
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Builds a jagged bolt from the cloud base down to `ground`.
    fn strike(&mut self, ground: Vec2) {
        let base = Vec3::new(ground.x, terrain_height(ground.x, ground.y), ground.y);
        let top = base + Vec3::new(self.rand01() * 16.0 - 8.0, 62.0, self.rand01() * 16.0 - 8.0);
        for k in 0..BOLT_POINTS {
            let f = k as f32 / (BOLT_POINTS - 1) as f32;
            let mut p = top.lerp(base, f);
            if k > 0 && k < BOLT_POINTS - 1 {
                let j = 5.5 * (1.0 - f * 0.6);
                p.x += (self.rand01() - 0.5) * j;
                p.z += (self.rand01() - 0.5) * j;
            }
            self.bolt[k] = p;
        }
        self.bolt_age = 0.0;
        self.strikes = self.strikes.wrapping_add(1);
    }

    /// Where the latest bolt reached the ground.
    pub fn last_strike(&self) -> Vec3 {
        self.bolt[BOLT_POINTS - 1]
    }

    /// Advances the storm. While the cinematic plays it drives the camera; returns true on hand-off.
    pub fn update(&mut self, dt: f32, skip: bool, player: Vec2, camera: &mut TacticalCamera) -> bool {
        if !self.enabled {
            self.flash = 0.0;
            return false;
        }
        self.bolt_age += dt;
        self.banner_timer = (self.banner_timer - dt).max(0.0);

        let mut finished = false;
        if self.active {
            let prev = self.t;
            self.t = if skip { T_END } else { self.t + dt };
            self.storm = smooth((self.t - T_STORM_START) / (T_STORM_FULL - T_STORM_START));
            if !skip {
                while self.scripted_idx < SCRIPTED_BOLTS.len() && SCRIPTED_BOLTS[self.scripted_idx].0 <= self.t {
                    let (ts, x, z) = SCRIPTED_BOLTS[self.scripted_idx];
                    self.scripted_idx += 1;
                    if ts > prev {
                        self.strike(Vec2::new(x, z));
                        camera.add_shake(0.25, 0.2);
                    }
                }
            }
            camera.cinematic = Some(self.camera_pose());
            if self.t >= T_END {
                self.active = false;
                self.storm = 1.0;
                self.next_bolt = 3.0;
                self.banner_timer = 4.0;
                camera.cinematic = None;
                finished = true;
            }
        } else {
            self.storm = 1.0;
            self.next_bolt -= dt;
            if self.next_bolt <= 0.0 {
                self.next_bolt = 5.0 + self.rand01() * 6.0;
                let a = self.rand01() * std::f32::consts::TAU;
                let d = 14.0 + self.rand01() * 30.0;
                self.strike(player + Vec2::new(a.cos(), a.sin()) * d);
                camera.add_shake(0.12, 0.15);
            }
        }

        let a = self.bolt_age;
        self.flash = if a < BOLT_LIFE {
            // Main stroke plus a re-strike flicker.
            (1.0 - a / BOLT_LIFE) * (0.55 + 0.45 * (a * 38.0).cos().abs())
        } else {
            0.0
        };
        finished
    }

    /// Updates the evolution stage from the current wave; a new stage shows its banner.
    pub fn on_wave(&mut self, wave: u32) {
        let stage = (wave.max(1) as usize - 1).min(STAGE_NAMES.len() - 1);
        if stage != self.stage {
            self.stage = stage;
            self.banner_timer = 4.0;
        }
    }

    fn camera_pose(&self) -> (Vec3, Vec3) {
        let t = self.t;
        if t < T_BOMBERS {
            let k = smooth(t / T_BOMBERS);
            let eye = Vec3::new(-6.0 + 4.0 * k, 3.0 + 1.5 * k, -24.0 + 4.0 * k);
            (eye, Vec3::new(0.0, 14.0 + 4.0 * k, MACHINE_CITY_Z))
        } else if t < T_SEVERED {
            // Long lens from the west flank, panning with the wing as it seeds the cloud.
            let lead = Self::bomber_pos(2, t);
            let eye = Vec3::new(-96.0, 8.0, -20.0 + (t - T_BOMBERS) * 3.0);
            (eye, Vec3::new(0.0, lead.y - 8.0, lead.z - 18.0))
        } else if t < T_COLUMN {
            let k = smooth((t - T_SEVERED) / (T_COLUMN - T_SEVERED));
            let eye = Vec3::new(2.0, 3.0 + 2.0 * k, -2.0 - 4.0 * k);
            (eye, Vec3::new(0.0, 30.0 - 22.0 * k, 50.0))
        } else {
            let k = smooth((t - T_COLUMN) / (T_END - T_COLUMN));
            let head = Self::column_head(t);
            let eye = Vec3::new(9.0 - 3.0 * k, 1.8 + 3.0 * k, head - 14.0 - 6.0 * k);
            (eye, Vec3::new(0.0, 2.2, head + 4.0))
        }
    }

    fn bomber_pos(i: usize, t: f32) -> Vec3 {
        let x = -32.0 + i as f32 * 16.0;
        let stagger = (i as f32 - 2.0).abs() * -9.0;
        Vec3::new(x, 50.0 + (i % 2) as f32 * 4.0, BOMBER_Z0 + stagger + (t - T_BOMBERS) * BOMBER_SPEED)
    }

    fn column_head(t: f32) -> f32 {
        62.0 - (t - T_COLUMN).max(0.0) * COLUMN_SPEED
    }

    pub fn letterbox(&self) -> f32 {
        if !self.active {
            return 0.0;
        }
        (self.t / 0.6).clamp(0.0, 1.0).min(((T_END - self.t) / 0.8).clamp(0.0, 1.0))
    }

    pub fn caption(&self) -> &'static str {
        match self.t {
            t if t < T_STORM_START => "OPERATION BLACKSTORM",
            t if t < T_SEVERED => "OPERATION BLACKSTORM: SCORCH THE SKY",
            t if t < T_COLUMN => "SOLAR POWER SEVERED",
            _ => "THE MACHINES ADAPT - STAGE I: HUMANOID UNITS",
        }
    }

    /// Stage banner text and its alpha (gameplay only).
    pub fn banner(&self) -> Option<(&'static str, f32)> {
        if !self.enabled || self.active || self.banner_timer <= 0.0 {
            return None;
        }
        let a = (self.banner_timer / 0.6).min(1.0).min((4.0 - self.banner_timer) / 0.4 + 0.2).clamp(0.0, 1.0);
        Some((STAGE_NAMES[self.stage], a))
    }

    pub fn render(&self, renderer: &mut Renderer) {
        if !self.enabled {
            return;
        }
        let t = if self.active { self.t } else { 1.0e4 };

        // Bomber wing.
        if self.active && (T_BOMBERS..T_STORM_FULL + 1.0).contains(&t) {
            for i in 0..BOMBERS {
                let p = Self::bomber_pos(i, t);
                let m = Mat4::from_translation(p);
                renderer.submit(MeshId::Bomber, InstanceRaw::new(m, [0.9, 0.9, 0.92, 1.0]), p, 18.0);
            }
        }

        // Nanocloud trail: each puff is born behind its bomber and keeps billowing (analytic in age).
        for i in 0..BOMBERS {
            for j in 0..PUFFS_PER_BOMBER {
                let born = T_BOMBERS + PUFF_START + j as f32 * PUFF_STEP;
                let age = t - born;
                if age <= 0.0 {
                    break;
                }
                let mut p = Self::bomber_pos(i, born);
                let h = (i * 31 + j * 17) as f32;
                p.x += (h * 0.37).sin() * 4.0;
                p.y -= 2.0 + age.min(12.0) * 0.6;
                let s = 3.0 + 10.0 * (1.0 - (-age * 0.5).exp());
                let rot = Quat::from_rotation_y(h);
                let scale = Vec3::new(s * 1.3, s * 0.55, s);
                let m = Mat4::from_scale_rotation_translation(scale, rot, p);
                let g = 0.025 + 0.02 * (h * 1.3).cos().abs() + 0.5 * self.flash;
                renderer.submit(MeshId::StormCloud, InstanceRaw::new(m, [g, g, g * 1.08, 1.0]), p, s * 2.6);
            }
        }

        // Lightning bolt: emissive segments + one strong point light.
        if self.bolt_age < BOLT_LIFE {
            let k = self.flash;
            for s in 0..BOLT_POINTS - 1 {
                let (a, b) = (self.bolt[s], self.bolt[s + 1]);
                let d = b - a;
                let len = d.length();
                let rot = Quat::from_rotation_arc(Vec3::Y, d / len.max(1e-4));
                let mid = (a + b) * 0.5;
                let w = 0.45 * (1.0 - s as f32 / BOLT_POINTS as f32 * 0.5);
                let m = Mat4::from_scale_rotation_translation(Vec3::new(w, len * 1.04, w), rot, mid);
                renderer.submit(MeshId::Box, InstanceRaw::new(m, [0.78, 0.84, 1.0, 1.0 + 5.0 * k]), mid, len);
            }
            let foot = self.bolt[BOLT_POINTS - 1] + Vec3::Y * 6.0;
            renderer.push_point_light(foot, 46.0, [0.72, 0.80, 1.0], 6.0 * k);
        }

        // Stage I: the humanoid column marching on the line.
        if self.active && t >= T_COLUMN {
            let head = Self::column_head(t);
            let walk = (t - T_COLUMN) * COLUMN_SPEED * 2.3;
            for r in 0..COLUMN_ROWS {
                for c in 0..COLUMN_COLS {
                    let x = (c as f32 - 2.0) * 3.2 + ((r * 7 + c * 3) % 5) as f32 * 0.15;
                    let z = head + r as f32 * 3.0;
                    let y = terrain_height(x, z);
                    let inst = CreatureInstance {
                        pos_scale: [x, y, z, 1.03],
                        anim_params: [std::f32::consts::PI, walk + (r + c) as f32 * 0.9, 0.0],
                        color: [236, 240, 255, 0],
                    };
                    renderer.submit_creature(CreatureId::Android, inst, Vec3::new(x, y + 1.0, z), 3.0);
                }
            }
        }
    }
}
