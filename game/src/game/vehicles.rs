//! Aircraft and boats that the player drives, or sends somewhere from the command view, and that
//! the squad rides.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{EulerRot, Mat4, Quat, Vec2, Vec3};

use toaster_engine::camera::TacticalCamera;
use toaster_engine::math::Ray;
use crate::game::models::carrier::{off_shore, DECK, DECK_H, HELI_SPOTS, TOWER, TOWER_H};
use crate::game::models::terrain_height;
use crate::game::models::vehicles::*;
use toaster_engine::renderer::Renderer;
use toaster_engine::types::InstanceRaw;
use crate::game::ids::{MapId, MeshId};
use crate::game::allies::{AllyManager, Ride};
use crate::game::effects::Effects;
use crate::game::insertion::{draw_helicopter, rotor_wash};
use crate::game::sea_route;
use crate::game::world::World;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum VehicleKind {
    BlackHawk,
    LittleBird,
    Osprey,
    Boat,
}

/// What sets one kind apart from another. Speeds in m/s, sizes in meters.
pub struct Spec {
    pub name: &'static str,
    speed: f32,
    back: f32,
    strafe: f32,
    turn: f32,
    climb: f32,
    /// How fast it reaches the speed asked for, per second.
    agility: f32,
    /// Free space it needs around it to land.
    room: f32,
    /// Distance it keeps from walls in flight.
    clearance: f32,
    /// Half width, tail and nose of the part that blocks people.
    body: (f32, f32, f32),
    /// Center height and radius of what the cursor can click.
    pick: (f32, f32),
    pub seats: &'static [Vec3],
    helm: Vec3,
    ride: Ride,
}

const BLACK_HAWK: Spec = Spec {
    name: "BLACK HAWK", speed: 32.0, back: 14.0, strafe: 13.0, turn: 1.15, climb: 9.0, agility: 0.95, room: 8.5, clearance: 4.2,
    body: (1.75, -5.0, 6.2), pick: (2.2, 4.2), seats: &HELI_SEATS, helm: HELI_EYE, ride: Ride::Standing,
};
const LITTLE_BIRD: Spec = Spec {
    name: "LITTLE BIRD", speed: 38.0, back: 17.0, strafe: 17.0, turn: 1.8, climb: 11.5, agility: 1.5, room: 4.8, clearance: 2.8,
    body: (1.30, -1.4, 2.1), pick: (1.5, 2.6), seats: &LITTLE_SEATS, helm: LITTLE_EYE, ride: Ride::Sitting,
};
const OSPREY: Spec = Spec {
    name: "V-22 OSPREY", speed: 56.0, back: 11.0, strafe: 10.0, turn: 0.75, climb: 9.5, agility: 0.55, room: 12.5, clearance: 8.0,
    body: (1.95, -6.4, 8.6), pick: (2.6, 5.6), seats: &OSPREY_SEATS, helm: OSPREY_EYE, ride: Ride::Inside,
};
const BOAT: Spec = Spec {
    name: "LANCHA", speed: 19.0, back: 5.0, strafe: 0.0, turn: 0.95, climb: 0.0, agility: 0.75, room: 6.0, clearance: 2.4,
    body: (1.6, -5.0, 5.0), pick: (0.9, 3.8), seats: &BOAT_SEATS, helm: BOAT_HELM, ride: Ride::Standing,
};

impl VehicleKind {
    pub fn spec(self) -> &'static Spec {
        match self {
            Self::BlackHawk => &BLACK_HAWK,
            Self::LittleBird => &LITTLE_BIRD,
            Self::Osprey => &OSPREY,
            Self::Boat => &BOAT,
        }
    }

    pub fn flies(self) -> bool {
        self != Self::Boat
    }
}

/// What the driver asks for, each from -1 to 1.
#[derive(Copy, Clone, Debug, Default)]
pub struct Controls {
    pub forward: f32,
    /// Positive to the left, like `turn`.
    pub strafe: f32,
    pub turn: f32,
    pub lift: f32,
}

/// Rotor power needed to leave the ground.
const FLY_POWER: f32 = 0.85;
const CEILING: f32 = 130.0;
/// Height over the water where an aircraft waits.
const HOVER: f32 = 14.0;
/// Seconds an ordered vehicle waits for the soldiers that are getting on.
const PATIENCE: f32 = 16.0;
/// Forward tilt of the engines of the tiltrotor in cruise.
const FULL_TILT: f32 = 1.40;

/// Where a vehicle goes on its own.
#[derive(Copy, Clone, Debug)]
struct Order {
    goal: Vec2,
    /// Lands there instead of waiting in the air.
    land: bool,
    /// Altitude of the trip.
    cruise: f32,
    /// Over the goal already, going down.
    down: bool,
    wait: f32,
}

#[derive(Copy, Clone, Debug)]
pub struct Vehicle {
    pub kind: VehicleKind,
    /// Wheels of an aircraft, waterline of a boat.
    pub pos: Vec3,
    vel: Vec3,
    pub yaw: f32,
    pitch: f32,
    roll: f32,
    /// 0 stopped, 1 ready to fly.
    pub power: f32,
    spin: f32,
    /// Engines of the tiltrotor: 0 up, 1 forward.
    tilt: f32,
    pub selected: bool,
    order: Option<Order>,
    route: sea_route::Route,
}

impl Vehicle {
    fn new(kind: VehicleKind, at: Vec2, yaw: f32) -> Self {
        let y = if kind.flies() { terrain_height(at.x, at.y) } else { 0.0 };
        Self {
            kind, pos: Vec3::new(at.x, y, at.y), vel: Vec3::ZERO, yaw, pitch: 0.0, roll: 0.0, power: 0.0, spin: 0.6, tilt: 0.0,
            selected: false, order: None, route: sea_route::Route::default(),
        }
    }

    pub fn spec(&self) -> &'static Spec {
        self.kind.spec()
    }

    /// Going somewhere by itself.
    pub fn ordered(&self) -> bool {
        self.order.is_some()
    }

    fn grounded(&self, world: &World) -> bool {
        self.pos.y - terrain_height(self.pos.x, self.pos.z) < 0.08 && world.walkable(self.xz())
    }

    pub fn rotation(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, self.roll)
    }

    pub fn xz(&self) -> Vec2 {
        Vec2::new(self.pos.x, self.pos.z)
    }

    pub fn speed(&self) -> f32 {
        self.vel.length()
    }

    pub fn seats(&self) -> &'static [Vec3] {
        self.spec().seats
    }

    /// Where the driver's feet are.
    pub fn helm(&self) -> Vec3 {
        let eye = self.spec().helm;
        self.pos + self.rotation() * if self.kind.flies() { eye - Vec3::Y * 1.52 } else { eye }
    }

    /// People can get in and out: standing on something solid, or next to it for a boat.
    pub fn docked(&self, world: &World) -> bool {
        if self.kind.flies() { self.grounded(world) } else { self.speed() < 4.0 && self.shore(world).distance(self.xz()) < BOARD_REACH }
    }

    /// Closest place to stand.
    fn shore(&self, world: &World) -> Vec2 {
        world.foothold(self.xz(), 0.5)
    }

    fn local(&self, p: Vec2) -> Vec2 {
        let d = Quat::from_rotation_y(-self.yaw) * Vec3::new(p.x - self.pos.x, 0.0, p.y - self.pos.z);
        Vec2::new(d.x, d.z)
    }

    fn at(&self, local: Vec2) -> Vec2 {
        let d = Quat::from_rotation_y(self.yaw) * Vec3::new(local.x, 0.0, local.y);
        self.xz() + Vec2::new(d.x, d.z)
    }

    /// Distance from `p` to the hull, on the ground plane.
    fn gap(&self, p: Vec2) -> f32 {
        let d = self.local(p);
        let (half, back, front) = self.spec().body;
        Vec2::new((d.x.abs() - half).max(0.0), (d.y - front).max(back - d.y).max(0.0)).length()
    }

    /// Where soldier `i` waits to get on.
    fn door(&self, i: usize, world: &World) -> Vec2 {
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        match self.kind {
            VehicleKind::BlackHawk => self.at(Vec2::new(side * 2.6, 0.2)),
            VehicleKind::LittleBird => self.at(Vec2::new(side * 2.0, 0.3)),
            VehicleKind::Osprey => self.at(Vec2::new(side * 0.5, -9.2)),
            VehicleKind::Boat => self.shore(world),
        }
    }

    fn fly(&mut self, dt: f32, driven: Option<Controls>, world: &World) {
        let spec = self.spec();
        let floor = terrain_height(self.pos.x, self.pos.z);
        let grounded = self.grounded(world);
        // Without a pilot the engine only stops on the ground.
        let run = driven.is_some() || !grounded;
        self.power = (self.power + if run { dt / 2.6 } else { -dt / 5.0 }).clamp(0.0, 1.0);
        let rate = if self.kind == VehicleKind::LittleBird { 34.0 } else { 24.0 };
        self.spin = (self.spin + dt * rate * self.power * self.power) % TAU;
        let ahead = (Quat::from_rotation_y(-self.yaw) * self.vel).z;
        let tilt = if self.kind == VehicleKind::Osprey { ((ahead - 7.0) / 34.0).clamp(0.0, 1.0) } else { 0.0 };
        self.tilt += (tilt - self.tilt) * (1.0 - (-1.6 * dt).exp());
        let c = driven.unwrap_or_default();
        if grounded && (c.lift <= 0.0 || self.power < FLY_POWER) {
            self.vel = Vec3::ZERO;
            self.pos.y = floor;
            self.pitch *= (-6.0 * dt).exp();
            self.roll *= (-6.0 * dt).exp();
            return;
        }
        self.yaw += c.turn * spec.turn * dt;
        let heading = Quat::from_rotation_y(self.yaw);
        let want = heading * Vec3::new(c.strafe * spec.strafe, 0.0, c.forward * if c.forward > 0.0 { spec.speed } else { spec.back });
        let before = self.vel;
        let ease = 1.0 - (-spec.agility * dt).exp();
        self.vel.x += (want.x - self.vel.x) * ease;
        self.vel.z += (want.z - self.vel.z) * ease;
        self.vel.y += (c.lift * spec.climb - self.vel.y) * (1.0 - (-2.2 * dt).exp());
        let accel = Quat::from_rotation_y(-self.yaw) * ((self.vel - before) / dt.max(1e-4));
        let local = Quat::from_rotation_y(-self.yaw) * self.vel;
        let lean = 1.0 - (-3.0 * dt).exp();
        self.pitch += ((accel.z * 0.016 + local.z * 0.005 * (1.0 - self.tilt)).clamp(-0.32, 0.36) - self.pitch) * lean;
        self.roll += ((-accel.x * 0.016 - c.turn * (0.05 + local.z.max(0.0) * 0.009)).clamp(-0.40, 0.40) - self.roll) * lean;

        let from = self.pos;
        self.pos += self.vel * dt;
        // Under the level of the deck, its side is a wall.
        let clear = keep_off_hull(self.xz(), spec.clearance);
        if self.pos.y < DECK_H - 0.4 && from.y < DECK_H - 0.4 && clear != self.xz() && world.map_id == MapId::Carrier {
            self.pos = Vec3::new(clear.x, self.pos.y, clear.y);
        }
        let y = self.pos.y;
        for solid in world.props.iter().filter_map(|p| p.collider.as_ref()).filter(|c| y < c.max.y + 0.3 && y + 4.0 > c.min.y) {
            let p = solid.resolve_circle_xz(self.xz(), spec.clearance);
            self.pos = Vec3::new(p.x, self.pos.y, p.y);
        }
        let limit = world.arena_half_size;
        self.pos.x = self.pos.x.clamp(-limit, limit);
        self.pos.z = self.pos.z.clamp(-limit, limit);
        let floor = terrain_height(self.pos.x, self.pos.z);
        // Over the sea it stops just above the waves.
        let lowest = if world.walkable(self.xz()) { floor } else { floor + 1.6 };
        if self.pos.y < lowest {
            self.pos.y = self.pos.y.max(lowest);
            self.vel.y = self.vel.y.max(0.0);
        }
        self.pos.y = self.pos.y.min(CEILING);
    }

    fn sail(&mut self, dt: f32, driven: Option<Controls>, world: &World, time: f32) {
        let c = driven.unwrap_or_default();
        self.power += ((c.forward.abs().max(if driven.is_some() { 0.25 } else { 0.0 })) - self.power) * (1.0 - (-2.0 * dt).exp());
        let ahead = Quat::from_rotation_y(self.yaw) * Vec3::Z;
        let along = self.vel.dot(ahead);
        // It answers the wheel only while the water runs past it.
        self.yaw += c.turn * (along / 7.0).clamp(-0.5, 1.0) * 0.95 * dt;
        let ahead = Quat::from_rotation_y(self.yaw) * Vec3::Z;
        let push = c.forward * if c.forward > 0.0 { BOAT.speed } else { BOAT.back };
        let along = along + (push - along) * (1.0 - (-0.75 * dt).exp());
        // The hull slides sideways a little when it turns.
        let slip = self.vel - ahead * self.vel.dot(ahead);
        self.vel = ahead * along + slip * (-2.4 * dt).exp();
        self.vel.y = 0.0;
        self.pos += self.vel * dt;
        if world.map_id == MapId::Carrier {
            for reach in [3.8f32, 0.0, -3.8] {
                let p = self.xz() + Vec2::new(ahead.x, ahead.z) * reach;
                let push = keep_out(p, 2.4) - p;
                if push != Vec2::ZERO {
                    self.pos += Vec3::new(push.x, 0.0, push.y);
                    let n = Vec3::new(push.x, 0.0, push.y).normalize_or_zero();
                    self.vel -= n * self.vel.dot(n).min(0.0);
                }
            }
        }
        let limit = world.arena_half_size;
        self.pos.x = self.pos.x.clamp(-limit, limit);
        self.pos.z = self.pos.z.clamp(-limit, limit);
        let fast = (along / BOAT.speed).clamp(0.0, 1.0);
        self.pos.y = 0.07 * (time * 1.3).sin() + 0.04 * (time * 2.1 + 1.0).sin() + 0.12 * fast;
        let ease = 1.0 - (-3.0 * dt).exp();
        self.pitch += (-0.10 * fast + 0.018 * (time * (1.1 + 4.0 * fast)).sin() - self.pitch) * ease;
        self.roll += (-c.turn * 0.24 * fast + 0.025 * (time * 0.9).sin() - self.roll) * ease;
    }

    /// Controls that carry out the order of an aircraft. Drops the order once it is done.
    fn autopilot(&mut self, world: &World) -> Controls {
        let Some(mut o) = self.order else { return Controls::default() };
        let spec = self.spec();
        let to = o.goal - self.xz();
        let d = to.length();
        let height = self.pos.y - terrain_height(self.pos.x, self.pos.z);
        o.down |= d < 1.6 && self.vel.length() < 4.0;
        let over_goal = terrain_height(o.goal.x, o.goal.y) + HOVER;
        if o.down && if o.land { self.grounded(world) } else { (self.pos.y - over_goal).abs() < 1.0 } {
            self.order = None;
            return Controls::default();
        }
        self.order = Some(o);
        // Straight up first, clear of what is parked around.
        let go = if o.down || height > 6.0 { 1.0 } else { 0.0 };
        let v = to.normalize_or_zero() * (d * 0.40 * spec.agility.min(1.0)).min(spec.speed) * go;
        let v = Quat::from_rotation_y(-self.yaw) * Vec3::new(v.x, 0.0, v.y);
        let off = wrap(to.x.atan2(to.y) - self.yaw);
        Controls {
            forward: (v.z / if v.z > 0.0 { spec.speed } else { spec.back }).clamp(-1.0, 1.0),
            strafe: (v.x / spec.strafe).clamp(-1.0, 1.0),
            turn: if d > 12.0 && go > 0.0 { (off * 1.6).clamp(-1.0, 1.0) } else { 0.0 },
            lift: if o.down && o.land { -(height * 0.20).clamp(0.20, 0.8) } else { ((if o.down { over_goal } else { o.cruise } - self.pos.y) * 0.25).clamp(-1.0, 1.0) },
        }
    }

    /// The same for a boat, along its route.
    fn helmsman(&mut self) -> Controls {
        let last = self.route.left() <= 1;
        let Some(next) = self.route.next() else {
            self.order = None;
            return Controls::default();
        };
        let to = next - self.xz();
        let d = to.length();
        if d < if last { 3.5 } else { 11.0 } {
            self.route.advance();
            return self.helmsman();
        }
        let off = wrap(to.x.atan2(to.y) - self.yaw);
        // Too close to turn towards it: backs off while it swings the bow.
        if d < 15.0 && off.abs() > 1.1 {
            return Controls { forward: -1.0, turn: -off.signum(), ..Default::default() };
        }
        let calm = if last { (d / 34.0).clamp(0.16, 1.0) } else { 1.0 };
        Controls { forward: calm * (1.25 - off.abs() * 0.9).clamp(0.30, 1.0), turn: (off * 1.8).clamp(-1.0, 1.0), ..Default::default() }
    }
}

/// Tiltrotor with its engines from 0, up, to 1, forward.
pub fn draw_osprey(renderer: &mut Renderer, pos: Vec3, rot: Quat, tilt: f32, spin: f32) {
    let model = Mat4::from_rotation_translation(rot, pos);
    let plain = |m: Mat4| InstanceRaw::new(m, [1.0; 4]);
    renderer.submit(MeshId::Osprey, plain(model), pos + rot * Vec3::new(0.0, 2.6, -0.3), 10.2);
    for s in [-1.0f32, 1.0] {
        let hinge = model * Mat4::from_translation(OSPREY_HINGE * Vec3::new(s, 1.0, 1.0)) * Mat4::from_rotation_x(tilt * FULL_TILT);
        renderer.submit(MeshId::Nacelle, plain(hinge), hinge.w_axis.truncate(), 3.0);
        let hub = hinge * Mat4::from_translation(Vec3::Y * OSPREY_HUB) * Mat4::from_rotation_y(spin * s);
        renderer.submit(MeshId::ProRotor, plain(hub), hub.w_axis.truncate(), OSPREY_RADIUS);
    }
}

/// Moves `p` out of the ship, `margin` meters away.
pub fn keep_off_hull(p: Vec2, margin: f32) -> Vec2 {
    let mut p = p;
    // Twice: leaving one part of the hull can end inside the other.
    for _ in 0..2 {
        for d in DECK {
            let (lo, hi) = (Vec2::new(d[0], d[2]) - margin, Vec2::new(d[1], d[3]) + margin);
            if p.cmpgt(lo).all() && p.cmplt(hi).all() {
                let (a, b) = (p - lo, hi - p);
                let least = a.min_element().min(b.min_element());
                if least == b.x { p.x = hi.x } else if least == a.x { p.x = lo.x } else if least == a.y { p.y = lo.y } else { p.y = hi.y }
            }
        }
    }
    p
}

/// Moves `p` out of the ship and off the beaches, `margin` meters away.
fn keep_out(p: Vec2, margin: f32) -> Vec2 {
    off_shore(keep_off_hull(p, margin), margin)
}

/// `a` as the shortest turn, from -PI to PI.
fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

/// How far from a vehicle people can climb on.
const BOARD_REACH: f32 = 8.0;

#[derive(Default)]
pub struct Vehicles {
    pub list: Vec<Vehicle>,
    /// The one the player drives.
    pub driving: Option<usize>,
    time: f32,
    wash: f32,
}

impl Vehicles {
    pub fn reset(&mut self, map: MapId, allies: &mut AllyManager) {
        self.list.clear();
        self.driving = None;
        if map != MapId::Carrier {
            return;
        }
        for (kind, (spot, _)) in [VehicleKind::BlackHawk, VehicleKind::LittleBird, VehicleKind::Osprey].into_iter().zip(HELI_SPOTS) {
            self.list.push(Vehicle::new(kind, spot, 0.0));
        }
        self.list.push(Vehicle::new(VehicleKind::Boat, Vec2::new(27.4, -112.0), 0.0));
        // The boat comes with its crew.
        let boat = self.list.len() - 1;
        for k in 0..6 {
            allies.enlist(k, self.list[boat].xz(), 0.0);
            if let Some(a) = allies.allies.last_mut() {
                a.seat = Some((boat as u8, k as u8));
            }
        }
        self.carry(allies);
    }

    /// The vehicle at hand for somebody at `p`.
    pub fn near(&self, p: Vec2, world: &World) -> Option<usize> {
        let reach = |v: &Vehicle| if v.kind.flies() { 3.2 } else { BOARD_REACH };
        (0..self.list.len()).filter(|&i| self.list[i].gap(p) < reach(&self.list[i]) && self.list[i].docked(world)).min_by(|&a, &b| self.list[a].gap(p).total_cmp(&self.list[b].gap(p)))
    }

    pub fn aboard(&self, v: usize, allies: &AllyManager) -> usize {
        allies.allies.iter().filter(|a| a.seat.is_some_and(|s| s.0 as usize == v)).count()
    }

    /// Lowest seat of `v` that nobody has.
    fn free_seat(&self, v: usize, allies: &AllyManager) -> Option<u8> {
        (0..self.list[v].seats().len() as u8).find(|&k| allies.allies.iter().all(|a| a.seat != Some((v as u8, k))))
    }

    /// Sends the selected units, or everybody around, to vehicle `v`. Returns how many go.
    pub fn call(&mut self, v: usize, allies: &mut AllyManager) -> usize {
        let at = self.list[v].xz();
        let picked = allies.allies.iter().any(|a| a.selected && a.is_up() && a.seat.is_none());
        let mut room = self.list[v].seats().len().saturating_sub(self.aboard(v, allies));
        let mut sent = 0;
        for a in &mut allies.allies {
            if room == 0 {
                break;
            }
            if a.is_up() && a.seat.is_none() && if picked { a.selected } else { a.pos.distance(at) < 45.0 } {
                a.boarding = Some(v as u8);
                room -= 1;
                sent += 1;
            }
        }
        sent
    }

    /// Everybody gets off vehicle `v`, if there is ground to step on. The driver stays.
    pub fn unload(&mut self, v: usize, allies: &mut AllyManager, world: &World) -> bool {
        if !self.list[v].docked(world) {
            return false;
        }
        for a in allies.allies.iter_mut().filter(|a| a.seat.is_some_and(|s| s.0 as usize == v)) {
            let k = a.seat.take().map_or(0, |s| s.1 as usize);
            a.stand = None;
            a.pos = self.exit(v, k, world);
            a.order(a.pos, a.pos);
        }
        true
    }

    /// Where passenger `k` of vehicle `v` steps out.
    pub fn exit(&self, v: usize, k: usize, world: &World) -> Vec2 {
        let car = &self.list[v];
        let side = if k % 2 == 0 { -1.0 } else { 1.0 };
        let p = match car.kind {
            VehicleKind::BlackHawk => car.pos + Quat::from_rotation_y(car.yaw) * Vec3::new(side * 3.0, 0.0, 2.2 - (k / 2) as f32 * 1.2),
            VehicleKind::LittleBird => car.pos + Quat::from_rotation_y(car.yaw) * Vec3::new(side * 2.4, 0.0, 1.2 - (k / 2) as f32 * 1.3),
            VehicleKind::Osprey => car.pos + Quat::from_rotation_y(car.yaw) * Vec3::new(((k % 4) as f32 - 1.5) * 1.3, 0.0, -10.2 - (k / 4) as f32 * 1.4),
            VehicleKind::Boat => {
                let shore = car.shore(world);
                let inland = (shore - car.xz()).normalize_or(Vec2::X);
                let q = shore + inland * (1.0 + (k / 4) as f32 * 1.5) + inland.perp() * ((k % 4) as f32 - 1.5) * 1.5;
                Vec3::new(q.x, 0.0, q.y)
            }
        };
        world.resolve_circle(Vec2::new(p.x, p.z), 0.45)
    }

    /// The vehicle under the cursor.
    pub fn pick(&self, ray: &Ray) -> Option<usize> {
        let along = |v: &Vehicle| {
            let (height, radius) = v.spec().pick;
            let to = v.pos + Vec3::Y * height - ray.origin;
            let t = to.dot(ray.dir);
            (t > 0.0 && to.length_squared() - t * t < radius * radius).then_some(t)
        };
        (0..self.list.len()).filter_map(|i| along(&self.list[i]).map(|t| (i, t))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
    }

    pub fn select(&mut self, only: Option<usize>, add: bool) {
        for (i, v) in self.list.iter_mut().enumerate() {
            v.selected = only == Some(i) || add && v.selected;
        }
    }

    /// Box selection, in `0..1` screen coordinates.
    pub fn select_in_rect(&mut self, lo: Vec2, hi: Vec2, camera: &TacticalCamera, add: bool) {
        for v in &mut self.list {
            let inside = camera.world_to_screen01(v.pos + Vec3::Y * v.spec().pick.0).is_some_and(|p| p.cmpge(lo).all() && p.cmple(hi).all());
            v.selected = inside || add && v.selected;
        }
    }

    pub fn selected(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.list.len()).filter(|&i| self.list[i].selected)
    }

    /// Selected vehicles stay where they are; in the air, hovering.
    pub fn halt_selected(&mut self) {
        for v in self.list.iter_mut().filter(|v| v.selected) {
            v.order = None;
        }
    }

    /// Room for vehicle `i` to land at `p`: solid, level, and clear of props and other vehicles.
    fn can_land(&self, i: usize, p: Vec2, world: &World) -> bool {
        let room = self.list[i].spec().room;
        let h = |x: f32, z: f32| terrain_height(p.x + x, p.y + z);
        let level = [(3.0, 0.0), (-3.0, 0.0), (0.0, 3.0), (0.0, -3.0)].iter().all(|&(x, z)| (h(x, z) - h(0.0, 0.0)).abs() < 0.9);
        level
            && world.foothold(p, 3.5).distance(p) < 1e-2
            && world.props.iter().filter_map(|q| q.collider.as_ref()).all(|c| p.clamp(Vec2::new(c.min.x, c.min.z), Vec2::new(c.max.x, c.max.z)).distance(p) > room)
            && self.list.iter().enumerate().all(|(k, v)| {
                let taken = v.order.map_or(v.xz(), |o| o.goal);
                k == i || !v.kind.flies() || taken.distance(p) > (room + v.spec().room) * 0.9
            })
    }

    /// Sends vehicle `i` to `goal`: aircraft land if there is where, boats go around the ship and the
    /// islands and stop at the shore.
    pub fn send(&mut self, i: usize, goal: Vec2, world: &World) {
        let limit = world.arena_half_size - 6.0;
        let goal = goal.clamp(Vec2::splat(-limit), Vec2::splat(limit));
        let from = self.list[i].xz();
        if !self.list[i].kind.flies() {
            let goal = keep_out(goal, 3.4);
            self.list[i].route = sea_route::find(from, goal);
            self.list[i].order = Some(Order { goal, land: false, cruise: 0.0, down: false, wait: PATIENCE });
            return;
        }
        // The closest free spot, spiraling out from where the player pointed.
        let spot = if world.walkable(goal) { (0..90).map(|k| goal + Vec2::from_angle(k as f32 * 2.399) * (k as f32).sqrt() * 3.0).find(|&p| self.can_land(i, p, world)) } else { None };
        let goal = spot.unwrap_or(goal);
        let ground = |p: Vec2| terrain_height(p.x, p.y);
        // A short hop stays low; anything longer, or across the tower, goes over it. One altitude
        // for each aircraft, so their paths never meet.
        let room = self.list[i].spec().room;
        let tower = sea_route::crosses_box(from, goal, Vec2::new(TOWER[0], TOWER[2]) - room, Vec2::new(TOWER[1], TOWER[3]) + room);
        let cruise = if from.distance(goal) > 70.0 || tower { DECK_H + TOWER_H + 20.0 } else { ground(from).max(ground(goal)) + 12.0 } + 8.0 * i as f32;
        self.list[i].order = Some(Order { goal, land: spot.is_some(), cruise, down: false, wait: PATIENCE });
    }

    pub fn send_selected(&mut self, goal: Vec2, world: &World) {
        let count = self.selected().count();
        let mut k = 0;
        for i in 0..self.list.len() {
            if self.list[i].selected {
                // Side by side, far enough for the largest rotors.
                let shift = (k as f32 - (count as f32 - 1.0) * 0.5) * 24.0;
                self.send(i, goal + Vec2::new(shift, 0.0), world);
                k += 1;
            }
        }
    }

    /// Z in the command view: the selected vehicles drop who they carry, or call soldiers.
    pub fn load_or_unload_selected(&mut self, allies: &mut AllyManager, world: &World) {
        for v in 0..self.list.len() {
            if self.list[v].selected {
                self.load_or_unload(v, allies, world);
            }
        }
    }

    /// Aboard already: they get off. Units selected on the ground get on.
    pub fn load_or_unload(&mut self, v: usize, allies: &mut AllyManager, world: &World) {
        let waiting = allies.allies.iter().any(|a| a.selected && a.seat.is_none());
        if self.aboard(v, allies) > 0 && !waiting {
            self.unload(v, allies, world);
        } else if self.list[v].docked(world) {
            self.call(v, allies);
        }
    }

    /// Keeps the passengers on their seats.
    fn carry(&self, allies: &mut AllyManager) {
        for a in &mut allies.allies {
            if let Some((v, k)) = a.seat {
                let car = &self.list[v as usize];
                let at = car.pos + car.rotation() * car.seats()[k as usize];
                a.pos = Vec2::new(at.x, at.z);
                a.stand = Some(at);
                let out = if k % 2 == 0 { -1.0 } else { 1.0 };
                a.ride = car.spec().ride;
                a.yaw = car.yaw + out * match car.kind {
                    VehicleKind::LittleBird => FRAC_PI_2,
                    VehicleKind::Boat => 0.6,
                    _ => 1.1,
                };
            }
        }
    }

    /// Moves the vehicles and boards whoever reached the one that called them.
    pub fn update(&mut self, dt: f32, controls: Controls, world: &World, allies: &mut AllyManager, effects: &mut Effects) {
        if self.list.is_empty() {
            return;
        }
        self.time += dt;
        self.wash -= dt;
        let puff = self.wash <= 0.0;
        if puff {
            self.wash = 0.05;
        }
        for i in 0..self.list.len() {
            let boarding = allies.allies.iter().any(|a| a.boarding == Some(i as u8));
            let mine = self.driving == Some(i);
            let v = &mut self.list[i];
            if mine && (controls.forward != 0.0 || controls.strafe != 0.0 || controls.turn != 0.0 || controls.lift != 0.0) {
                v.order = None;
            }
            // It does not leave while somebody runs to it.
            let held = boarding && v.docked(world) && v.order.is_some_and(|o| o.wait > 0.0);
            if let (true, Some(o)) = (held, &mut v.order) {
                o.wait -= dt;
            }
            let driven = if v.order.is_some() && !held {
                Some(if v.kind.flies() { v.autopilot(world) } else { v.helmsman() })
            } else {
                mine.then_some(controls)
            };
            if v.kind.flies() {
                v.fly(dt, driven, world);
                let height = v.pos.y - terrain_height(v.pos.x, v.pos.z);
                if puff && v.power > 0.7 && height < 12.0 {
                    if world.walkable(v.xz()) {
                        rotor_wash(effects, v.pos, height, self.time);
                    } else {
                        let out = Vec2::from_angle(self.time * 9.1);
                        effects.spawn_spray(Vec3::new(v.pos.x + out.x * 5.0, 0.1, v.pos.z + out.y * 5.0), Vec3::new(out.x * 5.0, 1.2, out.y * 5.0), 0.7);
                    }
                }
            } else {
                v.sail(dt, driven, world, self.time);
                let speed = v.speed();
                if puff && speed > 3.0 {
                    let rot = v.rotation();
                    let k = (speed / BOAT.speed).min(1.0);
                    for s in [-1.0f32, 1.0] {
                        effects.spawn_spray(v.pos + rot * Vec3::new(s * 1.5, 0.2, 2.6), rot * Vec3::new(s * 4.0 * k, 2.6 * k, -1.0), 0.45 + 0.35 * k);
                    }
                    effects.spawn_spray(v.pos + rot * Vec3::new(0.0, 0.1, -5.4), rot * Vec3::new(0.0, 1.8 * k, -4.0 * k), 0.8);
                }
            }
        }
        self.keep_apart(dt, world);
        for i in 0..allies.allies.len() {
            let Some(v) = allies.allies[i].boarding.map(usize::from) else { continue };
            let car = self.list[v];
            let a = &mut allies.allies[i];
            if !car.docked(world) || !a.is_up() {
                a.boarding = None;
                a.order(a.pos, a.pos);
                continue;
            }
            let goal = car.door(i, world);
            a.order(goal, goal);
            let reach = if car.kind.flies() { 1.9 } else { BOARD_REACH };
            // The tiltrotor only opens at the back.
            let there = if car.kind == VehicleKind::Osprey { a.pos.distance(goal) < 1.5 } else { car.gap(a.pos) < reach };
            if there {
                a.boarding = None;
                a.order_pos = None;
                a.selected = false;
                if let Some(seat) = self.free_seat(v, allies) {
                    allies.allies[i].seat = Some((v as u8, seat));
                }
            }
        }
        self.carry(allies);
        for a in allies.allies.iter_mut().filter(|a| a.seat.is_none()) {
            a.pos = self.push_out(a.pos, 0.42, world);
        }
    }

    /// Aircraft that share an altitude slide away from each other.
    fn keep_apart(&mut self, dt: f32, world: &World) {
        for i in 0..self.list.len() {
            for k in 0..i {
                let (a, b) = (self.list[i], self.list[k]);
                let d = a.xz() - b.xz();
                let near = (a.spec().room + b.spec().room) * 0.9;
                if !a.kind.flies() || !b.kind.flies() || (a.pos.y - b.pos.y).abs() > 7.0 || d.length() > near {
                    continue;
                }
                let push = d.normalize_or(Vec2::X) * (near - d.length()).min(6.0) * dt;
                for (n, s) in [(i, 1.0), (k, -1.0)] {
                    if !self.list[n].grounded(world) {
                        self.list[n].pos += Vec3::new(push.x * s, 0.0, push.y * s);
                    }
                }
            }
        }
    }

    /// Parked aircraft block the way.
    pub fn push_out(&self, p: Vec2, radius: f32, world: &World) -> Vec2 {
        let floor = terrain_height(p.x, p.y);
        let mut p = p;
        for v in self.list.iter().filter(|v| v.kind.flies() && v.pos.y - floor < 1.5) {
            let d = v.local(p);
            let (half, back, front) = v.spec().body;
            let (half, back, front) = (half + radius, back - radius, front + radius);
            if d.x.abs() < half && d.y > back && d.y < front {
                let side = half - d.x.abs();
                let out = if side < front - d.y && side < d.y - back {
                    Vec2::new(half.copysign(d.x), d.y)
                } else {
                    // Sideways too, or somebody who walks straight at the nose would never get around.
                    Vec2::new(d.x + 0.05f32.copysign(d.x), if front - d.y < d.y - back { front } else { back })
                };
                p = world.resolve_circle(v.at(out), radius);
            }
        }
        p
    }

    /// Position and power of the running engine closest to `ear`, and whether it is a boat's.
    pub fn engine(&self, ear: Vec3) -> Option<(Vec3, f32, bool)> {
        self.list.iter().filter(|v| v.power > 0.05).min_by(|a, b| a.pos.distance_squared(ear).total_cmp(&b.pos.distance_squared(ear))).map(|v| (v.pos, v.power, !v.kind.flies()))
    }

    pub fn render(&self, renderer: &mut Renderer) {
        const MARK: [f32; 4] = [0.15, 1.3, 0.35, 1.8];
        for (i, v) in self.list.iter().enumerate() {
            let (rot, spin) = (v.rotation(), v.spin + i as f32 * 0.5);
            let model = Mat4::from_rotation_translation(rot, v.pos);
            let plain = |m: Mat4| InstanceRaw::new(m, [1.0; 4]);
            let at = |m: &Mat4| m.w_axis.truncate();
            match v.kind {
                VehicleKind::BlackHawk => draw_helicopter(renderer, v.pos, rot, spin, [1.0; 4]),
                VehicleKind::LittleBird => {
                    renderer.submit(MeshId::LittleBird, plain(model), v.pos + rot * Vec3::new(0.0, 1.6, -1.3), 4.0);
                    let mast = model * Mat4::from_translation(LITTLE_MAST) * Mat4::from_rotation_y(spin);
                    renderer.submit(MeshId::LittleRotor, plain(mast), at(&mast), LITTLE_RADIUS);
                    let tail = model * Mat4::from_translation(LITTLE_TAIL_ROTOR) * Mat4::from_rotation_z(-FRAC_PI_2) * Mat4::from_rotation_y(spin * 1.9) * Mat4::from_scale(Vec3::splat(0.17));
                    renderer.submit(MeshId::LittleRotor, plain(tail), at(&tail), 0.8);
                }
                VehicleKind::Osprey => draw_osprey(renderer, v.pos, rot, v.tilt, spin),
                VehicleKind::Boat => renderer.submit(MeshId::AssaultBoat, plain(model), v.pos + Vec3::Y, 6.4),
            }
            if v.selected {
                let ring = |p: Vec3, r: f32| (Mat4::from_scale_rotation_translation(Vec3::new(r, 1.0, r), Quat::IDENTITY, p), p, r);
                let floor = Vec3::new(v.pos.x, terrain_height(v.pos.x, v.pos.z) + 0.12, v.pos.z);
                let (m, p, r) = ring(floor, v.spec().room * 0.85);
                renderer.submit(MeshId::SelectRing, InstanceRaw::new(m, MARK), p, r);
                let rise = v.pos.y - floor.y;
                if rise > 2.0 {
                    // A line down to the ring shows where it is over the ground.
                    let m = Mat4::from_scale_rotation_translation(Vec3::new(0.10, rise, 0.10), Quat::IDENTITY, floor + Vec3::Y * rise * 0.5);
                    renderer.submit(MeshId::Cylinder, InstanceRaw::new(m, [0.10, 0.9, 0.25, 1.4]), floor + Vec3::Y * rise * 0.5, rise * 0.5 + 0.3);
                }
                if let Some(o) = v.order {
                    let (m, p, r) = ring(Vec3::new(o.goal.x, terrain_height(o.goal.x, o.goal.y) + 0.14, o.goal.y), if o.land { v.spec().room * 0.6 } else { 3.0 });
                    renderer.submit(MeshId::SelectRing, InstanceRaw::new(m, [0.25, 0.75, 1.5, 1.8]), p, r);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::carrier::{footing, ISLETS};
    use crate::game::models::{set_ground_profile, GroundProfile};

    const DT: f32 = 1.0 / 60.0;

    fn scene() -> (World, Vehicles, AllyManager, Effects) {
        set_ground_profile(GroundProfile::Carrier);
        let world = World::generate(MapId::Carrier);
        let (mut cars, mut squad) = (Vehicles::default(), AllyManager::new());
        cars.reset(MapId::Carrier, &mut squad);
        (world, cars, squad, Effects::new())
    }

    #[test]
    fn the_hull_and_the_beach_stop_the_boat() {
        for i in -100..=100 {
            for j in -100..=100 {
                let p = Vec2::new(i as f32 * 2.3, j as f32 * 2.3);
                let q = keep_out(p, 2.4);
                assert!(footing(q, 0.0).distance(q) > 1.2, "{p} -> {q}");
                assert!(keep_out(q, 2.4).distance(q) < 1e-2);
            }
        }
    }

    #[test]
    fn soldiers_board_each_aircraft_and_the_driver_takes_off() {
        for (v, seats) in [(0, 10), (1, 4), (2, 16)] {
            let (world, mut cars, mut squad, mut fx) = scene();
            assert_eq!((cars.list.len(), cars.aboard(3, &squad)), (4, 6));
            let door = cars.list[v].door(0, &world);
            for k in 0..seats + 2 {
                squad.enlist(k, door, 0.0);
            }
            assert_eq!(cars.call(v, &mut squad), seats);
            cars.driving = Some(v);
            // Nobody walks in this test: put them at their door.
            for (i, a) in squad.allies.iter_mut().enumerate().filter(|(_, a)| a.boarding.is_some()) {
                a.pos = cars.list[v].door(i, &world);
            }
            cars.update(DT, Controls::default(), &world, &mut squad, &mut fx);
            assert_eq!(cars.aboard(v, &squad), seats);
            for _ in 0..420 {
                cars.update(DT, Controls { lift: 1.0, ..Default::default() }, &world, &mut squad, &mut fx);
            }
            assert!(cars.list[v].pos.y > DECK_H + 20.0, "did not take off: {}", cars.list[v].pos);
            assert!(!cars.unload(v, &mut squad, &world), "nobody jumps in flight");
        }
    }

    #[test]
    fn ordered_aircraft_land_on_every_island_and_come_back() {
        let (world, mut cars, mut squad, mut fx) = scene();
        for (island, _) in ISLETS {
            for goal in [island, HELI_SPOTS[0].0] {
                cars.select(None, false);
                cars.list[..3].iter_mut().for_each(|v| v.selected = true);
                cars.send_selected(goal, &world);
                for _ in 0..60 * 75 {
                    cars.update(DT, Controls::default(), &world, &mut squad, &mut fx);
                    for v in &cars.list[..3] {
                        let inside = v.pos.x > TOWER[0] && v.pos.x < TOWER[1] && v.pos.z > TOWER[2] && v.pos.z < TOWER[3] && v.pos.y < DECK_H + TOWER_H;
                        assert!(!inside, "flew into the tower at {}", v.pos);
                    }
                }
                for (i, v) in cars.list[..3].iter().enumerate() {
                    assert!(!v.ordered() && v.docked(&world), "{} did not land near {goal}: {}", v.spec().name, v.pos);
                    assert!(v.xz().distance(goal) < 55.0, "{} landed far from {goal}: {}", v.spec().name, v.pos);
                    for w in &cars.list[..i] {
                        assert!(w.xz().distance(v.xz()) > 9.0, "{} and {} landed together", v.spec().name, w.spec().name);
                    }
                }
            }
        }
        // Over the water they wait in the air.
        cars.send(1, Vec2::new(90.0, -200.0), &world);
        for _ in 0..60 * 40 {
            cars.update(DT, Controls::default(), &world, &mut squad, &mut fx);
        }
        let v = cars.list[1];
        assert!(!v.ordered() && v.pos.y > 8.0 && v.xz().distance(Vec2::new(90.0, -200.0)) < 6.0, "{}", v.pos);
    }

    #[test]
    fn the_boat_finds_its_way_around_the_ship_and_the_islands() {
        let (world, mut cars, mut squad, mut fx) = scene();
        for goal in [Vec2::new(-60.0, 0.0), ISLETS[1].0, Vec2::new(-260.0, -60.0), ISLETS[2].0, Vec2::new(0.0, 0.0), ISLETS[0].0, Vec2::new(300.0, 160.0), Vec2::new(30.0, -112.0)] {
            cars.send(3, goal, &world);
            let end = keep_out(goal, 3.4);
            for _ in 0..60 * 90 {
                cars.update(DT, Controls::default(), &world, &mut squad, &mut fx);
                let p = cars.list[3].xz();
                assert!(footing(p, 0.0).distance(p) > 0.8, "aground at {p}");
            }
            let v = cars.list[3];
            assert!(!v.ordered() && v.xz().distance(end) < 16.0, "to {goal}: stopped at {} instead of {end}", v.pos);
        }
    }
}
