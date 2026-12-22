//! Helicopters and boats that the player drives and the squad rides.

use glam::{EulerRot, Mat4, Quat, Vec2, Vec3};

use crate::engine::mesh::carrier::{footing, DECK, DECK_H, HELI_SPOTS, ISLET};
use crate::engine::mesh::terrain_height;
use crate::engine::mesh::vehicles::{BOAT_HELM, BOAT_SEATS, HELI_EYE, HELI_SEATS};
use crate::engine::renderer::Renderer;
use crate::engine::types::{InstanceRaw, MapId, MeshId};
use crate::game::allies::AllyManager;
use crate::game::effects::Effects;
use crate::game::insertion::{draw_helicopter, rotor_wash};
use crate::game::world::World;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum VehicleKind {
    Helicopter,
    Boat,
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
const HELI_SPEED: f32 = 32.0;
const HELI_CEILING: f32 = 85.0;
const BOAT_SPEED: f32 = 19.0;
/// Half width, tail and nose of the part of a parked helicopter that blocks people.
const BODY: (f32, f32, f32) = (1.75, -11.0, 6.2);

#[derive(Copy, Clone, Debug)]
pub struct Vehicle {
    pub kind: VehicleKind,
    /// Wheels of the helicopter, waterline of the boat.
    pub pos: Vec3,
    vel: Vec3,
    pub yaw: f32,
    pitch: f32,
    roll: f32,
    /// 0 stopped, 1 ready to fly.
    pub power: f32,
    spin: f32,
}

impl Vehicle {
    fn new(kind: VehicleKind, at: Vec2, yaw: f32) -> Self {
        let y = if kind == VehicleKind::Boat { 0.0 } else { terrain_height(at.x, at.y) };
        Self { kind, pos: Vec3::new(at.x, y, at.y), vel: Vec3::ZERO, yaw, pitch: 0.0, roll: 0.0, power: 0.0, spin: 0.6 }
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
        match self.kind {
            VehicleKind::Helicopter => &HELI_SEATS,
            VehicleKind::Boat => &BOAT_SEATS,
        }
    }

    /// Where the driver's feet are.
    pub fn helm(&self) -> Vec3 {
        let seat = if self.kind == VehicleKind::Boat { BOAT_HELM } else { HELI_EYE - Vec3::Y * 1.52 };
        self.pos + self.rotation() * seat
    }

    /// People can get in and out: standing on something solid, or next to it for a boat.
    pub fn docked(&self, world: &World) -> bool {
        match self.kind {
            VehicleKind::Helicopter => self.pos.y - terrain_height(self.pos.x, self.pos.z) < 0.08 && world.walkable(self.xz()),
            VehicleKind::Boat => self.speed() < 4.0 && self.shore(world).distance(self.xz()) < BOARD_REACH,
        }
    }

    /// Closest place to stand.
    fn shore(&self, world: &World) -> Vec2 {
        world.foothold(self.xz(), 0.5)
    }

    /// Distance from `p` to the hull, on the ground plane.
    fn gap(&self, p: Vec2) -> f32 {
        let d = Quat::from_rotation_y(-self.yaw) * Vec3::new(p.x - self.pos.x, 0.0, p.y - self.pos.z);
        let (half, back, front) = if self.kind == VehicleKind::Boat { (1.6, -5.0, 5.0) } else { (BODY.0, -3.4, 3.0) };
        Vec2::new((d.x.abs() - half).max(0.0), (d.z - front).max(back - d.z).max(0.0)).length()
    }

    fn fly(&mut self, dt: f32, driven: Option<Controls>, world: &World) {
        let floor = terrain_height(self.pos.x, self.pos.z);
        let grounded = self.pos.y - floor < 0.08 && world.walkable(self.xz());
        // Without a pilot the engine only stops on the ground.
        let run = driven.is_some() || !grounded;
        self.power = (self.power + if run { dt / 2.6 } else { -dt / 5.0 }).clamp(0.0, 1.0);
        self.spin = (self.spin + dt * 24.0 * self.power * self.power) % std::f32::consts::TAU;
        let c = driven.unwrap_or_default();
        if grounded && (c.lift <= 0.0 || self.power < FLY_POWER) {
            self.vel = Vec3::ZERO;
            self.pos.y = floor;
            self.pitch *= (-6.0 * dt).exp();
            self.roll *= (-6.0 * dt).exp();
            return;
        }
        self.yaw += c.turn * 1.15 * dt;
        let heading = Quat::from_rotation_y(self.yaw);
        let want = heading * Vec3::new(c.strafe * 13.0, 0.0, c.forward * if c.forward > 0.0 { HELI_SPEED } else { 14.0 });
        let before = self.vel;
        let ease = 1.0 - (-0.95 * dt).exp();
        self.vel.x += (want.x - self.vel.x) * ease;
        self.vel.z += (want.z - self.vel.z) * ease;
        self.vel.y += (c.lift * 9.0 - self.vel.y) * (1.0 - (-2.2 * dt).exp());
        let accel = Quat::from_rotation_y(-self.yaw) * ((self.vel - before) / dt.max(1e-4));
        let local = Quat::from_rotation_y(-self.yaw) * self.vel;
        let lean = 1.0 - (-3.0 * dt).exp();
        self.pitch += ((accel.z * 0.016 + local.z * 0.005).clamp(-0.32, 0.36) - self.pitch) * lean;
        self.roll += ((-accel.x * 0.016 - c.turn * (0.05 + local.z.max(0.0) * 0.009)).clamp(-0.40, 0.40) - self.roll) * lean;

        let from = self.pos;
        self.pos += self.vel * dt;
        // Under the level of the deck, its side is a wall.
        let clear = keep_off_hull(self.xz(), 3.5);
        if self.pos.y < DECK_H - 0.4 && from.y < DECK_H - 0.4 && clear != self.xz() && world.map_id == MapId::Carrier {
            self.pos = Vec3::new(clear.x, self.pos.y, clear.y);
        }
        let y = self.pos.y;
        for solid in world.props.iter().filter_map(|p| p.collider.as_ref()).filter(|c| y < c.max.y + 0.3 && y + 4.0 > c.min.y) {
            let p = solid.resolve_circle_xz(self.xz(), 4.2);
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
        self.pos.y = self.pos.y.min(HELI_CEILING);
    }

    fn sail(&mut self, dt: f32, driven: Option<Controls>, world: &World, time: f32) {
        let c = driven.unwrap_or_default();
        self.power += ((c.forward.abs().max(if driven.is_some() { 0.25 } else { 0.0 })) - self.power) * (1.0 - (-2.0 * dt).exp());
        let ahead = Quat::from_rotation_y(self.yaw) * Vec3::Z;
        let along = self.vel.dot(ahead);
        // It answers the wheel only while the water runs past it.
        self.yaw += c.turn * (along / 7.0).clamp(-0.5, 1.0) * 0.95 * dt;
        let ahead = Quat::from_rotation_y(self.yaw) * Vec3::Z;
        let push = c.forward * if c.forward > 0.0 { BOAT_SPEED } else { 5.0 };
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
        let fast = (along / BOAT_SPEED).clamp(0.0, 1.0);
        self.pos.y = 0.07 * (time * 1.3).sin() + 0.04 * (time * 2.1 + 1.0).sin() + 0.12 * fast;
        let ease = 1.0 - (-3.0 * dt).exp();
        self.pitch += (-0.10 * fast + 0.018 * (time * (1.1 + 4.0 * fast)).sin() - self.pitch) * ease;
        self.roll += (-c.turn * 0.24 * fast + 0.025 * (time * 0.9).sin() - self.roll) * ease;
    }
}

/// Moves `p` out of the ship, `margin` meters away.
fn keep_off_hull(p: Vec2, margin: f32) -> Vec2 {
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

/// Moves `p` out of the ship and off the beach, `margin` meters away.
fn keep_out(p: Vec2, margin: f32) -> Vec2 {
    let p = keep_off_hull(p, margin);
    let out = p - ISLET.0;
    let shore = ISLET.1 - 1.0 + margin;
    if out.length() < shore { ISLET.0 + out.normalize_or(Vec2::X) * shore } else { p }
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
        for spot in HELI_SPOTS {
            self.list.push(Vehicle::new(VehicleKind::Helicopter, spot, 0.0));
        }
        self.list.push(Vehicle::new(VehicleKind::Boat, Vec2::new(20.4, -66.0), 0.0));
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
        let reach = |v: &Vehicle| if v.kind == VehicleKind::Boat { BOARD_REACH } else { 3.2 };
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
            VehicleKind::Helicopter => car.pos + Quat::from_rotation_y(car.yaw) * Vec3::new(side * 3.0, 0.0, 2.2 - (k / 2) as f32 * 1.2),
            VehicleKind::Boat => {
                let shore = car.shore(world);
                let inland = (shore - car.xz()).normalize_or(Vec2::X);
                let q = shore + inland * (1.0 + (k / 4) as f32 * 1.5) + inland.perp() * ((k % 4) as f32 - 1.5) * 1.5;
                Vec3::new(q.x, 0.0, q.y)
            }
        };
        world.resolve_circle(Vec2::new(p.x, p.z), 0.45)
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
                a.yaw = car.yaw + out * if car.kind == VehicleKind::Helicopter { 1.1 } else { 0.6 };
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
            let driven = (self.driving == Some(i)).then_some(controls);
            let v = &mut self.list[i];
            match v.kind {
                VehicleKind::Helicopter => {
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
                }
                VehicleKind::Boat => {
                    v.sail(dt, driven, world, self.time);
                    let speed = v.speed();
                    if puff && speed > 3.0 {
                        let rot = v.rotation();
                        let k = (speed / BOAT_SPEED).min(1.0);
                        for s in [-1.0f32, 1.0] {
                            effects.spawn_spray(v.pos + rot * Vec3::new(s * 1.5, 0.2, 2.6), rot * Vec3::new(s * 4.0 * k, 2.6 * k, -1.0), 0.45 + 0.35 * k);
                        }
                        effects.spawn_spray(v.pos + rot * Vec3::new(0.0, 0.1, -5.4), rot * Vec3::new(0.0, 1.8 * k, -4.0 * k), 0.8);
                    }
                }
            }
        }
        for i in 0..allies.allies.len() {
            let Some(v) = allies.allies[i].boarding.map(usize::from) else { continue };
            let car = self.list[v];
            let docked = car.docked(world) || car.kind == VehicleKind::Boat && car.shore(world).distance(car.xz()) < BOARD_REACH;
            let a = &mut allies.allies[i];
            if !docked || !a.is_up() {
                a.boarding = None;
                a.order(a.pos, a.pos);
                continue;
            }
            let goal = if car.kind == VehicleKind::Boat { car.shore(world) } else {
                let side = if i % 2 == 0 { -2.6 } else { 2.6 };
                let p = car.pos + Quat::from_rotation_y(car.yaw) * Vec3::new(side, 0.0, 0.2);
                Vec2::new(p.x, p.z)
            };
            a.order(goal, goal);
            let reach = if car.kind == VehicleKind::Boat { BOARD_REACH } else { 1.9 };
            if car.gap(a.pos) < reach {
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

    /// Parked helicopters block the way.
    pub fn push_out(&self, p: Vec2, radius: f32, world: &World) -> Vec2 {
        let floor = terrain_height(p.x, p.y);
        let mut p = p;
        for v in self.list.iter().filter(|v| v.kind == VehicleKind::Helicopter && v.pos.y - floor < 1.5) {
            let d = Quat::from_rotation_y(-v.yaw) * Vec3::new(p.x - v.pos.x, 0.0, p.y - v.pos.z);
            // The boom is higher than a head.
            let (half, back, front) = (BODY.0 + radius, -5.0 - radius, BODY.2 + radius);
            if d.x.abs() < half && d.z > back && d.z < front {
                let side = half - d.x.abs();
                let local = if side < front - d.z && side < d.z - back {
                    Vec3::new(half.copysign(d.x), 0.0, d.z)
                } else {
                    Vec3::new(d.x, 0.0, if front - d.z < d.z - back { front } else { back })
                };
                let q = v.pos + Quat::from_rotation_y(v.yaw) * local;
                p = world.resolve_circle(Vec2::new(q.x, q.z), radius);
            }
        }
        p
    }

    /// Position and power of the running engine closest to `ear`, and whether it is a boat's.
    pub fn engine(&self, ear: Vec3) -> Option<(Vec3, f32, bool)> {
        self.list.iter().filter(|v| v.power > 0.05).min_by(|a, b| a.pos.distance_squared(ear).total_cmp(&b.pos.distance_squared(ear))).map(|v| (v.pos, v.power, v.kind == VehicleKind::Boat))
    }

    pub fn render(&self, renderer: &mut Renderer) {
        for (i, v) in self.list.iter().enumerate() {
            match v.kind {
                VehicleKind::Helicopter => draw_helicopter(renderer, v.pos, v.rotation(), v.spin + i as f32 * 0.5, [1.0, 1.0, 1.0, 1.0]),
                VehicleKind::Boat => renderer.submit(MeshId::AssaultBoat, InstanceRaw::new(Mat4::from_rotation_translation(v.rotation(), v.pos), [1.0; 4]), v.pos + Vec3::Y, 6.4),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::mesh::{set_ground_profile, GroundProfile};

    #[test]
    fn the_hull_and_the_beach_stop_the_boat() {
        for i in -60..=60 {
            for j in -60..=60 {
                let p = Vec2::new(i as f32 * 2.3, j as f32 * 2.3);
                let q = keep_out(p, 2.4);
                assert!(footing(q, 0.0).distance(q) > 1.5, "{p} -> {q}");
                assert!(keep_out(q, 2.4).distance(q) < 1e-3);
            }
        }
    }

    #[test]
    fn a_squad_flies_to_the_island_and_back_to_the_boat() {
        set_ground_profile(GroundProfile::Carrier);
        let world = World::generate(MapId::Carrier);
        let (mut cars, mut squad, mut fx) = (Vehicles::default(), AllyManager::new(), Effects::new());
        cars.reset(MapId::Carrier, &mut squad);
        assert_eq!((cars.list.len(), cars.aboard(2, &squad)), (3, 6));
        for k in 0..4 {
            squad.enlist(k, HELI_SPOTS[0] + Vec2::new(4.5, k as f32), 0.0);
        }
        assert_eq!(cars.call(0, &mut squad), 4);
        // Nobody walks in this test: put them at the door.
        for a in squad.allies.iter_mut().filter(|a| a.boarding.is_some()) {
            a.pos = HELI_SPOTS[0] + Vec2::new(2.4, 0.0);
        }
        cars.driving = Some(0);
        let dt = 1.0 / 60.0;
        cars.update(dt, Controls::default(), &world, &mut squad, &mut fx);
        assert_eq!(cars.aboard(0, &squad), 4);

        for _ in 0..420 {
            cars.update(dt, Controls { lift: 1.0, ..Default::default() }, &world, &mut squad, &mut fx);
        }
        assert!(cars.list[0].pos.y > DECK_H + 20.0, "did not take off: {}", cars.list[0].pos);
        assert!(!cars.unload(0, &mut squad, &world), "nobody jumps in flight");
        // Straight to the island.
        for _ in 0..3000 {
            let v = cars.list[0];
            let to = ISLET.0 - v.xz();
            let local = Quat::from_rotation_y(-v.yaw) * Vec3::new(to.x, 0.0, to.y);
            let c = Controls { forward: (local.z / 40.0).clamp(-1.0, 1.0), strafe: (local.x / 30.0).clamp(-1.0, 1.0), turn: 0.0, lift: if to.length() < 5.0 { -0.7 } else { 0.0 } };
            cars.update(dt, c, &world, &mut squad, &mut fx);
        }
        assert!(cars.list[0].docked(&world), "did not land: {}", cars.list[0].pos);
        assert!(cars.unload(0, &mut squad, &world));
        assert!(squad.allies.iter().filter(|a| a.seat.is_none()).all(|a| world.walkable(a.pos)));

        // The boat leaves the ship and cannot go through it.
        cars.driving = Some(2);
        for _ in 0..600 {
            cars.update(dt, Controls { forward: 1.0, turn: 0.4, ..Default::default() }, &world, &mut squad, &mut fx);
            let p = cars.list[2].xz();
            assert!(footing(p, 0.0).distance(p) > 1.0, "aground at {p}");
        }
    }
}
