use std::fmt::Write as _;

use glam::{Mat4, Quat, Vec2, Vec3};
use rand::Rng;

use toaster_engine::camera::TacticalCamera;
use toaster_engine::font::{draw_text, draw_text_centered, StackText};
use crate::game::models::{terrain_ceiling, terrain_height};
use toaster_engine::renderer::Renderer;
use toaster_engine::types::InstanceRaw;
use crate::game::ids::{MapId, MeshId};
use crate::game::ordnance::glow;
use crate::game::allies::{AllyManager, Vital};
use crate::game::player::Player;
use crate::game::zombie::ZombieManager;


/// Flight of a bullet as it is seen: slower than the real one, so a burst reads as a string of
/// separate glowing rounds. The hit itself is instant.
const BULLET_SPEED: f32 = 135.0;
const BULLET_LEN: f32 = 1.1;

#[derive(Clone, Debug)]
pub struct Tracer {
    pub start: Vec3,
    pub end: Vec3,
    pub life: f32,
    pub max_life: f32,
    pub color: [f32; 4],
}

#[derive(Clone, Debug)]
pub struct Particle {
    pub pos: Vec3,
    pub vel: Vec3,
    pub size: f32,
    pub life: f32,
    pub max_life: f32,
    pub color: [f32; 4],
    pub gravity: f32,
    pub bounce: f32,
}

pub struct Effects {
    pub tracers: Vec<Tracer>,
    pub particles: Vec<Particle>,
    pub damage_vignette: f32,
    pub hit_marker: f32,
    pub kill_marker: f32,
    pub head_marker: f32,
    /// Glowing green xenomorph acid instead of red blood (LV-426 map).
    pub acid_blood: bool,
    /// Light of the last explosion: place and strength.
    blast: (Vec3, f32),
}

impl Default for Effects {
    fn default() -> Self {
        Self::new()
    }
}

impl Effects {
    const MAX_PARTICLES: usize = 650;
    const MAX_TRACERS: usize = 320;

    pub fn new() -> Self {
        Self {
            tracers: Vec::with_capacity(Self::MAX_TRACERS),
            particles: Vec::with_capacity(Self::MAX_PARTICLES),
            damage_vignette: 0.0,
            hit_marker: 0.0,
            kill_marker: 0.0,
            head_marker: 0.0,
            acid_blood: false,
            blast: (Vec3::ZERO, 0.0),
        }
    }

    pub fn reset(&mut self) {
        self.tracers.clear();
        self.particles.clear();
        self.damage_vignette = 0.0;
        self.hit_marker = 0.0;
        self.kill_marker = 0.0;
        self.head_marker = 0.0;
    }

    pub fn trigger_damage(&mut self, strength: f32) {
        self.damage_vignette = (self.damage_vignette + strength).min(1.0);
    }

    pub fn trigger_hit_marker(&mut self, killed: bool, head: bool) {
        self.hit_marker = 1.0;
        if head {
            self.head_marker = 1.0;
        }
        if killed {
            self.kill_marker = 1.0;
        }
    }

    /// Green tracer of the garrison.
    pub fn spawn_enemy_tracer(&mut self, start: Vec3, end: Vec3) {
        self.push_tracer(start, end, [0.35, 1.0, 0.30, 2.4]);
    }

    pub fn spawn_tracer(&mut self, start: Vec3, end: Vec3, hot_hit: bool) {
        let color = if hot_hit {
            [1.0, 0.72, 0.22, 2.6]
        } else {
            [1.0, 0.88, 0.42, 2.1]
        };
        self.push_tracer(start, end, color);
    }

    fn push_tracer(&mut self, start: Vec3, end: Vec3, color: [f32; 4]) {
        let life = (start.distance(end) / BULLET_SPEED).max(0.02);
        let tracer = Tracer {
            start,
            end,
            life,
            max_life: life,
            color,
        };
        if self.tracers.len() < Self::MAX_TRACERS {
            self.tracers.push(tracer);
        } else if let Some(oldest) = self.tracers.iter_mut().min_by(|a, b| a.life.total_cmp(&b.life)) {
            // The one closest to its end.
            *oldest = tracer;
        }
    }

    pub fn spawn_muzzle_flash(&mut self, muzzle_pos: Vec3, dir_xz: Vec2) {
        let mut rng = rand::thread_rng();
        let fwd = Vec3::new(dir_xz.x, 0.0, dir_xz.y);
        for _ in 0..4 {
            let spread = Vec3::new(
                rng.gen_range(-2.2..2.2),
                rng.gen_range(-1.2..2.0),
                rng.gen_range(-2.2..2.2),
            );
            self.push_particle(Particle {
                pos: muzzle_pos,
                vel: fwd * rng.gen_range(5.0..11.0) + spread,
                size: rng.gen_range(0.06..0.13),
                life: rng.gen_range(0.04..0.085),
                max_life: 0.085,
                color: [1.0, rng.gen_range(0.55..0.92), 0.18, 2.2],
                gravity: 2.0,
                bounce: 0.0,
            });
        }
    }

    pub fn spawn_flame_jet(&mut self, origin: Vec3, dir_3d: Vec3) {
        let mut rng = rand::thread_rng();
        let fwd = dir_3d.normalize_or(Vec3::Z);
        let ref_up = if fwd.y.abs() > 0.92 { Vec3::X } else { Vec3::Y };
        let right = fwd.cross(ref_up).normalize_or(Vec3::X);
        let up = right.cross(fwd).normalize_or(Vec3::Y);

        for _ in 0..5 {
            let cone_r = rng.gen_range(-0.19..0.19);
            let cone_u = rng.gen_range(-0.16..0.16);
            let jet_dir = (fwd + right * cone_r + up * cone_u).normalize_or(fwd);
            let speed = rng.gen_range(10.5..17.5);
            let max_life = rng.gen_range(0.24..0.46);
            let g = rng.gen_range(0.32..0.88);
            let b = if g > 0.65 {
                rng.gen_range(0.14..0.28)
            } else {
                rng.gen_range(0.03..0.12)
            };
            self.push_particle(Particle {
                pos: origin + jet_dir * rng.gen_range(0.0..0.28),
                vel: jet_dir * speed,
                size: rng.gen_range(0.14..0.24),
                life: max_life,
                max_life,
                color: [1.0, g, b, 2.8],
                // Negative gravity gives thermal buoyancy so flames lift slightly and expand.
                gravity: rng.gen_range(-4.5..-2.0),
                bounce: 0.0,
            });
        }
    }

    /// Blood of hostiles: acid on the maps with xenomorphs.
    pub fn spawn_blood(&mut self, pos: Vec3, impact_dir_xz: Vec2, is_kill: bool) {
        self.splash(pos, impact_dir_xz, is_kill, self.acid_blood);
    }

    pub fn spawn_human_blood(&mut self, pos: Vec3, impact_dir_xz: Vec2, is_kill: bool) {
        self.splash(pos, impact_dir_xz, is_kill, false);
    }

    fn splash(&mut self, pos: Vec3, impact_dir_xz: Vec2, is_kill: bool, acid: bool) {
        let mut rng = rand::thread_rng();
        let count = if is_kill { 16 } else { 7 };
        let base_dir = Vec3::new(impact_dir_xz.x, 0.25, impact_dir_xz.y);

        for _ in 0..count {
            let vel = base_dir * rng.gen_range(2.0..7.5)
                + Vec3::new(
                    rng.gen_range(-3.5..3.5),
                    rng.gen_range(1.2..5.5),
                    rng.gen_range(-3.5..3.5),
                );
            let dark = rng.gen_range(0.45..1.0);
            let max_life = rng.gen_range(0.32..0.78);
            self.push_particle(Particle {
                pos,
                vel,
                size: rng.gen_range(0.07..if is_kill { 0.19 } else { 0.14 }),
                life: max_life,
                max_life,
                color: if acid {
                    // HDR alpha > 1.0 => emissive acid that blooms in PHOTOREAL mode
                    [0.42 * dark, 1.0 * dark, 0.12 * dark, 1.7]
                } else {
                    [0.68 * dark, 0.04 * dark, 0.04 * dark, 1.0]
                },
                gravity: 16.5,
                bounce: 0.22,
            });
        }
    }

    /// Impact feedback: oil-and-sparks for machines, blood for organics.
    pub fn spawn_hit(&mut self, pos: Vec3, dir_xz: Vec2, is_kill: bool, machine: bool) {
        if machine {
            self.spawn_sparks(pos, -dir_xz, if is_kill { 18 } else { 8 });
        } else {
            self.spawn_blood(pos, dir_xz, is_kill);
        }
    }

    pub fn spawn_sparks(&mut self, pos: Vec3, out_dir_xz: Vec2, count: usize) {
        let mut rng = rand::thread_rng();
        let base = Vec3::new(out_dir_xz.x, 0.45, out_dir_xz.y);
        for _ in 0..count {
            let vel = base * rng.gen_range(2.5..8.0)
                + Vec3::new(
                    rng.gen_range(-4.0..4.0),
                    rng.gen_range(1.5..6.0),
                    rng.gen_range(-4.0..4.0),
                );
            let max_life = rng.gen_range(0.16..0.38);
            let bright = rng.gen_bool(0.65);
            let color = if bright {
                [1.0, rng.gen_range(0.68..0.95), 0.25, 2.3]
            } else {
                [0.58, 0.54, 0.46, 1.0]
            };
            self.push_particle(Particle {
                pos,
                vel,
                size: if bright {
                    rng.gen_range(0.05..0.09)
                } else {
                    rng.gen_range(0.08..0.14)
                },
                life: max_life,
                max_life,
                color,
                gravity: 18.0,
                bounce: 0.45,
            });
        }
    }

    pub fn spawn_smoke(&mut self, pos: Vec3, size: f32) {
        let mut rng = rand::thread_rng();
        let life = rng.gen_range(0.35..0.75);
        let g = rng.gen_range(0.34..0.52);
        self.push_particle(Particle {
            pos,
            vel: Vec3::new(rng.gen_range(-0.5..0.5), rng.gen_range(0.2..0.9), rng.gen_range(-0.5..0.5)),
            size: size * rng.gen_range(0.8..1.4),
            life,
            max_life: life,
            color: [g, g, g * 1.02, 0.8],
            gravity: -0.8,
            bounce: 0.0,
        });
    }

    /// Fireball, shrapnel and smoke.
    pub fn spawn_explosion(&mut self, pos: Vec3) {
        let mut rng = rand::thread_rng();
        self.blast = (pos, 1.0);
        for _ in 0..26 {
            let dir = Vec3::new(rng.gen_range(-1.0..1.0), rng.gen_range(-0.1..1.0), rng.gen_range(-1.0..1.0)).normalize_or(Vec3::Y);
            let life = rng.gen_range(0.18..0.45);
            self.push_particle(Particle {
                pos: pos + dir * 0.2,
                vel: dir * rng.gen_range(3.0..11.0),
                size: rng.gen_range(0.22..0.50),
                life,
                max_life: life,
                color: [1.0, rng.gen_range(0.32..0.78), 0.10, 2.8],
                gravity: -1.5,
                bounce: 0.0,
            });
        }
        for _ in 0..14 {
            self.spawn_smoke(pos + Vec3::new(rng.gen_range(-1.2..1.2), rng.gen_range(0.1..1.4), rng.gen_range(-1.2..1.2)), 0.42);
        }
        self.spawn_sparks(pos, Vec2::ZERO, 12);
    }

    /// A bullet that reached the ground.
    pub fn spawn_dirt(&mut self, pos: Vec3) {
        let mut rng = rand::thread_rng();
        for _ in 0..4 {
            let life = rng.gen_range(0.18..0.40);
            self.push_particle(Particle {
                pos: pos + Vec3::Y * 0.05,
                vel: Vec3::new(rng.gen_range(-0.9..0.9), rng.gen_range(1.4..3.8), rng.gen_range(-0.9..0.9)),
                size: rng.gen_range(0.06..0.13),
                life,
                max_life: life,
                color: [0.50, 0.45, 0.36, 0.85],
                gravity: 9.0,
                bounce: 0.0,
            });
        }
    }

    pub fn spawn_dash_dust(&mut self, pos_xz: Vec2, move_dir_xz: Vec2) {
        let mut rng = rand::thread_rng();
        let y = terrain_height(pos_xz.x, pos_xz.y) + 0.12;
        for _ in 0..6 {
            let max_life = rng.gen_range(0.22..0.42);
            self.push_particle(Particle {
                pos: Vec3::new(
                    pos_xz.x + rng.gen_range(-0.25..0.25),
                    y,
                    pos_xz.y + rng.gen_range(-0.25..0.25),
                ),
                vel: Vec3::new(
                    -move_dir_xz.x * rng.gen_range(1.0..3.5) + rng.gen_range(-1.4..1.4),
                    rng.gen_range(0.8..2.6),
                    -move_dir_xz.y * rng.gen_range(1.0..3.5) + rng.gen_range(-1.4..1.4),
                ),
                size: rng.gen_range(0.14..0.26),
                life: max_life,
                max_life,
                color: [0.56, 0.52, 0.42, 0.85],
                gravity: 3.5,
                bounce: 0.1,
            });
        }
    }

    /// Snow carried by the wind around `center`. The flakes land or fade in two seconds.
    pub fn blow_snow(&mut self, center: Vec3) {
        // Leaves most of the particles to the fight.
        if self.particles.len() > Self::MAX_PARTICLES / 2 {
            return;
        }
        let mut rng = rand::thread_rng();
        for _ in 0..2 {
            let mut around = |r: f32| rng.gen_range(-r..r);
            let pos = center + Vec3::new(around(16.0) - 6.0, 5.0 + around(4.0), around(16.0));
            let vel = Vec3::new(7.0 + around(1.5), -2.4 + around(0.6), 1.5 + around(1.0));
            self.push_particle(Particle { pos, vel, size: 0.045, life: 2.0, max_life: 2.0, color: [0.92, 0.95, 1.0, 0.9], gravity: 0.0, bounce: 0.0 });
        }
    }

    /// Water thrown up by a hull or a rotor.
    pub fn spawn_spray(&mut self, pos: Vec3, vel: Vec3, size: f32) {
        let mut rng = rand::thread_rng();
        for _ in 0..2 {
            let mut around = || rng.gen_range(-0.5..0.5_f32);
            let (jitter, kick) = (Vec3::new(around(), 0.0, around()) * size, Vec3::new(around(), around(), around()) * 1.6);
            let max_life = 0.55 + 0.3 * around();
            self.push_particle(Particle { pos: pos + jitter, vel: vel + kick, size: size * 0.42, life: max_life, max_life, color: [0.82, 0.90, 0.94, 0.8], gravity: 6.0, bounce: 0.0 });
        }
    }

    fn push_particle(&mut self, p: Particle) {
        if self.particles.len() >= Self::MAX_PARTICLES {
            self.particles.swap_remove(0);
        }
        self.particles.push(p);
    }

    pub fn update(&mut self, dt: f32) {
        let ceiling = terrain_ceiling();
        self.blast.1 = (self.blast.1 - dt * 3.2).max(0.0);
        self.damage_vignette = (self.damage_vignette - dt * 1.9).max(0.0);
        self.hit_marker = (self.hit_marker - dt * 7.0).max(0.0);
        self.kill_marker = (self.kill_marker - dt * 4.5).max(0.0);
        self.head_marker = (self.head_marker - dt * 1.8).max(0.0);

        // Draw order does not matter, so the dead are swap-removed. The element moved
        // into slot `i` has not been stepped yet and is handled next.
        let mut i = 0;
        while i < self.tracers.len() {
            self.tracers[i].life -= dt;
            if self.tracers[i].life > 0.0 {
                i += 1;
            } else {
                self.tracers.swap_remove(i);
            }
        }

        let mut i = 0;
        while i < self.particles.len() {
            let p = &mut self.particles[i];
            p.life -= dt;
            if p.life <= 0.0 {
                self.particles.swap_remove(i);
                continue;
            }
            i += 1;
            p.vel.y -= p.gravity * dt;
            p.pos += p.vel * dt;

            let rest = p.size * 0.4;
            // Nothing this high can touch the ground.
            if p.pos.y >= ceiling + rest {
                continue;
            }
            let ground = terrain_height(p.pos.x, p.pos.z) + rest;
            if p.pos.y < ground {
                p.pos.y = ground;
                if p.bounce > 0.0 && p.vel.y.abs() > 0.8 {
                    p.vel.y = -p.vel.y * p.bounce;
                    p.vel.x *= 0.65;
                    p.vel.z *= 0.65;
                } else {
                    p.vel = Vec3::ZERO;
                }
            }
        }
    }

    pub fn render(&self, renderer: &mut Renderer) {
        renderer.push_point_light(self.blast.0 + Vec3::Y * 0.6, 14.0, [1.0, 0.58, 0.24], 4.5 * self.blast.1);
        // Rounds in flight
        for t in &self.tracers {
            let delta = t.end - t.start;
            let len = delta.length();
            if len < 0.05 {
                continue;
            }
            let dir = delta / len;
            let pos = t.start + delta * (1.0 - (t.life / t.max_life).clamp(0.0, 1.0));
            // Seen from far away they grow a little, or they would flicker between pixels.
            let far = 1.0 + pos.distance(renderer.camera_pos()) * 0.010;
            // Tracer mesh spans -0.9..+0.9 along Z with base radius ~0.046.
            let model = Mat4::from_scale_rotation_translation(Vec3::new(0.62 * far, 0.62 * far, BULLET_LEN / 1.8), Quat::from_rotation_arc(Vec3::Z, dir), pos);
            renderer.submit(MeshId::Tracer, InstanceRaw::new(model, t.color), pos, BULLET_LEN + far);
            let c = [t.color[0], t.color[1], t.color[2]].map(|v| (v * 255.0) as u8);
            glow(renderer, pos, 0.10 * far, c, 1.0);
        }

        // Particles (blood, concrete sparks, dust, muzzle flecks, flames)
        for p in &self.particles {
            let frac = (p.life / p.max_life).clamp(0.0, 1.0);
            let s = if p.gravity < 0.0 {
                // Buoyant flame particles expand gently as they shoot forward.
                p.size * (0.75 + (1.0 - frac) * 1.55)
            } else {
                p.size * (0.45 + 0.55 * frac)
            };
            let model = Mat4::from_scale_rotation_translation(Vec3::splat(s), Quat::IDENTITY, p.pos);
            let col = if p.color[3] > 1.0 {
                [p.color[0], p.color[1], p.color[2], 1.1 + (p.color[3] - 1.0) * frac]
            } else {
                [p.color[0], p.color[1], p.color[2], p.color[3] * frac]
            };
            renderer.submit(
                MeshId::Particle,
                InstanceRaw::new(model, col),
                p.pos,
                s + 0.25,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn submit_hud(
        &self,
        renderer: &mut Renderer,
        camera: &TacticalCamera,
        player: &Player,
        zombies: &ZombieManager,
        allies: &AllyManager,
        mouse_pos: Vec2,
        screen_w: f32,
        screen_h: f32,
        menu_open: bool,
    ) {
        let aspect = (screen_w / screen_h.max(1.0)).max(0.5);

        // 1. World-space mini health bars above damaged alive zombies
        zombies.for_each_damaged(|head_pos, ratio| {
            let Some(uv) = camera.world_to_screen01(head_pos) else {
                return;
            };
            if !(0.0..=1.0).contains(&uv.x) || !(0.0..=1.0).contains(&uv.y) {
                return;
            }
            let w = 0.028;
            let h = 0.0055;
            renderer.submit_hud_rect(
                uv.x - w * 0.5 - 0.001,
                uv.y - h * 0.5 - 0.001,
                w + 0.002,
                h + 0.002,
                [0.05, 0.05, 0.05, 0.78],
            );
            renderer.submit_hud_rect(
                uv.x - w * 0.5,
                uv.y - h * 0.5,
                w * ratio,
                h,
                [0.92, 0.20, 0.16, 0.92],
            );
        });

        // 1b. World-space green mini health bars above damaged allies
        allies.for_each_damaged(|head_pos, ratio, vital| {
            let Some(uv) = camera.world_to_screen01(head_pos) else {
                return;
            };
            if !(0.0..=1.0).contains(&uv.x) || !(0.0..=1.0).contains(&uv.y) {
                return;
            }
            let w = 0.028;
            let h = 0.0055;
            renderer.submit_hud_rect(
                uv.x - w * 0.5 - 0.001,
                uv.y - h * 0.5 - 0.001,
                w + 0.002,
                h + 0.002,
                [0.04, 0.06, 0.04, 0.78],
            );
            renderer.submit_hud_rect(
                uv.x - w * 0.5,
                uv.y - h * 0.5,
                w * ratio.clamp(0.0, 1.0),
                h,
                if vital == Vital::Up { [0.26, 0.88, 0.36, 0.94] } else { [0.98, 0.66, 0.16, 0.96] },
            );
            if let Vital::Down(left) = vital {
                // Red cross and the seconds left.
                let (s, y) = (0.020, uv.y - 0.026);
                renderer.submit_hud_rect(uv.x - s * 0.5 / aspect, y - s * 0.17, s / aspect, s * 0.34, [1.0, 0.16, 0.12, 0.95]);
                renderer.submit_hud_rect(uv.x - s * 0.17 / aspect, y - s * 0.5, s * 0.34 / aspect, s, [1.0, 0.16, 0.12, 0.95]);
                let mut t = StackText::<8>::new();
                let _ = write!(t, "{left:.0}");
                draw_text(renderer, t.as_str(), uv.x + s * 0.8 / aspect, y - 0.007, 0.010 / aspect, 0.014, [1.0, 0.86, 0.62, 0.95]);
            }
        });

        // 2. Top-left tactical player status bars (HP, Stamina, Ammo pips/bar, Dash, Text readouts)
        let panel_x = 0.020;
        let panel_y = 0.028;
        let bar_w = 0.195;

        // Backing card
        let card_h = if !menu_open { 0.192 } else { 0.106 };
        renderer.submit_hud_rect(
            panel_x - 0.008,
            panel_y - 0.012,
            bar_w + 0.016,
            card_h,
            [0.04, 0.05, 0.04, 0.58],
        );
        renderer.submit_hud_rect(
            panel_x - 0.008,
            panel_y - 0.012,
            0.0028,
            card_h,
            [0.68, 0.74, 0.44, 0.82],
        );

        // HP bar
        let hp_ratio = (player.hp / player.max_hp).clamp(0.0, 1.0);
        let hp_col = if hp_ratio > 0.55 {
            [0.28, 0.82, 0.36, 0.95]
        } else if hp_ratio > 0.25 {
            [0.95, 0.72, 0.18, 0.95]
        } else {
            [0.94, 0.20, 0.16, 0.96]
        };
        renderer.submit_hud_rect(panel_x, panel_y, bar_w, 0.022, [0.10, 0.10, 0.10, 0.86]);
        renderer.submit_hud_rect(
            panel_x + 0.002,
            panel_y + 0.003,
            (bar_w - 0.004) * hp_ratio,
            0.016,
            hp_col,
        );

        // Stamina bar (cyan)
        let stam_y = panel_y + 0.030;
        let stam_ratio = (player.stamina / player.max_stamina).clamp(0.0, 1.0);
        renderer.submit_hud_rect(panel_x, stam_y, bar_w, 0.012, [0.08, 0.10, 0.12, 0.85]);
        renderer.submit_hud_rect(
            panel_x + 0.0015,
            stam_y + 0.002,
            (bar_w - 0.003) * stam_ratio,
            0.008,
            [0.24, 0.80, 0.94, 0.92],
        );

        // Ammo pips (<= 32 rounds) or continuous gauge (> 32 rounds, e.g. M249/Flamethrower)
        let ammo_y = panel_y + 0.052;
        if player.is_reloading() {
            let prog = player.reload_progress();
            renderer.submit_hud_rect(panel_x, ammo_y, bar_w, 0.018, [0.12, 0.10, 0.06, 0.88]);
            renderer.submit_hud_rect(
                panel_x + 0.002,
                ammo_y + 0.003,
                (bar_w - 0.004) * prog,
                0.012,
                [0.98, 0.78, 0.22, 0.96],
            );
        } else if player.max_ammo > 0 && player.max_ammo <= 32 {
            let pip_count = player.max_ammo;
            let gap = 0.0018;
            let pip_w = ((bar_w - gap * (pip_count - 1) as f32) / pip_count as f32).max(0.001);
            let low_thresh = (pip_count / 5).max(3);
            for i in 0..pip_count {
                let x = panel_x + i as f32 * (pip_w + gap);
                let col = if i < player.ammo {
                    if player.ammo <= low_thresh {
                        [0.98, 0.36, 0.18, 0.95]
                    } else {
                        [0.96, 0.72, 0.20, 0.95]
                    }
                } else {
                    [0.18, 0.16, 0.12, 0.55]
                };
                renderer.submit_hud_rect(x, ammo_y, pip_w, 0.018, col);
            }
        } else {
            let max_a = player.max_ammo.max(1) as f32;
            let ratio = (player.ammo as f32 / max_a).clamp(0.0, 1.0);
            let col = if ratio <= 0.20 {
                [0.98, 0.36, 0.18, 0.95]
            } else {
                [0.96, 0.72, 0.20, 0.95]
            };
            renderer.submit_hud_rect(panel_x, ammo_y, bar_w, 0.018, [0.12, 0.10, 0.06, 0.88]);
            renderer.submit_hud_rect(
                panel_x + 0.002,
                ammo_y + 0.003,
                (bar_w - 0.004) * ratio,
                0.012,
                col,
            );
        }

        // Dash readiness mini indicator
        let dash_y = panel_y + 0.077;
        let dash_ready = 1.0 - (player.dash_cooldown / Player::DASH_COOLDOWN).clamp(0.0, 1.0);
        renderer.submit_hud_rect(panel_x, dash_y, bar_w * 0.45, 0.006, [0.08, 0.10, 0.10, 0.75]);
        renderer.submit_hud_rect(
            panel_x,
            dash_y,
            bar_w * 0.45 * dash_ready,
            0.006,
            if dash_ready >= 0.999 {
                [0.85, 0.96, 0.70, 0.92]
            } else {
                [0.45, 0.55, 0.45, 0.75]
            },
        );

        // Clean compact HUD text readouts when menu is closed
        if !menu_open {
            let char_h = 0.0135;
            let char_w = (char_h * 5.2 / 7.0) / aspect;
            let row_step = 0.0205;
            let text_y = panel_y + 0.094;
            let stats = player.inventory.active_stats();

            let mut line = StackText::<48>::new();
            if player.is_reloading() {
                let _ = write!(line, "{}  RELOADING", stats.name);
                draw_text(
                    renderer,
                    line.as_str(),
                    panel_x,
                    text_y,
                    char_w,
                    char_h,
                    [0.98, 0.80, 0.28, 0.96],
                );
            } else {
                let _ = write!(line, "{}  {}/{}", stats.name, player.ammo, player.max_ammo);
                draw_text(
                    renderer,
                    line.as_str(),
                    panel_x,
                    text_y,
                    char_w,
                    char_h,
                    [0.94, 0.96, 0.88, 0.96],
                );
            }

            let mut gold_line = StackText::<32>::new();
            let _ = write!(gold_line, "GOLD: {}", player.gold);
            draw_text(
                renderer,
                gold_line.as_str(),
                panel_x,
                text_y + row_step,
                char_w,
                char_h,
                [0.98, 0.82, 0.26, 0.96],
            );

            let mut xp_line = StackText::<40>::new();
            let _ = write!(
                xp_line,
                "LVL {}  XP {}/{}",
                player.level, player.xp, player.xp_to_next
            );
            draw_text(
                renderer,
                xp_line.as_str(),
                panel_x,
                text_y + row_step * 2.0,
                char_w,
                char_h,
                [0.58, 0.90, 0.94, 0.95],
            );

            let mut squad_line = StackText::<32>::new();
            let _ = write!(squad_line, "SQUAD: {}", allies.count());
            draw_text(
                renderer,
                squad_line.as_str(),
                panel_x,
                text_y + row_step * 3.0,
                char_w,
                char_h,
                [0.56, 0.92, 0.56, 0.95],
            );

            // Bottom-center subtle key hint strip
            let hint_h = 0.0125;
            let hint_w = (hint_h * 5.2 / 7.0) / aspect;
            let strip_w = 0.52;
            let strip_x = 0.5 - strip_w * 0.5;
            let strip_y = 0.950;
            renderer.submit_hud_rect(strip_x, strip_y, strip_w, 0.028, [0.04, 0.05, 0.04, 0.44]);
            draw_text_centered(
                renderer,
                "C: FPS/3RD   V: COMMAND   B: SHOP   1-5: WEAPONS   ESC: MENU",
                0.5,
                strip_y + 0.008,
                hint_w,
                hint_h,
                [0.86, 0.88, 0.80, 0.82],
            );
        }

        // 3. Top-right wave progress bar & wave pips (nobody attacks on the open sea)
        if zombies.map_id != MapId::Carrier {
        let wave_w = 0.175;
        let wave_x = 1.0 - 0.020 - wave_w;
        let wave_y = 0.028;

        renderer.submit_hud_rect(
            wave_x - 0.008,
            wave_y - 0.012,
            wave_w + 0.016,
            0.062,
            [0.05, 0.04, 0.04, 0.58],
        );
        renderer.submit_hud_rect(
            wave_x + wave_w + 0.0052,
            wave_y - 0.012,
            0.0028,
            0.062,
            [0.88, 0.34, 0.22, 0.85],
        );

        let (progress, bar_col) = if zombies.wave_pause > 0.0 {
            let p = 1.0 - (zombies.wave_pause / 2.6).clamp(0.0, 1.0);
            (p, [0.36, 0.82, 0.54, 0.92])
        } else {
            let total = zombies.total_wave_zombies.max(1) as f32;
            let rem = zombies.remaining_in_wave() as f32;
            ((rem / total).clamp(0.0, 1.0), [0.92, 0.30, 0.20, 0.95])
        };

        renderer.submit_hud_rect(wave_x, wave_y, wave_w, 0.020, [0.12, 0.08, 0.08, 0.86]);
        renderer.submit_hud_rect(
            wave_x + (wave_w - 0.004) * (1.0 - progress) + 0.002,
            wave_y + 0.003,
            (wave_w - 0.004) * progress,
            0.014,
            bar_col,
        );

        // Wave number pips (up to 12)
        let pip_total = zombies.wave.min(12);
        let p_w = 0.009;
        let p_gap = 0.004;
        for i in 0..pip_total {
            let x = wave_x + wave_w - (i + 1) as f32 * (p_w + p_gap) + p_gap;
            renderer.submit_hud_rect(x, wave_y + 0.029, p_w, 0.009, [0.95, 0.62, 0.24, 0.92]);
        }
        }

        // 4. Red screen vignette on player damage (or subtle low-HP pulse)
        let low_hp_pulse = if player.alive && hp_ratio < 0.30 {
            ((1.0 - hp_ratio / 0.30) * 0.32).clamp(0.0, 0.32)
        } else {
            0.0
        };
        let vig = self.damage_vignette.max(low_hp_pulse);
        if vig > 0.01 {
            let thick = 0.045 + vig * 0.085;
            let a = vig * 0.48;
            let col = [0.85, 0.06, 0.05, a];
            renderer.submit_hud_rect(0.0, 0.0, 1.0, thick, col);
            renderer.submit_hud_rect(0.0, 1.0 - thick, 1.0, thick, col);
            renderer.submit_hud_rect(0.0, thick, thick / aspect * 1.4, 1.0 - thick * 2.0, col);
            renderer.submit_hud_rect(
                1.0 - thick / aspect * 1.4,
                thick,
                thick / aspect * 1.4,
                1.0 - thick * 2.0,
                col,
            );
        }

        // 5. Game Over dark overlay + subtle red center stripe
        if !player.alive {
            renderer.submit_hud_rect(0.0, 0.0, 1.0, 1.0, [0.05, 0.02, 0.02, 0.58]);
            renderer.submit_hud_rect(0.28, 0.46, 0.44, 0.08, [0.14, 0.03, 0.03, 0.78]);
            renderer.submit_hud_rect(0.28, 0.46, 0.44, 0.005, [0.95, 0.22, 0.16, 0.95]);
            renderer.submit_hud_rect(0.28, 0.535, 0.44, 0.005, [0.95, 0.22, 0.16, 0.95]);
        } else if !menu_open {
            // 6. Crisp dynamic crosshair: centered in FPS mode, at mouse cursor in 3rd-person
            let (mx, my) = if camera.is_fps() {
                (0.5, 0.5)
            } else {
                (
                    (mouse_pos.x / screen_w.max(1.0)).clamp(0.0, 1.0),
                    (mouse_pos.y / screen_h.max(1.0)).clamp(0.0, 1.0),
                )
            };
            let spread = 0.0075
                + player.recoil * 0.016
                + if player.is_sprinting {
                    0.006
                } else if player.is_moving {
                    0.0025
                } else {
                    0.0
                };
            let len_y = 0.011;
            let len_x = len_y / aspect;
            let gap_x = spread / aspect;
            let gap_y = spread;
            let th_y = 0.0026;
            let th_x = th_y / aspect;

            let col = if self.kill_marker > 0.1 {
                [1.0, 0.26, 0.18, 0.98]
            } else if self.hit_marker > 0.1 {
                [1.0, 0.86, 0.24, 0.98]
            } else if player.is_reloading() {
                [0.95, 0.74, 0.24, 0.82]
            } else {
                [0.96, 0.98, 0.90, 0.92]
            };

            if self.head_marker > 0.02 {
                let a = self.head_marker.min(0.6) / 0.6;
                draw_text_centered(renderer, "HEADSHOT", mx, my + 0.040, 0.0085 / aspect * 1.4, 0.016, [1.0, 0.42, 0.22, a]);
            }
            // With the sights up they are the crosshair: only the dot stays.
            if player.sights > 0.6 {
                let d = 0.0040;
                renderer.submit_hud_rect(mx - d * 0.5 / aspect, my - d * 0.5, d / aspect, d, [1.0, 0.16, 0.10, 0.95]);
                return;
            }
            // Horizontal arms
            renderer.submit_hud_rect(mx - gap_x - len_x, my - th_y * 0.5, len_x, th_y, col);
            renderer.submit_hud_rect(mx + gap_x, my - th_y * 0.5, len_x, th_y, col);
            // Vertical arms
            renderer.submit_hud_rect(mx - th_x * 0.5, my - gap_y - len_y, th_x, len_y, col);
            renderer.submit_hud_rect(mx - th_x * 0.5, my + gap_y, th_x, len_y, col);
            // Center dot
            renderer.submit_hud_rect(
                mx - th_x * 0.5,
                my - th_y * 0.5,
                th_x,
                th_y,
                [1.0, 0.35, 0.20, 0.92],
            );
        }
    }
}
