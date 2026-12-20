use glam::{Mat4, Quat, Vec2, Vec3};
use rand::Rng;

use crate::engine::camera::TacticalCamera;
use crate::engine::mesh::terrain_height;
use crate::engine::renderer::Renderer;
use crate::engine::types::{InstanceRaw, MeshId};
use crate::game::player::Player;
use crate::game::zombie::ZombieManager;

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
}

impl Default for Effects {
    fn default() -> Self {
        Self::new()
    }
}

impl Effects {
    const MAX_PARTICLES: usize = 650;
    const MAX_TRACERS: usize = 48;

    pub fn new() -> Self {
        Self {
            tracers: Vec::with_capacity(Self::MAX_TRACERS),
            particles: Vec::with_capacity(Self::MAX_PARTICLES),
            damage_vignette: 0.0,
            hit_marker: 0.0,
            kill_marker: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.tracers.clear();
        self.particles.clear();
        self.damage_vignette = 0.0;
        self.hit_marker = 0.0;
        self.kill_marker = 0.0;
    }

    pub fn trigger_damage(&mut self, strength: f32) {
        self.damage_vignette = (self.damage_vignette + strength).min(1.0);
    }

    pub fn trigger_hit_marker(&mut self, killed: bool) {
        self.hit_marker = 1.0;
        if killed {
            self.kill_marker = 1.0;
        }
    }

    pub fn spawn_tracer(&mut self, start: Vec3, end: Vec3, hot_hit: bool) {
        if self.tracers.len() >= Self::MAX_TRACERS {
            self.tracers.remove(0);
        }
        let color = if hot_hit {
            [1.0, 0.72, 0.22, 2.6]
        } else {
            [1.0, 0.88, 0.42, 2.1]
        };
        self.tracers.push(Tracer {
            start,
            end,
            life: 0.075,
            max_life: 0.075,
            color,
        });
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

    pub fn spawn_blood(&mut self, pos: Vec3, impact_dir_xz: Vec2, is_kill: bool) {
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
                color: [0.68 * dark, 0.04 * dark, 0.04 * dark, 1.0],
                gravity: 16.5,
                bounce: 0.22,
            });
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

    fn push_particle(&mut self, p: Particle) {
        if self.particles.len() >= Self::MAX_PARTICLES {
            self.particles.swap_remove(0);
        }
        self.particles.push(p);
    }

    pub fn update(&mut self, dt: f32) {
        self.damage_vignette = (self.damage_vignette - dt * 1.9).max(0.0);
        self.hit_marker = (self.hit_marker - dt * 7.0).max(0.0);
        self.kill_marker = (self.kill_marker - dt * 4.5).max(0.0);

        for t in &mut self.tracers {
            t.life -= dt;
        }
        self.tracers.retain(|t| t.life > 0.0);

        for p in &mut self.particles {
            p.life -= dt;
            p.vel.y -= p.gravity * dt;
            p.pos += p.vel * dt;

            let ground = terrain_height(p.pos.x, p.pos.z) + p.size * 0.4;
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
        self.particles.retain(|p| p.life > 0.0);
    }

    pub fn render(&self, renderer: &mut Renderer) {
        // Glowing bullet tracers oriented from start -> end
        for t in &self.tracers {
            let delta = t.end - t.start;
            let len = delta.length();
            if len < 0.05 {
                continue;
            }
            let dir = delta / len;
            let mid = (t.start + t.end) * 0.5;
            let rot = Quat::from_rotation_arc(Vec3::Z, dir);
            let frac = (t.life / t.max_life).clamp(0.0, 1.0);
            // Tracer mesh spans -0.9..+0.9 along Z (length 1.8) with base radius ~0.046.
            let thickness = 0.85 + 0.65 * frac;
            let model = Mat4::from_scale_rotation_translation(
                Vec3::new(thickness, thickness, len / 1.8),
                rot,
                mid,
            );
            // Keep alpha > 1.0 while alive so renderer treats tracers as emissive.
            let emissive_alpha = 1.15 + (t.color[3] - 1.0) * frac;
            renderer.submit(
                MeshId::Tracer,
                InstanceRaw {
                    model: model.to_cols_array_2d(),
                    color: [t.color[0], t.color[1], t.color[2], emissive_alpha],
                },
                mid,
                len * 0.5 + 0.5,
            );
        }

        // Particles (blood, concrete sparks, dust, muzzle flecks)
        for p in &self.particles {
            let frac = (p.life / p.max_life).clamp(0.0, 1.0);
            let s = p.size * (0.45 + 0.55 * frac);
            let model = Mat4::from_scale_rotation_translation(Vec3::splat(s), Quat::IDENTITY, p.pos);
            let col = if p.color[3] > 1.0 {
                [p.color[0], p.color[1], p.color[2], 1.1 + (p.color[3] - 1.0) * frac]
            } else {
                [p.color[0], p.color[1], p.color[2], p.color[3] * frac]
            };
            renderer.submit(
                MeshId::Particle,
                InstanceRaw {
                    model: model.to_cols_array_2d(),
                    color: col,
                },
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
        mouse_pos: Vec2,
        screen_w: f32,
        screen_h: f32,
    ) {
        let aspect = (screen_w / screen_h.max(1.0)).max(0.5);

        // 1. World-space mini health bars above damaged alive zombies
        for z in &zombies.zombies {
            if !z.is_alive() || z.hp >= z.max_hp - 0.1 {
                continue;
            }
            let Some(uv) = camera.world_to_screen01(z.head_world_pos()) else {
                continue;
            };
            if !(0.0..=1.0).contains(&uv.x) || !(0.0..=1.0).contains(&uv.y) {
                continue;
            }
            let w = if z.kind == crate::game::zombie::ZombieKind::Brute {
                0.042
            } else {
                0.028
            };
            let h = 0.0055;
            let ratio = (z.hp / z.max_hp).clamp(0.0, 1.0);
            renderer.submit_hud_rect(uv.x - w * 0.5 - 0.001, uv.y - h * 0.5 - 0.001, w + 0.002, h + 0.002, [0.05, 0.05, 0.05, 0.78]);
            renderer.submit_hud_rect(uv.x - w * 0.5, uv.y - h * 0.5, w * ratio, h, [0.92, 0.20, 0.16, 0.92]);
        }

        // 2. Top-left tactical player status bars (HP, Stamina, Ammo pips + Reload bar)
        let panel_x = 0.020;
        let panel_y = 0.028;
        let bar_w = 0.195;

        // Backing card
        renderer.submit_hud_rect(panel_x - 0.008, panel_y - 0.012, bar_w + 0.016, 0.106, [0.04, 0.05, 0.04, 0.58]);
        renderer.submit_hud_rect(panel_x - 0.008, panel_y - 0.012, 0.0028, 0.106, [0.68, 0.74, 0.44, 0.82]);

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
        renderer.submit_hud_rect(panel_x + 0.002, panel_y + 0.003, (bar_w - 0.004) * hp_ratio, 0.016, hp_col);

        // Stamina bar (cyan)
        let stam_y = panel_y + 0.030;
        let stam_ratio = (player.stamina / player.max_stamina).clamp(0.0, 1.0);
        renderer.submit_hud_rect(panel_x, stam_y, bar_w, 0.012, [0.08, 0.10, 0.12, 0.85]);
        renderer.submit_hud_rect(panel_x + 0.0015, stam_y + 0.002, (bar_w - 0.003) * stam_ratio, 0.008, [0.24, 0.80, 0.94, 0.92]);

        // Ammo pips / reload progress bar
        let ammo_y = panel_y + 0.052;
        if player.is_reloading() {
            let prog = player.reload_progress();
            renderer.submit_hud_rect(panel_x, ammo_y, bar_w, 0.018, [0.12, 0.10, 0.06, 0.88]);
            renderer.submit_hud_rect(panel_x + 0.002, ammo_y + 0.003, (bar_w - 0.004) * prog, 0.012, [0.98, 0.78, 0.22, 0.96]);
        } else {
            let pip_count = player.max_ammo;
            let gap = 0.0018;
            let pip_w = (bar_w - gap * (pip_count - 1) as f32) / pip_count as f32;
            for i in 0..pip_count {
                let x = panel_x + i as f32 * (pip_w + gap);
                let col = if i < player.ammo {
                    if player.ammo <= 6 {
                        [0.98, 0.36, 0.18, 0.95]
                    } else {
                        [0.96, 0.72, 0.20, 0.95]
                    }
                } else {
                    [0.18, 0.16, 0.12, 0.55]
                };
                renderer.submit_hud_rect(x, ammo_y, pip_w, 0.018, col);
            }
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

        // 3. Top-right wave progress bar & wave pips
        let wave_w = 0.175;
        let wave_x = 1.0 - 0.020 - wave_w;
        let wave_y = 0.028;

        renderer.submit_hud_rect(wave_x - 0.008, wave_y - 0.012, wave_w + 0.016, 0.062, [0.05, 0.04, 0.04, 0.58]);
        renderer.submit_hud_rect(wave_x + wave_w + 0.0052, wave_y - 0.012, 0.0028, 0.062, [0.88, 0.34, 0.22, 0.85]);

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
        } else {
            // 6. Crisp dynamic crosshair at mouse cursor
            let mx = (mouse_pos.x / screen_w.max(1.0)).clamp(0.0, 1.0);
            let my = (mouse_pos.y / screen_h.max(1.0)).clamp(0.0, 1.0);
            let spread = 0.0075
                + player.recoil * 0.009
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

            // Horizontal arms
            renderer.submit_hud_rect(mx - gap_x - len_x, my - th_y * 0.5, len_x, th_y, col);
            renderer.submit_hud_rect(mx + gap_x, my - th_y * 0.5, len_x, th_y, col);
            // Vertical arms
            renderer.submit_hud_rect(mx - th_x * 0.5, my - gap_y - len_y, th_x, len_y, col);
            renderer.submit_hud_rect(mx - th_x * 0.5, my + gap_y, th_x, len_y, col);
            // Center dot
            renderer.submit_hud_rect(mx - th_x * 0.5, my - th_y * 0.5, th_x, th_y, [1.0, 0.35, 0.20, 0.92]);
        }
    }
}
