use glam::{Mat4, Quat, Vec2, Vec3};

use toaster_engine::camera::TacticalCamera;
use crate::game::models::terrain_height;
use toaster_engine::renderer::Renderer;
use toaster_engine::types::InstanceRaw;
use crate::game::ids::MeshId;
use crate::game::effects::Effects;
use crate::game::world::{DROPSHIP_PAD, DROPSHIP_YAW};

/// Timeline (seconds) of the LV-426 dropship insertion.
const T_FLY_END: f32 = 5.5; // high-speed approach, nose first
const T_HOVER_END: f32 = 8.5; // VTOL pivot 180 deg + vertical descent
const T_RAMP: f32 = 9.3; // touchdown settle, ramp lowered
const T_DEPLOY_END: f32 = 12.8; // marines disembark into a firing arc
const T_END: f32 = 13.6; // hand camera back to the player

const HOVER_HEIGHT: f32 = 10.0;
const FLY_START: Vec3 = Vec3::new(38.0, 42.0, -105.0);
const LIVERY: [f32; 4] = [0.78, 0.82, 0.80, 1.0];

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CinematicEvent {
    None,
    /// Ramp is down: spawn the marine squad + player on the ramp.
    Deploy,
    /// Cinematic finished (or skipped): return control to the player.
    Finished,
}

/// Scripted dropship landing cinematic. Owns only a handful of floats; zero heap work per frame.
pub struct DropshipCinematic {
    pub active: bool,
    pub t: f32,
    deployed: bool,
    ship_pos: Vec3,
    ship_yaw: f32,
    ship_pitch: f32,
    thrust: f32,
}

#[inline]
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t)
}

impl Default for DropshipCinematic {
    fn default() -> Self {
        Self::new()
    }
}

impl DropshipCinematic {
    pub fn new() -> Self {
        Self {
            active: false,
            t: 0.0,
            deployed: false,
            ship_pos: Self::landed_pos(),
            ship_yaw: DROPSHIP_YAW,
            ship_pitch: 0.0,
            thrust: 0.0,
        }
    }

    /// Position of the ship and power of its engines (0..1).
    pub fn engine(&self) -> (Vec3, f32) {
        (self.ship_pos, self.thrust)
    }

    /// Before touchdown.
    pub fn airborne(&self) -> bool {
        self.t < T_HOVER_END
    }

    fn landed_pos() -> Vec3 {
        Vec3::new(
            DROPSHIP_PAD.x,
            terrain_height(DROPSHIP_PAD.x, DROPSHIP_PAD.y),
            DROPSHIP_PAD.y,
        )
    }

    /// World XZ where the ramp touches the ground (ship yaw = PI => ramp faces +Z).
    pub fn ramp_foot() -> Vec2 {
        DROPSHIP_PAD + Vec2::new(0.0, 8.2)
    }

    pub fn start(&mut self) {
        self.active = true;
        self.t = 0.0;
        self.deployed = false;
        self.evaluate();
    }

    /// Instantly settles the ship on the pad (used when skipping or leaving the cinematic).
    pub fn settle(&mut self) {
        self.active = false;
        self.ship_pos = Self::landed_pos();
        self.ship_yaw = DROPSHIP_YAW;
        self.ship_pitch = 0.0;
        self.thrust = 0.0;
    }

    fn evaluate(&mut self) {
        let landed = Self::landed_pos();
        let hover = landed + Vec3::Y * HOVER_HEIGHT;
        let t = self.t;

        if t < T_FLY_END {
            let k = ease_out(t / T_FLY_END);
            // Curved approach: bend the path sideways so the silhouette sweeps across the sky.
            let mid = (FLY_START + hover) * 0.5 + Vec3::new(-26.0, 6.0, 0.0);
            let a = FLY_START.lerp(mid, k);
            let b = mid.lerp(hover, k);
            self.ship_pos = a.lerp(b, k);
            let dir = (b - a).normalize_or(Vec3::Z);
            self.ship_yaw = dir.x.atan2(dir.z);
            self.ship_pitch = 0.22 * (1.0 - k); // nose-down while fast
            self.thrust = 0.35 + 0.65 * k;
        } else if t < T_HOVER_END {
            let k = (t - T_FLY_END) / (T_HOVER_END - T_FLY_END);
            let approach_yaw = {
                let mid = (FLY_START + hover) * 0.5 + Vec3::new(-26.0, 6.0, 0.0);
                let d = (hover - mid).normalize_or(Vec3::Z);
                d.x.atan2(d.z)
            };
            // Shortest-arc VTOL pivot onto the landing heading
            let mut delta = DROPSHIP_YAW - approach_yaw;
            while delta > std::f32::consts::PI {
                delta -= std::f32::consts::TAU;
            }
            while delta < -std::f32::consts::PI {
                delta += std::f32::consts::TAU;
            }
            self.ship_yaw = approach_yaw + delta * smooth(k * 1.4);
            self.ship_pos = landed + Vec3::Y * (HOVER_HEIGHT * (1.0 - smooth(k)));
            self.ship_pitch = -0.06 * (k * std::f32::consts::PI).sin();
            self.thrust = 1.0;
        } else {
            self.ship_pos = landed;
            self.ship_yaw = DROPSHIP_YAW;
            self.ship_pitch = 0.0;
            self.thrust = (1.0 - (t - T_HOVER_END) / 1.2).clamp(0.0, 1.0);
        }
    }

    /// Advances the timeline, drives the camera and VTOL effects. `skip` jumps to the end.
    pub fn update(
        &mut self,
        dt: f32,
        skip: bool,
        camera: &mut TacticalCamera,
        effects: &mut Effects,
    ) -> CinematicEvent {
        if !self.active {
            return CinematicEvent::None;
        }

        if skip {
            self.t = T_END;
        } else {
            self.t += dt;
        }
        self.evaluate();

        // VTOL thrust plumes + rotor-wash dust (only while airborne / settling)
        let landed_y = Self::landed_pos().y;
        if self.thrust > 0.05 && !skip {
            let rot = Quat::from_rotation_y(self.ship_yaw);
            for sx in [-5.1_f32, 5.1] {
                let port = self.ship_pos + rot * Vec3::new(sx, 1.9, 0.0);
                if self.t > T_FLY_END - 0.8 {
                    effects.spawn_flame_jet(port, Vec3::new(0.0, -1.0, 0.0));
                } else {
                    effects.spawn_flame_jet(port, rot * Vec3::new(0.0, -0.2, -1.0));
                }
            }
            let altitude = self.ship_pos.y - landed_y;
            if altitude < 9.0 && self.t > T_FLY_END {
                let foot = Vec2::new(self.ship_pos.x, self.ship_pos.z);
                for k in 0..3 {
                    let a = self.t * 7.3 + k as f32 * 2.09;
                    let off = Vec2::new(a.cos(), a.sin()) * (3.5 + (1.0 - altitude / 9.0) * 4.0);
                    effects.spawn_dash_dust(foot + off, off.normalize_or(Vec2::Y));
                }
            }
        }

        // Touchdown jolt
        if self.t >= T_HOVER_END && self.t - dt < T_HOVER_END && !skip {
            camera.add_shake(0.55, 0.35);
        }

        // Camera direction: low ground shot tracking the approach, then the ramp.
        let pad = Self::landed_pos();
        let ramp = Self::ramp_foot();
        let ramp3 = Vec3::new(ramp.x, pad.y, ramp.y);
        let (eye, look) = if self.t < T_HOVER_END {
            let k = smooth(self.t / T_HOVER_END);
            let eye = pad + Vec3::new(17.0 - 4.0 * k, 2.2 + 1.5 * k, 21.0 - 3.0 * k);
            (eye, self.ship_pos + Vec3::Y * 2.0)
        } else {
            let k = smooth((self.t - T_HOVER_END) / (T_END - T_HOVER_END));
            let eye = ramp3 + Vec3::new(9.0 - 2.0 * k, 3.2 + 3.0 * k, 11.0 + 3.0 * k);
            (eye, ramp3 + Vec3::new(0.0, 1.2, -1.5 + 2.0 * k))
        };
        camera.cinematic = Some((eye, look));

        if !self.deployed && self.t >= T_RAMP {
            self.deployed = true;
            return CinematicEvent::Deploy;
        }
        if self.t >= T_END {
            self.active = false;
            camera.cinematic = None;
            return CinematicEvent::Finished;
        }
        CinematicEvent::None
    }

    /// True once marines are allowed to walk (ramp down) - used to hide the player before that.
    pub fn marines_visible(&self) -> bool {
        !self.active || self.t >= T_RAMP
    }

    /// Letterbox bars are drawn until the squad is deployed.
    pub fn letterbox(&self) -> f32 {
        if !self.active {
            return 0.0;
        }
        let fade_out = ((T_END - self.t) / (T_END - T_DEPLOY_END)).clamp(0.0, 1.0);
        let fade_in = (self.t / 0.6).clamp(0.0, 1.0);
        fade_in.min(fade_out)
    }

    /// Draws the dropship (airborne or landed) plus emissive engine glow cores.
    pub fn render(&self, renderer: &mut Renderer) {
        let rot = Quat::from_rotation_y(self.ship_yaw) * Quat::from_rotation_x(self.ship_pitch);
        draw_dropship(renderer, self.ship_pos, rot, self.thrust);
    }
}

/// Dropship at any attitude, with the glow of its engines.
pub fn draw_dropship(renderer: &mut Renderer, pos: Vec3, rot: Quat, thrust: f32) {
    let model = Mat4::from_rotation_translation(rot, pos);
    renderer.submit(
        MeshId::Dropship,
        InstanceRaw::new(model, LIVERY),
        pos + Vec3::Y * 2.5,
        9.5,
    );

    if thrust > 0.05 {
        for sx in [-5.1_f32, 5.1] {
            let c = pos + rot * Vec3::new(sx, 1.85, 0.0);
            let m = Mat4::from_scale_rotation_translation(Vec3::new(1.1, 0.25, 1.1), rot, c);
            renderer.submit(
                MeshId::Particle,
                InstanceRaw::new(
                    m,
                    // HDR alpha > 1 => emissive core that blooms in PHOTOREAL
                    [1.0, 0.62, 0.28, 1.0 + 2.2 * thrust],
                ),
                c,
                1.5,
            );
        }
    }
}
