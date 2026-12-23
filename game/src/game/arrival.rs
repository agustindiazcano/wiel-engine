//! Opening of LV-2: twenty marines board two dropships in the mothership, fly to the planet,
//! pass over the colony, where one ship lands, and the player's ship goes on to the refinery.

use glam::{Quat, Vec2, Vec3};

use toaster_engine::camera::TacticalCamera;
use crate::game::models::refinery::HANGAR;
use toaster_engine::renderer::Renderer;
use toaster_engine::types::InstanceRaw;
use crate::game::ids::MeshId;
use crate::game::cinematic::{draw_dropship, CinematicEvent};
use crate::game::effects::Effects;
use crate::game::soldier::{self, Outfit, SoldierPose};
use crate::game::weapons::WeaponKind;
use crate::game::world::refinery::{COLONY_AT, COLONY_PAD, HANGAR_AT, PAD, RAMP};

/// Start of every shot, in seconds.
const ORBIT: f32 = 0.0;
const BOARDING: f32 = 5.5;
const LAUNCH: f32 = 18.0;
const DESCENT: f32 = 22.5;
const COLONY: f32 = 30.0;
const COLONY_LANDING: f32 = 36.5;
const APPROACH: f32 = 42.5;
const PIVOT: f32 = 47.0;
const TOUCHDOWN: f32 = 51.0;
const RAMP_DOWN: f32 = 51.7;
const END: f32 = 56.0;
const CUTS: [f32; 7] = [BOARDING, LAUNCH, DESCENT, COLONY, COLONY_LANDING, APPROACH, END];

/// Dropships in the hangar: x of each lane and z.
const LANE: f32 = 11.0;
const BERTH: f32 = 9.0;
/// Where the platoon forms, and seconds between one marine and the next.
const FORM_Z: f32 = -9.0;
const GAP: f32 = 0.55;
/// The mothership seen from outside.
const CRUISER_AT: Vec3 = Vec3::new(0.0, 1200.0, 0.0);
const PER_SHIP: usize = 10;
const JOG: f32 = 3.6;

#[derive(Copy, Clone)]
struct Ship {
    pos: Vec3,
    rot: Quat,
    thrust: f32,
}

impl Ship {
    fn new(pos: Vec3, yaw: f32, pitch: f32, bank: f32, thrust: f32) -> Self {
        Self { pos, rot: Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch) * Quat::from_rotation_z(bank), thrust }
    }
}

pub struct Arrival {
    pub active: bool,
    pub t: f32,
    deployed: bool,
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn landed() -> Ship {
    Ship::new(Vec3::new(PAD.x, 0.0, PAD.y), std::f32::consts::PI, 0.0, 0.0, 0.0)
}

impl Arrival {
    pub fn new() -> Self {
        Self { active: false, t: 0.0, deployed: false }
    }

    pub fn start(&mut self) {
        *self = Self { active: true, t: 0.0, deployed: false };
    }

    pub fn settle(&mut self) {
        self.active = false;
    }

    /// Radius of the planet while the scene is in space.
    pub fn space(&self) -> Option<f32> {
        let t = self.t;
        (self.active && t < COLONY).then(|| match t {
            t if t < DESCENT => 0.36,
            t => 0.42 + 0.50 * smooth((t - DESCENT) / (COLONY - DESCENT)),
        })
    }

    /// Ours and the other one.
    fn ships(&self) -> [Ship; 2] {
        let t = self.t;
        if !self.active || t >= TOUCHDOWN {
            let thrust = if self.active { 1.0 - (t - TOUCHDOWN) / 1.2 } else { 0.0 };
            return [Ship { thrust: thrust.max(0.0), ..landed() }, self.colony_ship(COLONY_LANDING + 6.0)];
        }
        if t < LAUNCH {
            let warm = 0.55 * smooth((t - LAUNCH + 3.0) / 3.0);
            return [-1.0, 1.0].map(|s: f32| Ship::new(HANGAR_AT + Vec3::new(s * LANE, 0.0, BERTH), 0.0, 0.0, 0.0, warm));
        }
        if t < DESCENT {
            return [0.0, 0.7].map(|late| {
                let k = (t - LAUNCH - late).max(0.0);
                let lift = 2.6 * smooth(k / 1.6);
                let run = 5.5 * (k - 1.2).max(0.0).powi(2);
                let s = if late == 0.0 { -1.0 } else { 1.0 };
                Ship::new(HANGAR_AT + Vec3::new(s * LANE, lift, BERTH + run), 0.0, 0.05 * smooth((k - 1.2) / 0.8), 0.0, 0.6 + 0.4 * smooth(k))
            });
        }
        if t < COLONY {
            let k = t - DESCENT;
            let at = CRUISER_AT + Vec3::new(-6.0, -14.0 - 1.6 * k, 34.0 + 13.0 * k);
            let sway = (t * 0.9).sin();
            // Entering the air shakes the hull
            let rough = smooth((k - 4.5) / 2.0);
            let jolt = Vec3::new((t * 41.0).sin(), (t * 53.0).sin(), 0.0) * 0.07 * rough;
            return [
                Ship::new(at + Vec3::Y * 0.5 * sway + jolt, 0.0, 0.10, 0.06 * sway, 1.0),
                Ship::new(at + Vec3::new(16.0, 2.5 - 0.6 * sway, -9.0) - jolt, 0.0, 0.10, -0.05 * sway, 1.0),
            ];
        }
        if t < APPROACH {
            let k = (t - COLONY) / (APPROACH - COLONY);
            let ours = COLONY_AT + Vec3::new(-3.0 + 3.0 * (k * 5.0).sin(), 25.0 + 9.0 * k * k, -104.0 + 235.0 * k);
            return [Ship::new(ours, 0.05 * (k * 5.0).cos(), 0.08, -0.06 * (k * 5.0).cos(), 1.0), self.colony_ship(t)];
        }
        let hover = landed().pos + Vec3::Y * 12.0;
        if t < PIVOT {
            let k = 1.0 - (1.0 - (t - APPROACH) / (PIVOT - APPROACH)).powi(2);
            let from = Vec3::new(-46.0, 46.0, -150.0);
            let bend = Vec3::new(-14.0, 26.0, -80.0);
            let (a, b) = (from.lerp(bend, k), bend.lerp(hover, k));
            let dir = b - a;
            return [Ship::new(a.lerp(b, k), dir.x.atan2(dir.z), 0.18 * (1.0 - k), 0.10 * (1.0 - k), 0.7 + 0.3 * k), self.colony_ship(t)];
        }
        let k = (t - PIVOT) / (TOUCHDOWN - PIVOT);
        let end = hover - Vec3::new(-14.0, 26.0, -80.0);
        let yaw = end.x.atan2(end.z);
        let turn = yaw + (std::f32::consts::PI - yaw) * smooth(k * 1.5);
        [Ship::new(landed().pos + Vec3::Y * 12.0 * (1.0 - smooth(k)), turn, -0.05 * (k * std::f32::consts::PI).sin(), 0.0, 1.0), self.colony_ship(t)]
    }

    /// The other ship leaves the formation and lands on the pad of the colony.
    fn colony_ship(&self, t: f32) -> Ship {
        let k = ((t - COLONY) / (COLONY_LANDING + 5.0 - COLONY)).clamp(0.0, 1.0);
        let hover = COLONY_PAD + Vec3::Y * 11.0;
        let from = COLONY_AT + Vec3::new(14.0, 28.0, -116.0);
        let fly = (k / 0.6).min(1.0);
        let fly = 1.0 - (1.0 - fly) * (1.0 - fly);
        let down = smooth((k - 0.58) / 0.42);
        let pos = from.lerp(hover, fly) - Vec3::Y * 11.0 * down;
        let thrust = if k >= 1.0 { (1.0 - (t - COLONY_LANDING - 5.0)).clamp(0.0, 1.0) } else { 1.0 };
        Ship::new(pos, 0.9 * smooth((k - 0.45) / 0.4), 0.10 * (1.0 - fly), -0.12 * (1.0 - fly), thrust)
    }

    /// Position of the player's ship and power of its engines.
    pub fn engine(&self) -> (Vec3, f32) {
        let ours = self.ships()[0];
        // Far shots are still heard as if riding along.
        (ours.pos, ours.thrust)
    }

    pub fn airborne(&self) -> bool {
        self.active && self.t > LAUNCH && self.t < TOUCHDOWN
    }

    pub fn update(&mut self, dt: f32, skip: bool, camera: &mut TacticalCamera, effects: &mut Effects) -> CinematicEvent {
        if !self.active {
            return CinematicEvent::None;
        }
        let before = self.t;
        self.t = if skip { END } else { self.t + dt };
        let t = self.t;
        if t < END {
            self.plumes(effects);
        }
        if before < TOUCHDOWN && t >= TOUCHDOWN && !skip {
            camera.add_shake(0.55, 0.35);
        }
        if (DESCENT + 4.8..COLONY).contains(&t) {
            camera.add_shake(0.10, 0.1);
        }
        if !self.deployed && t >= RAMP_DOWN {
            self.deployed = true;
            camera.cinematic = Some(self.shot());
            return CinematicEvent::Deploy;
        }
        if t >= END {
            self.active = false;
            camera.cinematic = None;
            return CinematicEvent::Finished;
        }
        camera.cinematic = Some(self.shot());
        CinematicEvent::None
    }

    fn plumes(&self, effects: &mut Effects) {
        let vertical = !(DESCENT..PIVOT).contains(&self.t);
        for (i, ship) in self.ships().iter().enumerate() {
            if ship.thrust < 0.3 || i == 1 && self.t > APPROACH {
                continue;
            }
            // Clear of the hangar the engines tilt back; the other ship lands on its own.
            let landing = i == 1 && self.t > COLONY_LANDING;
            for x in [-5.1f32, 5.1] {
                let down = vertical || landing;
                let dir = if down { Vec3::NEG_Y } else { ship.rot * Vec3::new(0.0, -0.2, -1.0) };
                effects.spawn_flame_jet(ship.pos + ship.rot * Vec3::new(x, 1.9, 0.0), dir);
            }
        }
        // Dust under our ship before it touches the pad
        if (PIVOT..TOUCHDOWN + 0.4).contains(&self.t) {
            let height = self.ships()[0].pos.y;
            if height < 9.0 {
                for k in 0..3 {
                    let out = Vec2::from_angle(self.t * 7.3 + k as f32 * 2.09);
                    effects.spawn_dash_dust(PAD + out * (3.5 + (1.0 - height / 9.0) * 4.0), out);
                }
            }
        }
    }

    /// Camera position and what it looks at.
    fn shot(&self) -> (Vec3, Vec3) {
        let t = self.t;
        let span = |a: f32, b: f32| smooth((t - a) / (b - a));
        let [ours, other] = self.ships();
        if t < BOARDING {
            let k = (t - ORBIT) / (BOARDING - ORBIT);
            let eye = CRUISER_AT + Vec3::new(62.0 - 12.0 * k, 22.0 - 4.0 * k, -88.0 + 26.0 * k);
            return (eye, CRUISER_AT + Vec3::new(-14.0, -12.0, 24.0));
        }
        if t < LAUNCH {
            // Both ships and the whole platoon first, then down behind our ramp
            let k = span(BOARDING, LAUNCH);
            let eye = HANGAR_AT + Vec3::new(1.5 - 5.0 * k, 8.2 - 5.0 * k, -23.0 + 10.0 * k);
            return (eye, HANGAR_AT + Vec3::new(-7.0 * k, 0.6 + 1.4 * k, 2.0 + 2.0 * k));
        }
        if t < DESCENT {
            let k = span(LAUNCH, DESCENT);
            return (HANGAR_AT + Vec3::new(1.5, 4.2 + 1.2 * k, -20.0 + 10.0 * k), HANGAR_AT + Vec3::new(-2.0, 3.6, 30.0));
        }
        if t < COLONY {
            let k = span(DESCENT, COLONY);
            let eye = ours.pos + Vec3::new(24.0 - 14.0 * k, 9.0 - 2.0 * k, -32.0 + 6.0 * k);
            return (eye, ours.pos + Vec3::new(1.0, -1.0 - 3.0 * k, 16.0));
        }
        if t < COLONY_LANDING {
            let k = span(COLONY, COLONY_LANDING);
            return (ours.pos + Vec3::new(-15.0 + 5.0 * k, 9.5, -27.0), ours.pos + Vec3::new(8.0, -7.0 - 5.0 * k, 22.0));
        }
        if t < APPROACH {
            let k = span(COLONY_LANDING, APPROACH);
            return (COLONY_PAD + Vec3::new(-15.0 + 3.0 * k, 3.4 + 2.0 * k, -19.0), other.pos.lerp(COLONY_PAD, 0.3) + Vec3::Y * 2.5);
        }
        if t < TOUCHDOWN {
            let k = span(APPROACH, TOUCHDOWN);
            return (Vec3::new(4.5 + 0.8 * k, 2.6 + 1.0 * k, -12.5), ours.pos + Vec3::Y * 2.0);
        }
        let k = span(TOUCHDOWN, END);
        let ramp = Vec3::new(RAMP.x, 0.0, RAMP.y);
        (ramp + Vec3::new(7.0 - 2.0 * k, 3.6 + 3.2 * k, 13.3 + 3.0 * k), ramp + Vec3::new(0.0, 1.2, 1.0 + 2.0 * k))
    }

    /// Before this the player is still inside the ship.
    pub fn marines_visible(&self) -> bool {
        !self.active || self.t >= RAMP_DOWN
    }

    pub fn letterbox(&self) -> f32 {
        if self.active { (self.t / 0.6).min((END - self.t) / 0.8).clamp(0.0, 1.0) } else { 0.0 }
    }

    /// Opacity of the black between shots.
    pub fn fade(&self) -> f32 {
        if !self.active {
            return 0.0;
        }
        let near = CUTS.iter().map(|c| (self.t - c).abs()).fold(self.t, f32::min);
        (1.0 - near / 0.35).clamp(0.0, 1.0)
    }

    pub fn caption(&self) -> &'static str {
        match self.t {
            t if t < BOARDING => "NAVE NODRIZA  -  ORBITA DE LV-2",
            t if t < LAUNCH => "20 MARINES EMBARCAN EN 2 DROPSHIPS",
            t if t < DESCENT => "DESPEGUE",
            t if t < COLONY => "DESCENSO A LV-2",
            t if t < COLONY_LANDING => "COLONIA HUMANA",
            t if t < APPROACH => "EQUIPO BRAVO ATERRIZA EN LA COLONIA",
            _ => "EQUIPO ALFA  -  REFINERIA LV-2",
        }
    }

    pub fn render(&self, renderer: &mut Renderer) {
        let ships = self.ships();
        for ship in &ships[..if self.active { 2 } else { 1 }] {
            draw_dropship(renderer, ship.pos, ship.rot, ship.thrust);
        }
        if !self.active {
            return;
        }
        let t = self.t;
        if t < BOARDING || (DESCENT..COLONY).contains(&t) {
            renderer.submit(MeshId::Mothership, InstanceRaw::new(glam::Mat4::from_translation(CRUISER_AT), [1.0; 4]), CRUISER_AT, 100.0);
        }
        if (BOARDING..DESCENT).contains(&t) {
            for (x, z) in [(-LANE, -8.0), (LANE, -8.0), (-LANE, 14.0), (LANE, 14.0)] {
                renderer.push_point_light(HANGAR_AT + Vec3::new(x, HANGAR.1 - 3.5, z), 24.0, [0.85, 0.93, 1.0], 2.2);
            }
        }
        if (BOARDING..LAUNCH).contains(&t) {
            for i in 0..2 * PER_SHIP {
                self.render_boarding(renderer, i);
            }
        }
    }

    /// Marine `i` waits in formation, jogs to the ramp and walks into the ship.
    fn render_boarding(&self, renderer: &mut Renderer, i: usize) {
        const KIT: [WeaponKind; 5] = [WeaponKind::AssaultRifle, WeaponKind::Smg, WeaponKind::M249, WeaponKind::AssaultRifle, WeaponKind::Smg];
        let side = if i < PER_SHIP { -1.0 } else { 1.0 };
        let n = i % PER_SHIP;
        let column = if n % 2 == 0 { -0.75 } else { 0.75 };
        let start = Vec2::new(side * (3.4 + 1.5 * (n / 2) as f32), FORM_Z + column * 1.1);
        let foot = Vec2::new(side * LANE + column, BERTH - 8.2);
        let inside = Vec2::new(side * LANE + column, BERTH - 3.6);
        // Outer files are closer to the ramp and go first.
        let leave = BOARDING + 1.6 + GAP * (PER_SHIP - 1 - n) as f32;
        let walked = (self.t - leave).max(0.0) * JOG;
        let (first, second) = (start.distance(foot), foot.distance(inside));
        if walked >= first + second {
            return;
        }
        let p = if walked < first { start.lerp(foot, walked / first) } else { foot.lerp(inside, (walked - first) / second) };
        let dir = if walked < first { foot - start } else { inside - foot };
        // The ramp climbs 1.4 m between 7.6 and 5 m behind the center of the ship.
        let y = ((p.y - (BERTH - 7.6)) / 2.6).clamp(0.0, 1.0) * 1.42;
        let moving = walked > 0.0;
        let facing = dir.x.atan2(dir.y);
        soldier::submit_soldier(
            renderer,
            &SoldierPose {
                ground: HANGAR_AT + Vec3::new(p.x, y, p.y),
                yaw: facing * smooth((self.t - leave + 0.5) / 0.5),
                stride: if moving { 0.85 } else { 0.0 },
                phase: walked * 2.0 + i as f32,
                move_angle: 0.0,
                lean: if moving { 0.08 } else { 0.0 },
                recoil: 0.0,
                reload: 0.0,
                death: 0.0,
                weapon: KIT[(n + (side > 0.0) as usize) % KIT.len()],
                unarmed: None,
                seated: false,
                outfit: Outfit::Marine,
                tint: [0.86, 0.96, 1.08, 1.0],
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_boards_before_the_launch_and_ships_do_not_jump() {
        for n in 0..PER_SHIP {
            let start = Vec2::new(3.4 + 1.5 * (n / 2) as f32, FORM_Z);
            let way = start.distance(Vec2::new(LANE, BERTH - 8.2)) + 4.6 + 1.5;
            let end = BOARDING + 1.6 + GAP * (PER_SHIP - 1 - n) as f32 + way / JOG;
            assert!(end < LAUNCH - 0.5, "marine {n} boards at {end}");
        }
        let mut a = Arrival::new();
        a.start();
        let mut last = a.ships();
        let dt = 1.0 / 60.0;
        while a.t < END - dt {
            a.t += dt;
            let now = a.ships();
            // Only a cut may move a ship to another place.
            let cut = CUTS.iter().any(|c| (a.t - c).abs() <= dt * 1.01);
            for (p, q) in last.iter().zip(&now) {
                let speed = p.pos.distance(q.pos) / dt;
                assert!(cut || speed < 75.0, "{speed} m/s at {}", a.t);
            }
            last = now;
        }
        assert!(last[0].pos.distance(landed().pos) < 1e-3);
    }
}
