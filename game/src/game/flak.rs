//! Anti-aircraft batteries of the island. They fill the sky and hit nobody: their gunners always
//! aim behind the target.

use std::f32::consts::PI;

use glam::{Mat4, Quat, Vec2, Vec3};
use rand::Rng;

use toaster_engine::renderer::Renderer;
use toaster_engine::types::InstanceRaw;

use crate::game::ids::{MapId, MeshId};
use crate::game::models::flak::*;
use crate::game::models::terrain_height;
use crate::game::ordnance::Ordnance;
use crate::game::soldier::{self, Outfit, SoldierPose};
use crate::game::sound::bank::Sfx;
use crate::game::track::wrap;
use crate::game::weapons::WeaponKind;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Gun {
    /// Two 23 mm barrels: long bursts of tracers.
    Twin,
    /// One big shell at a time, that bursts in black smoke.
    Heavy,
    /// Salvos of rockets that fall into the sea.
    Rockets,
}

/// Every battery of the island: kind, place and heading of its base.
pub const BATTERIES: [(Gun, Vec2, f32); 9] = [
    (Gun::Twin, Vec2::new(-58.0, -68.0), PI),
    (Gun::Twin, Vec2::new(58.0, -68.0), PI),
    (Gun::Twin, Vec2::new(-37.0, -37.0), PI),
    (Gun::Twin, Vec2::new(37.0, -37.0), PI),
    (Gun::Heavy, Vec2::new(-84.0, 6.0), -PI * 0.7),
    (Gun::Heavy, Vec2::new(84.0, 6.0), PI * 0.7),
    (Gun::Heavy, Vec2::new(0.0, 70.0), 0.0),
    (Gun::Rockets, Vec2::new(-36.0, 74.0), PI * 0.9),
    (Gun::Rockets, Vec2::new(36.0, 74.0), -PI * 0.9),
];

impl Gun {
    pub fn base(self) -> MeshId {
        match self {
            Self::Twin => MeshId::TwinBase,
            Self::Heavy => MeshId::HeavyBase,
            Self::Rockets => MeshId::RocketTruck,
        }
    }

    fn cradle(self) -> (MeshId, Vec3, f32) {
        match self {
            Self::Twin => (MeshId::TwinCradle, TWIN_PIVOT, 3.0),
            Self::Heavy => (MeshId::HeavyCradle, HEAVY_PIVOT, 6.0),
            Self::Rockets => (MeshId::RocketPod, TRUCK_PIVOT, 2.4),
        }
    }

    /// Muzzle speed of what it fires, slow enough to be seen.
    fn speed(self) -> f32 {
        match self {
            Self::Twin => 210.0,
            Self::Heavy => 260.0,
            Self::Rockets => 62.0,
        }
    }
}

struct Battery {
    gun: Gun,
    pos: Vec3,
    heading: f32,
    yaw: f32,
    pitch: f32,
    alive: bool,
    /// Seconds to the next shot, and shots left before the next pause.
    wait: f32,
    left: u32,
    recoil: f32,
    burn: f32,
}

#[derive(Default)]
pub struct Flak {
    list: Vec<Battery>,
    time: f32,
    /// Shots of the last update: sound and place.
    pub noises: Vec<(Sfx, Vec3)>,
}

impl Battery {
    fn aim(&self) -> Quat {
        Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(-self.pitch)
    }

    /// Pivot of the moving part in the world.
    fn pivot(&self) -> Vec3 {
        self.pos + Quat::from_rotation_y(self.heading) * self.gun.cradle().1
    }

    fn fire(&mut self, target: Option<Vec3>, ord: &mut Ordnance, noises: &mut Vec<(Sfx, Vec3)>) {
        let mut rng = rand::thread_rng();
        let (rot, pivot) = (self.aim(), self.pivot());
        let (fuse, luck) = (rng.gen_range(3.4..9.0), rng.gen_range(0.0..1.0_f32));
        let mut spray = |a: f32| Vec3::new(rng.gen_range(-a..a), rng.gen_range(-a..a), rng.gen_range(-a..a));
        self.recoil = 1.0;
        self.left = self.left.saturating_sub(1);
        match self.gun {
            Gun::Twin => {
                for m in TWIN_MUZZLES {
                    let at = pivot + rot * m;
                    ord.shell(at, rot * Vec3::Z * self.gun.speed() + spray(3.2), 1.9, 1.0, [1.0, 0.34, 0.10]);
                }
                let at = pivot + rot * TWIN_MUZZLES[0];
                ord.flash(at, 9.0, 0.5);
                noises.push((Sfx::M249, at));
                self.wait = if self.left == 0 { rng.gen_range(0.25..0.8) } else { 0.075 };
                if self.left == 0 {
                    self.left = rng.gen_range(12..30);
                }
            }
            Gun::Heavy => {
                let at = pivot + rot * HEAVY_MUZZLE;
                ord.shell(at, rot * Vec3::Z * self.gun.speed(), 0.9, 1.8, [1.0, 0.62, 0.22]);
                ord.flash(at, 24.0, 1.0);
                for k in 0..4 {
                    ord.smoke(at + rot * Vec3::Z * k as f32 * 0.8, rot * Vec3::Z * (9.0 - k as f32 * 2.0) + spray(1.5), 0.7, 1.4, 0.55);
                }
                noises.push((Sfx::Boom, at));
                if let Some(t) = target {
                    // The shell bursts near the target, never on it.
                    let side = spray(1.0).normalize_or(Vec3::Y);
                    ord.flak(t + side * (15.0 + 19.0 * luck));
                }
                self.wait = rng.gen_range(1.3..2.4);
                self.left = 1;
            }
            Gun::Rockets => {
                let (cols, rows) = TUBES;
                let n = self.left as usize % (cols * rows);
                let tube = Vec3::new((n % cols) as f32 - (cols as f32 - 1.0) * 0.5, (n / cols) as f32 + 0.9, 0.0) * TUBE_STEP;
                let (front, back) = (pivot + rot * (tube + Vec3::Z * TUBE_LEN * 0.5), pivot + rot * (tube - Vec3::Z * TUBE_LEN * 0.6));
                ord.rocket(front, rot * Vec3::Z * self.gun.speed() + spray(3.0), fuse);
                ord.flash(back, 16.0, 0.9);
                for k in 0..2 {
                    ord.smoke(back - rot * Vec3::Z * k as f32, rot * Vec3::NEG_Z * 10.0 + spray(2.5), 0.9, 2.2, 0.68);
                }
                noises.push((Sfx::Dash, front));
                self.wait = if self.left == 0 { rng.gen_range(7.0..12.0) } else { 0.20 };
                if self.left == 0 {
                    self.left = 20;
                }
            }
        }
    }
}

impl Flak {
    pub fn reset(&mut self, map: MapId) {
        self.list.clear();
        self.noises.clear();
        if map != MapId::Fortress {
            return;
        }
        for (k, (gun, p, heading)) in BATTERIES.into_iter().enumerate() {
            self.list.push(Battery {
                gun,
                pos: Vec3::new(p.x, terrain_height(p.x, p.y), p.y),
                heading,
                yaw: heading,
                pitch: 0.7,
                alive: true,
                wait: 0.4 + k as f32 * 0.23,
                left: if gun == Gun::Rockets { 20 } else { 14 },
                recoil: 0.0,
                burn: 0.0,
            });
        }
    }

    pub fn alive(&self) -> usize {
        self.list.iter().filter(|b| b.alive).count()
    }

    /// Where battery `k` stands.
    pub fn place(k: usize) -> Vec3 {
        let p = BATTERIES[k].1;
        Vec3::new(p.x, terrain_height(p.x, p.y) + 1.0, p.y)
    }

    pub fn destroy(&mut self, k: usize) {
        if let Some(b) = self.list.get_mut(k) {
            b.alive = false;
        }
    }

    /// Battery `k` starts a full salvo now.
    pub fn salvo(&mut self, k: usize) {
        if let Some(b) = self.list.get_mut(k) {
            (b.wait, b.left) = (0.0, 40);
        }
    }

    /// Explosion at `center`: batteries inside it are lost. Returns how many.
    pub fn blast(&mut self, center: Vec3, radius: f32) -> usize {
        let hit = |b: &&mut Battery| b.alive && b.pos.distance(center) < radius;
        self.list.iter_mut().filter(hit).map(|b| b.alive = false).count()
    }

    /// Fires at whatever flies. With nothing in the air the crews wait.
    pub fn update(&mut self, dt: f32, targets: &[Vec3], ord: &mut Ordnance) {
        self.time += dt;
        self.noises.clear();
        for (k, b) in self.list.iter_mut().enumerate() {
            b.recoil = (b.recoil - dt * 9.0).max(0.0);
            if !b.alive {
                b.burn -= dt;
                if b.burn <= 0.0 {
                    b.burn = 0.22;
                    ord.blaze(b.pos + Vec3::Y * 0.8, 1.5);
                }
                b.pitch += (-0.10 - b.pitch) * (1.0 - (-3.0 * dt).exp());
                continue;
            }
            let pivot = b.pivot();
            let target = targets.iter().copied().min_by(|p, q| p.distance_squared(pivot).total_cmp(&q.distance_squared(pivot))).filter(|t| t.distance(pivot) < 520.0);
            let (want_yaw, want_pitch) = match target {
                Some(t) => {
                    // Late and off to one side, a bit different for every crew
                    let phase = self.time * 0.7 + k as f32 * 1.9;
                    let to = t + Vec3::new(phase.sin(), 0.35 * (phase * 1.7).cos(), phase.cos()) * 13.0 - pivot;
                    let climb = to.y.atan2(to.x.hypot(to.z));
                    (to.x.atan2(to.z), if b.gun == Gun::Rockets { 0.72 } else { climb.clamp(0.10, 1.35) })
                }
                None => (b.heading + 0.5 * (self.time * 0.3 + k as f32).sin(), 0.6),
            };
            let ease = 1.0 - (-2.6 * dt).exp();
            b.yaw += wrap(want_yaw - b.yaw) * ease;
            b.pitch += (want_pitch - b.pitch) * ease;
            b.wait -= dt;
            if b.wait <= 0.0 && target.is_some() {
                b.fire(target, ord, &mut self.noises);
            }
        }
    }

    pub fn render(&self, renderer: &mut Renderer) {
        let eye = renderer.camera_pos();
        for (k, b) in self.list.iter().enumerate() {
            let (mesh, _, radius) = b.gun.cradle();
            let back = if b.gun == Gun::Heavy { 0.55 } else { 0.06 } * b.recoil * b.recoil;
            let rot = b.aim();
            let m = Mat4::from_rotation_translation(rot, b.pivot() - rot * Vec3::Z * back);
            let tint = if b.alive { [1.0; 4] } else { [0.16, 0.15, 0.14, 1.0] };
            renderer.submit(mesh, InstanceRaw::new(m, tint), m.w_axis.truncate(), radius);
            if !b.alive {
                // Embers under the smoke
                renderer.push_point_light(b.pos + Vec3::Y * 1.4, 20.0, [1.0, 0.45, 0.14], 2.6 + 0.5 * (self.time * 17.0 + k as f32).sin());
                continue;
            }
            if b.pos.distance_squared(eye) > 150.0 * 150.0 {
                continue;
            }
            for c in 0..2 {
                let side = if c == 0 { -1.0 } else { 1.0 };
                let turn = Quat::from_rotation_y(b.yaw);
                let (off, face) = match b.gun {
                    Gun::Twin => (Vec3::new(side * 0.95, 0.0, -1.5), b.yaw),
                    Gun::Heavy => (Vec3::new(side * 1.7, 0.0, -1.9), b.yaw + side * -0.5),
                    Gun::Rockets => (Vec3::new(side * 3.4, 0.0, 2.0), b.yaw),
                };
                let at = b.pos + turn * off;
                soldier::submit_soldier(renderer, &guard(Vec3::new(at.x, terrain_height(at.x, at.z), at.z), face, (b.gun != Gun::Twin).then_some(0.25)));
            }
        }
    }
}

/// Soldier of the garrison standing still.
fn guard(ground: Vec3, yaw: f32, unarmed: Option<f32>) -> SoldierPose {
    SoldierPose {
        ground, yaw, stride: 0.0, phase: 0.0, move_angle: 0.0, lean: 0.0, recoil: 0.0, reload: 0.0, death: 0.0,
        weapon: WeaponKind::AssaultRifle, unarmed, seated: false, outfit: Outfit::Garrison, tint: [1.0; 4],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::{set_ground_profile, GroundProfile};

    #[test]
    fn batteries_shoot_at_aircraft_only_and_can_be_silenced() {
        set_ground_profile(GroundProfile::Fortress);
        let (mut flak, mut ord) = (Flak::default(), Ordnance::default());
        flak.reset(MapId::Fortress);
        let mut run = |flak: &mut Flak, targets: &[Vec3]| (0..600).map(|_| { flak.update(1.0 / 60.0, targets, &mut ord); ord.update(1.0 / 60.0); flak.noises.len() }).sum::<usize>();
        assert_eq!(run(&mut flak, &[]), 0);
        assert!(run(&mut flak, &[Vec3::new(60.0, 80.0, -90.0)]) > 200);
        for k in 0..BATTERIES.len() {
            assert_eq!(flak.blast(Flak::place(k), 4.0), 1);
        }
        assert_eq!((flak.alive(), run(&mut flak, &[Vec3::new(60.0, 80.0, -90.0)])), (0, 0));
    }
}
