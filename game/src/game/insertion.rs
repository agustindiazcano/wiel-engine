//! Squad insertion by helicopter: the ships fly in, land, drop the squad through the side doors
//! and leave while the player already has control.

use glam::{Mat4, Quat, Vec2, Vec3};

use toaster_engine::camera::TacticalCamera;
use crate::game::models::terrain_height;
use crate::game::models::vehicles::{HELI_MAST, HELI_SEATS, HELI_TAIL_ROTOR, ROTOR_RADIUS};
use toaster_engine::renderer::Renderer;
use toaster_engine::types::InstanceRaw;
use crate::game::ids::{MapId, MeshId};
use crate::game::cinematic::CinematicEvent;
use crate::game::effects::Effects;
use crate::game::soldier::{self, Outfit, SoldierPose};
use crate::game::weapons::WeaponKind;

const T_HOVER: f32 = 6.0;
const T_TOUCH: f32 = 9.5;
const T_DEPLOY: f32 = 10.2;
const T_END: f32 = 13.4;
/// The ships take off once everybody is clear of the blades.
const T_LEAVE: f32 = 15.0;
const T_GONE: f32 = 24.0;
const HOVER_HEIGHT: f32 = 15.0;
/// Soldiers per ship.
pub const LOAD: usize = 8;

/// Where the squad of a map lands.
struct Plan {
    /// Landing points; one ship each.
    pads: &'static [Vec2],
    /// Heading of the ships.
    yaw: f32,
    /// Distance and height where they appear.
    from: (f32, f32),
    livery: [f32; 4],
    title: &'static str,
}

static CITY_PADS: [Vec2; 2] = [Vec2::new(0.0, -3.0), Vec2::new(0.0, 30.0)];

static JUNGLE_PADS: [Vec2; 2] = [Vec2::new(0.0, -9.0), Vec2::new(0.0, 13.0)];

static ICE_PADS: [Vec2; 2] = [Vec2::new(0.0, -9.0), Vec2::new(0.0, 13.0)];

fn plan(map: MapId) -> Option<Plan> {
    use std::f32::consts::PI;
    match map {
        MapId::NeonCity => Some(Plan { pads: &CITY_PADS, yaw: 0.0, from: (150.0, 46.0), livery: [1.5, 1.6, 1.8, 1.0], title: "NEON SQUARE  -  SQUAD INSERTION" }),
        MapId::Jungle => Some(Plan { pads: &JUNGLE_PADS, yaw: 0.0, from: (150.0, 44.0), livery: [0.95, 1.05, 0.90, 1.0], title: "LOST VALLEY  -  SQUAD INSERTION" }),
        MapId::Antarctica => Some(Plan { pads: &ICE_PADS, yaw: 0.0, from: (150.0, 44.0), livery: [1.25, 1.30, 1.35, 1.0], title: "ANTARCTICA  -  SQUAD INSERTION" }),
        _ => None,
    }
    .map(|p| Plan { yaw: p.yaw.rem_euclid(2.0 * PI), ..p })
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Pose of a ship: position, attitude and engine power.
#[derive(Copy, Clone)]
struct Flight {
    pos: Vec3,
    rot: Quat,
    power: f32,
}

pub struct Insertion {
    /// The camera belongs to the cinematic.
    pub active: bool,
    t: f32,
    map: MapId,
    deployed: bool,
}

impl Insertion {
    pub fn new() -> Self {
        Self { active: false, t: T_GONE, map: MapId::EarthOutpost, deployed: true }
    }

    /// Whether the squad of `map` arrives by helicopter.
    pub fn serves(map: MapId) -> bool {
        plan(map).is_some()
    }

    pub fn start(&mut self, map: MapId) {
        *self = Self { active: true, t: 0.0, map, deployed: false };
    }

    /// Removes the ships.
    pub fn settle(&mut self) {
        self.active = false;
        self.t = T_GONE;
    }

    /// Landing points of `map`.
    pub fn pads(map: MapId) -> &'static [Vec2] {
        plan(map).map_or(&[], |p| p.pads)
    }

    pub fn yaw(map: MapId) -> f32 {
        plan(map).map_or(0.0, |p| p.yaw)
    }

    pub fn title(&self) -> &'static str {
        plan(self.map).map_or("", |p| p.title)
    }

    fn flight(plan: &Plan, k: usize, t: f32) -> Flight {
        let pad = plan.pads[k];
        // The second ship follows the first.
        let t = t - k as f32 * 0.7;
        let ground = Vec3::new(pad.x, terrain_height(pad.x, pad.y), pad.y);
        let heading = Quat::from_rotation_y(plan.yaw);
        let ahead = heading * Vec3::Z;
        let (from, height) = plan.from;
        let nod = |a: f32| heading * Quat::from_rotation_x(a);
        if t < T_HOVER {
            // Decelerates all the way; the nose comes up to brake.
            let left = 1.0 - (t / T_HOVER).max(0.0);
            let pos = ground - ahead * from * left * left + Vec3::Y * (HOVER_HEIGHT + (height - HOVER_HEIGHT) * smooth(left * 1.3));
            let brake = smooth((t - 1.6) / 2.2) * smooth(left * 2.2);
            Flight { pos, rot: nod(0.16 * smooth(left * 2.0 - 1.0) - 0.24 * brake), power: 1.0 }
        } else if t < T_TOUCH {
            let k = smooth((t - T_HOVER) / (T_TOUCH - T_HOVER));
            Flight { pos: ground + Vec3::Y * HOVER_HEIGHT * (1.0 - k), rot: nod(-0.05 * (k * std::f32::consts::PI).sin()), power: 1.0 - 0.35 * k }
        } else if t < T_LEAVE {
            Flight { pos: ground, rot: heading, power: 0.65 }
        } else {
            let s = t - T_LEAVE;
            let go = (s - 1.6).max(0.0);
            Flight { pos: ground + Vec3::Y * (2.6 * s * s).min(5.0 + 5.2 * s) + ahead * (3.4 * go * go), rot: nod(0.20 * smooth(go / 1.6)), power: 1.0 }
        }
    }

    /// Position and engine power of the ship closest to `ear`, while there is one.
    pub fn engine(&self, ear: Vec3) -> Option<(Vec3, f32)> {
        let plan = plan(self.map).filter(|_| self.t < T_GONE)?;
        (0..plan.pads.len()).map(|k| Self::flight(&plan, k, self.t)).map(|f| (f.pos, f.power)).min_by(|a, b| a.0.distance_squared(ear).total_cmp(&b.0.distance_squared(ear)))
    }

    /// Also runs after the cinematic, until the ships are gone.
    pub fn update(&mut self, dt: f32, skip: bool, camera: &mut TacticalCamera, effects: &mut Effects) -> CinematicEvent {
        let Some(plan) = plan(self.map).filter(|_| self.t < T_GONE) else {
            return CinematicEvent::None;
        };
        let before = self.t;
        self.t = if skip && self.active { T_END.max(self.t) } else { self.t + dt };

        for k in 0..plan.pads.len() {
            let f = Self::flight(&plan, k, self.t);
            let height = f.pos.y - terrain_height(f.pos.x, f.pos.z);
            if height < 12.0 && f.power > 0.5 {
                rotor_wash(effects, f.pos, height, self.t + k as f32);
            }
        }
        if !self.active {
            return CinematicEvent::None;
        }
        if before < T_TOUCH && self.t >= T_TOUCH && !skip {
            camera.add_shake(0.35, 0.3);
        }

        let first = Self::flight(&plan, 0, self.t);
        let heading = Quat::from_rotation_y(plan.yaw);
        let pad = Vec3::new(plan.pads[0].x, terrain_height(plan.pads[0].x, plan.pads[0].y), plan.pads[0].y);
        let (eye, look) = if self.t < T_HOVER - 1.4 {
            // Low, ahead of the landing point: the ships come over the camera.
            let k = smooth(self.t / T_HOVER);
            (pad + heading * Vec3::new(1.5, 2.4 + 1.5 * k, 20.0), first.pos + Vec3::Y * 1.5)
        } else {
            let k = smooth((self.t - T_HOVER + 1.4) / (T_END - T_HOVER + 1.4));
            let last = plan.pads[plan.pads.len() - 1];
            let middle = pad.lerp(Vec3::new(last.x, pad.y, last.y), 0.5);
            (pad + heading * Vec3::new(9.5, 10.5 + 2.0 * k, -19.0 + 1.5 * k), first.pos.lerp(middle, 0.3 + 0.5 * k) + Vec3::Y * 1.8)
        };
        camera.cinematic = Some((eye, look));

        if !self.deployed && self.t >= T_DEPLOY {
            self.deployed = true;
            if !skip {
                return CinematicEvent::Deploy;
            }
        }
        if self.t >= T_END {
            self.active = false;
            camera.cinematic = None;
            return CinematicEvent::Finished;
        }
        CinematicEvent::None
    }

    /// The player's soldier is still inside a ship.
    pub fn player_hidden(&self) -> bool {
        self.active && self.t < T_DEPLOY
    }

    pub fn letterbox(&self) -> f32 {
        if self.active { (self.t / 0.6).min((T_END - self.t) / 0.8).clamp(0.0, 1.0) } else { 0.0 }
    }

    pub fn render(&self, renderer: &mut Renderer) {
        let Some(plan) = plan(self.map).filter(|_| self.t < T_GONE) else { return };
        for k in 0..plan.pads.len() {
            let f = Self::flight(&plan, k, self.t);
            draw_helicopter(renderer, f.pos, f.rot, self.t * 21.0 + k as f32, plan.livery);
            // Landing light
            renderer.push_point_light(f.pos + f.rot * Vec3::new(0.0, 1.6, 6.5), 17.0, [1.0, 0.94, 0.82], 1.6 * f.power);
            if !self.deployed {
                for (i, seat) in HELI_SEATS.iter().take(LOAD).enumerate() {
                    draw_passenger(renderer, f.pos + f.rot * *seat, plan.yaw, i, [0.72, 0.92, 1.18, 1.0]);
                }
            }
        }
    }
}

/// Soldier standing in a vehicle.
fn draw_passenger(renderer: &mut Renderer, ground: Vec3, yaw: f32, seat: usize, tint: [f32; 4]) {
    let side = if seat % 2 == 0 { -1.0 } else { 1.0 };
    let pose = SoldierPose {
        ground,
        yaw: yaw + side * 0.9,
        stride: 0.0,
        phase: 0.0,
        move_angle: 0.0,
        lean: 0.0,
        recoil: 0.0,
        reload: 0.0,
        death: 0.0,
        weapon: if seat % 3 == 0 { WeaponKind::Smg } else { WeaponKind::AssaultRifle },
        unarmed: None,
        seated: false,
        outfit: Outfit::Marine,
        tint,
    };
    soldier::submit_soldier(renderer, &pose);
}

/// Dust pushed away from under a rotor `height` meters above the ground.
pub fn rotor_wash(effects: &mut Effects, pos: Vec3, height: f32, t: f32) {
    for k in 0..2 {
        let out = Vec2::from_angle(t * 8.3 + k as f32 * 2.4);
        effects.spawn_dash_dust(Vec2::new(pos.x, pos.z) + out * (3.5 + height * 0.25), out);
    }
}

/// Helicopter with its rotors turned to `spin` radians.
pub fn draw_helicopter(renderer: &mut Renderer, pos: Vec3, rot: Quat, spin: f32, livery: [f32; 4]) {
    let model = Mat4::from_rotation_translation(rot, pos);
    renderer.submit(MeshId::Helicopter, InstanceRaw::new(model, livery), pos + rot * Vec3::new(0.0, 2.4, -2.6), 9.8);
    let mast = model * Mat4::from_translation(HELI_MAST) * Mat4::from_rotation_y(spin);
    renderer.submit(MeshId::Rotor, InstanceRaw::new(mast, [1.0; 4]), mast.w_axis.truncate(), ROTOR_RADIUS);
    let tail = model * Mat4::from_translation(HELI_TAIL_ROTOR) * Mat4::from_rotation_z(-std::f32::consts::FRAC_PI_2) * Mat4::from_rotation_y(spin * 1.7) * Mat4::from_scale(Vec3::splat(0.19));
    renderer.submit(MeshId::Rotor, InstanceRaw::new(tail, [1.0; 4]), tail.w_axis.truncate(), 1.6);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ships_move_smoothly_and_land_on_their_pads() {
        for map in [MapId::Antarctica, MapId::Jungle, MapId::NeonCity] {
            let plan = plan(map).expect("arrives by air");
            for k in 0..plan.pads.len() {
                let mut last = Insertion::flight(&plan, k, 0.8).pos;
                let mut t = 0.8;
                while t < T_GONE {
                    t += 0.02;
                    let now = Insertion::flight(&plan, k, t).pos;
                    assert!(now.distance(last) < 1.4, "ship {k} jumps {} at {t}", now.distance(last));
                    assert!(now.y >= terrain_height(now.x, now.z) - 1e-3);
                    last = now;
                }
                let down = Insertion::flight(&plan, k, T_DEPLOY + 0.5).pos;
                assert!(Vec2::new(down.x, down.z).distance(plan.pads[k]) < 1e-3);
            }
        }
    }
}
