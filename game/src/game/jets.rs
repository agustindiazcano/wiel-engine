//! Fighters that take off vertically from the carrier, fly laps around the area and land again.

use glam::{Mat4, Quat, Vec2, Vec3};

use toaster_engine::renderer::Renderer;
use toaster_engine::types::InstanceRaw;

use crate::game::effects::Effects;
use crate::game::ids::{MapId, MeshId};
use crate::game::models::carrier::DECK_H;
use crate::game::models::fortress::CARRIER_AT;
use crate::game::models::jets::{FAN_DOOR, NOZZLE, RAILS};
use crate::game::models::terrain_height;
use crate::game::ordnance::Ordnance;
use crate::game::track::{halt, motion, pass, smooth, Knot, Motion};

/// Where the fighters wait on the deck, from the center of the ship.
pub const SPOTS: [Vec2; 3] = [Vec2::new(0.0, 122.0), Vec2::new(0.0, 100.0), Vec2::new(0.0, 78.0)];
/// Cruise in m/s.
const SPEED: f32 = 88.0;
const LAPS: usize = 3;
/// Points of the path per lap.
const TURNS: usize = 12;
const HOVER: f32 = 17.0;
/// Seconds between one takeoff and the next, before the first one, and on deck between sorties.
const GAP: f32 = 7.0;
const WARMUP: f32 = 6.0;
const REST: f32 = 25.0;

/// Pose of a fighter and its moving parts.
#[derive(Copy, Clone, Debug)]
pub struct JetPose {
    pub pos: Vec3,
    pub rot: Quat,
    /// 0 in flight, 1 with the nozzle down and the fan open.
    pub hover: f32,
    pub thrust: f32,
    pub gear: bool,
    /// Missiles left on the rails.
    pub armed: usize,
}

impl JetPose {
    pub fn new(m: &Motion, rest: f32, floor: f32) -> Self {
        let height = m.pos.y - floor;
        let hover = 1.0 - smooth(18.0, 52.0, m.pace());
        Self { pos: m.pos, rot: m.flight(rest), hover, thrust: if height > 0.05 { 1.0 } else { 0.35 }, gear: height < 40.0 && m.pace() < 60.0, armed: RAILS.len() }
    }

    pub fn parked(pos: Vec3, yaw: f32) -> Self {
        Self { pos, rot: Quat::from_rotation_y(yaw), hover: 0.0, thrust: 0.0, gear: true, armed: RAILS.len() }
    }
}

pub fn draw_jet(renderer: &mut Renderer, j: &JetPose) {
    let model = Mat4::from_rotation_translation(j.rot, j.pos);
    let plain = |m: Mat4| InstanceRaw::new(m, [1.0; 4]);
    let center = j.pos + j.rot * Vec3::new(0.0, 2.2, 0.3);
    renderer.submit(MeshId::JetVtol, plain(model), center, 9.2);
    // The swivel only turns down: 95 degrees leans the jet forward a little.
    let nozzle = model * Mat4::from_translation(NOZZLE) * Mat4::from_rotation_x(-1.62 * j.hover);
    renderer.submit(MeshId::JetNozzle, plain(nozzle), nozzle.w_axis.truncate(), 1.9);
    if j.gear {
        renderer.submit(MeshId::JetGear, plain(model), center - Vec3::Y, 5.6);
    }
    for r in &RAILS[..j.armed.min(RAILS.len())] {
        let m = model * Mat4::from_translation(*r) * Mat4::from_scale(Vec3::splat(5.0));
        renderer.submit(MeshId::Missile, plain(m), m.w_axis.truncate(), 1.6);
    }
    // Door of the fan, hinged at the back
    let door = model * Mat4::from_translation(FAN_DOOR) * Mat4::from_rotation_x(-1.15 * j.hover) * Mat4::from_translation(Vec3::new(0.0, 0.24, 0.72)) * Mat4::from_scale(Vec3::new(1.15, 0.06, 1.45));
    renderer.submit(MeshId::Box, InstanceRaw::new(door, [0.12, 0.135, 0.15, 1.0]), door.w_axis.truncate(), 1.2);
    if j.thrust > 0.4 {
        // Blue-white core and orange flame
        for (r, l, c) in [(0.62, 1.5, [0.75, 0.86, 1.0, 3.2]), (0.86, 2.6, [1.0, 0.52, 0.20, 1.9])] {
            let m = nozzle * Mat4::from_translation(Vec3::new(0.0, 0.0, -1.5 - l * 0.5)) * Mat4::from_rotation_y(std::f32::consts::PI) * Mat4::from_scale(Vec3::new(r * 11.0, r * 11.0, l / 1.8));
            renderer.submit(MeshId::Tracer, InstanceRaw::new(m, c), m.w_axis.truncate(), l);
        }
    }
}

/// Wind and dust under a hovering jet.
pub fn downwash(effects: &mut Effects, pos: Vec3, time: f32) {
    let floor = terrain_height(pos.x, pos.z);
    if pos.y - floor > 14.0 {
        return;
    }
    let out = Vec2::from_angle(time * 9.7);
    let at = Vec2::new(pos.x, pos.z) + out * 2.5;
    if floor > 0.05 {
        effects.spawn_dash_dust(at, -out * 2.5);
    } else {
        effects.spawn_spray(Vec3::new(at.x, 0.1, at.y), Vec3::new(out.x * 6.0, 2.0, out.y * 6.0), 0.9);
    }
}

/// Oval flown around the area: center, half axes and altitude.
#[derive(Copy, Clone, Debug)]
struct Circuit {
    center: Vec2,
    half: Vec2,
    alt: f32,
}

/// Whole flight from `home`: up, laps, back over the stern and down.
fn sortie(home: Vec3, circuit: &Circuit, slot: usize) -> Vec<Knot> {
    let alt = circuit.alt + 13.0 * slot as f32;
    let up = |t: f32, dz: f32, y: f32, dx: f32| pass(t, home.x + dx, y, home.z + dz);
    let mut path = vec![
        halt(0.0, home.x, home.y, home.z),
        halt(5.0, home.x, home.y + HOVER, home.z),
        up(8.0, 22.0, home.y + HOVER + 3.0, 0.0),
        up(11.0, 115.0, home.y + 30.0, 2.0),
        up(13.8, 290.0, alt * 0.85, 34.0),
    ];
    let leg = |path: &mut Vec<Knot>, p: Vec3, speed: f32| {
        let last = path[path.len() - 1];
        path.push(Knot { t: last.t + last.p.distance(p) / speed, p, stop: false });
    };
    let exit = Vec2::new(home.x, home.z + 300.0) - circuit.center;
    let first = (exit.y / circuit.half.y).atan2(exit.x / circuit.half.x) + 0.95;
    // Leaves the oval on its -X side, where it flies towards the stern of the ship.
    let step = std::f32::consts::TAU / TURNS as f32;
    let past = ((std::f32::consts::PI - first).rem_euclid(std::f32::consts::TAU) / step).round() as usize;
    let total = LAPS * TURNS + past + 1;
    for k in 0..total {
        let a = first + k as f32 * step;
        let p = circuit.center + Vec2::from_angle(a) * circuit.half;
        leg(&mut path, Vec3::new(p.x, alt + 8.0 * (a * 2.0).sin(), p.y), SPEED);
    }
    // Straight along the ship, half a circle behind its stern and in over the deck.
    let from = path[path.len() - 1].p;
    let (radius, turn_z) = ((home.x - from.x) * 0.5, home.z - 330.0);
    let legs = ((from.z - turn_z) / 110.0).ceil().max(1.0) as usize;
    for k in 1..=legs {
        let s = k as f32 / legs as f32;
        leg(&mut path, Vec3::new(from.x, alt + (home.y + 62.0 - alt) * s, from.z + (turn_z - from.z) * s), 82.0);
    }
    for k in 1..=6 {
        let a = k as f32 / 6.0 * std::f32::consts::PI;
        leg(&mut path, Vec3::new(home.x - radius - radius * a.cos(), home.y + 62.0 - 2.5 * k as f32, turn_z - radius * a.sin()), 74.0 - 2.0 * k as f32);
    }
    for (y, z, speed) in [(41.0, -215.0, 54.0), (34.0, -120.0, 44.0), (26.0, -48.0, 29.0)] {
        leg(&mut path, Vec3::new(home.x, home.y + y, home.z + z), speed);
    }
    let t = path[path.len() - 1].t;
    path.push(halt(t + 6.5, home.x, home.y + HOVER, home.z));
    path.push(halt(t + 13.0, home.x, home.y, home.z));
    path
}

struct Jet {
    home: Vec3,
    path: Vec<Knot>,
    /// Seconds since takeoff; negative while it waits on deck.
    t: f32,
}

impl Jet {
    fn landed(&self) -> bool {
        self.t <= 0.0 || self.t >= self.path[self.path.len() - 1].t
    }

    fn pose(&self) -> JetPose {
        if self.landed() {
            return JetPose { thrust: if self.t > -3.0 && self.t <= 0.0 { 0.35 } else { 0.0 }, hover: smooth(-3.0, -0.5, self.t) * (self.t <= 0.0) as i32 as f32, ..JetPose::parked(self.home, 0.0) };
        }
        JetPose::new(&motion(&self.path, self.t), 0.0, self.home.y)
    }
}

#[derive(Default)]
pub struct Jets {
    list: Vec<Jet>,
    /// They keep flying one sortie after another.
    pub active: bool,
    time: f32,
}

impl Jets {
    pub fn reset(&mut self, map: MapId) {
        self.list.clear();
        self.active = true;
        let (ship, circuit) = match map {
            MapId::Carrier => (Vec2::ZERO, Circuit { center: Vec2::new(20.0, 40.0), half: Vec2::new(330.0, 350.0), alt: 78.0 }),
            MapId::Fortress => (CARRIER_AT, Circuit { center: Vec2::new(0.0, -20.0), half: Vec2::new(255.0, 235.0), alt: 74.0 }),
            _ => return,
        };
        for (k, spot) in SPOTS.into_iter().enumerate() {
            let home = Vec3::new(ship.x + spot.x, DECK_H, ship.y + spot.y);
            self.list.push(Jet { home, path: sortie(home, &circuit, k), t: -WARMUP - GAP * k as f32 });
        }
    }

    /// Any fighters on this map.
    pub fn any(&self) -> bool {
        !self.list.is_empty()
    }

    /// Sends the fighters up, or keeps them on deck once they are back.
    pub fn toggle(&mut self) {
        self.active = !self.active;
        if self.active {
            for (k, j) in self.list.iter_mut().enumerate().filter(|(_, j)| j.landed()) {
                j.t = -2.5 - GAP * k as f32;
            }
        }
    }

    pub fn airborne(&self) -> usize {
        self.list.iter().filter(|j| !j.landed()).count()
    }

    /// Fighters in the air.
    pub fn flying(&self) -> impl Iterator<Item = Vec3> + '_ {
        self.list.iter().filter(|j| !j.landed()).map(|j| motion(&j.path, j.t).pos)
    }

    pub fn update(&mut self, dt: f32, effects: &mut Effects) {
        let puff = (self.time * 14.0) as u32 != ((self.time + dt) * 14.0) as u32;
        self.time += dt;
        for j in &mut self.list {
            if j.t <= 0.0 && !self.active {
                j.t = -REST;
                continue;
            }
            j.t += dt;
            let end = j.path[j.path.len() - 1].t;
            if j.t > end {
                // Next sortie after a rest
                j.t = if self.active { -REST } else { -REST * 2.0 };
            }
            if puff && !j.landed() {
                let m = motion(&j.path, j.t);
                if m.pace() < 30.0 {
                    downwash(effects, m.pos, self.time);
                }
            }
        }
    }

    /// Under fire, each fighter drops countermeasures now and then.
    pub fn evade(&self, dt: f32, ord: &mut Ordnance) {
        let beat = (self.time * 6.0) as u32 != ((self.time - dt) * 6.0) as u32;
        for (k, j) in self.list.iter().enumerate().filter(|(_, j)| beat && !j.landed()) {
            let m = motion(&j.path, j.t);
            if (self.time + k as f32 * 3.7) % 11.0 < 1.5 && m.pace() > 60.0 {
                ord.countermeasures(m.pos, m.flight(0.0), m.vel);
            }
        }
    }

    /// Parked fighters block the way.
    pub fn push_out(&self, p: Vec2, radius: f32) -> Vec2 {
        let mut p = p;
        for j in &self.list {
            let pose = j.pose();
            let d = p - Vec2::new(pose.pos.x, pose.pos.z);
            if pose.pos.y > j.home.y + 2.0 || d.length_squared() > 100.0 {
                continue;
            }
            let (half, back, front) = (2.0 + radius, -6.5 - radius, 7.5 + radius);
            if d.x.abs() < half && d.y > back && d.y < front {
                p.x += half.copysign(d.x) - d.x;
            }
        }
        p
    }

    /// Position and thrust of the running engine closest to `ear`.
    pub fn engine(&self, ear: Vec3) -> Option<(Vec3, f32)> {
        self.list.iter().map(Jet::pose).filter(|p| p.thrust > 0.1).map(|p| (p.pos, p.thrust)).min_by(|a, b| a.0.distance_squared(ear).total_cmp(&b.0.distance_squared(ear)))
    }

    pub fn render(&self, renderer: &mut Renderer) {
        for j in &self.list {
            draw_jet(renderer, &j.pose());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::{set_ground_profile, GroundProfile};

    #[test]
    fn sorties_are_smooth_clear_the_ground_and_end_at_home() {
        for (map, ground) in [(MapId::Carrier, GroundProfile::Carrier), (MapId::Fortress, GroundProfile::Fortress)] {
            set_ground_profile(ground);
            let mut jets = Jets::default();
            jets.reset(map);
            for (k, j) in jets.list.iter().enumerate() {
                let end = j.path[j.path.len() - 1].t;
                let mut t = 0.0;
                let mut last = motion(&j.path, 0.0);
                while t < end {
                    t += 0.05;
                    let m = motion(&j.path, t);
                    let speed = m.pos.distance(last.pos) / 0.05;
                    assert!(speed < 135.0, "{map:?} jet {k}: {speed} m/s at {t}");
                    assert!(m.pos.y >= terrain_height(m.pos.x, m.pos.z) - 0.02, "{map:?} jet {k} under the ground at {t}: {}", m.pos);
                    let far = Vec2::new(m.pos.x - j.home.x, m.pos.z - j.home.z).length();
                    assert!(far < 30.0 || m.pos.y > j.home.y + 12.0, "{map:?} jet {k} low at {t}: {}", m.pos);
                    let a = JetPose::new(&last, 0.0, j.home.y).rot;
                    assert!(a.angle_between(JetPose::new(&m, 0.0, j.home.y).rot) < 0.30, "{map:?} jet {k} snaps at {t}");
                    last = m;
                }
                assert!(last.pos.distance(j.home) < 0.01);
            }
        }
    }

    #[test]
    fn they_fly_by_themselves_and_stay_when_told() {
        set_ground_profile(GroundProfile::Carrier);
        let (mut jets, mut fx) = (Jets::default(), Effects::new());
        jets.reset(MapId::Carrier);
        let run = |jets: &mut Jets, fx: &mut Effects, s: f32| (0..(s * 30.0) as i32).for_each(|_| jets.update(1.0 / 30.0, fx));
        run(&mut jets, &mut fx, 40.0);
        assert_eq!(jets.airborne(), 3);
        jets.toggle();
        run(&mut jets, &mut fx, 160.0);
        assert_eq!(jets.airborne(), 0);
        run(&mut jets, &mut fx, 60.0);
        assert_eq!(jets.airborne(), 0);
        jets.toggle();
        run(&mut jets, &mut fx, 20.0);
        assert!(jets.airborne() >= 2);
    }
}
