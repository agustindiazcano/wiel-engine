//! Night assault on the fortress island, a sequence of three minutes: fighters take off, the island shoots
//! back, missiles silence its guns, tiltrotors land marines in the fort and hovercraft on the
//! beach, and paratroopers jump over it. Everything is a function of time, so any shot can be watched on its own.
//! Afterwards the landing craft stay and the armored vehicles support the squad.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{EulerRot, Mat4, Quat, Vec2, Vec3};
use rand::Rng;

use toaster_engine::camera::TacticalCamera;
use toaster_engine::font::draw_text_centered;
use toaster_engine::lighting::View;
use toaster_engine::renderer::Renderer;
use toaster_engine::types::InstanceRaw;

use crate::game::allies::AllyShot;
use crate::game::cinematic::CinematicEvent;
use crate::game::effects::Effects;
use crate::game::flak::Flak;
use crate::game::ids::MeshId;
use crate::game::insertion::rotor_wash;
use crate::game::jets::{downwash, draw_jet, JetPose, SPOTS};
use crate::game::models::carrier::DECK_H;
use crate::game::models::fortress::{CARRIER_AT, YARD_H};
use crate::game::models::jets::RAILS;
use crate::game::models::landing::{BOW, DECK_Y, FANS, GUN, TURRET};
use crate::game::models::terrain_height;
use crate::game::ordnance::{glow, Ordnance};
use crate::game::soldier::{self, Outfit, SoldierPose};
use crate::game::sound::bank::Sfx;
use crate::game::track::{halt, motion, pass, smooth, wrap, Knot, Motion};
use crate::game::vehicles::draw_osprey;
use crate::game::weapons::WeaponKind;
use crate::game::world::fortress::YARD_PADS;
use crate::game::world::{Surface, World};
use crate::game::zombie::ZombieManager;

// Chapters, in seconds.
const BARRAGE: f32 = 24.0;
const STRIKE: f32 = 46.0;
const FORT: f32 = 62.0;
const BEACH: f32 = 88.0;
/// Fifteen seconds through the thermal camera of a gunship.
const GUNSHIP: f32 = 116.0;
/// Ten seconds through the night goggles of a marine, and ten through the thermal sight of another.
const GOGGLES: f32 = 131.0;
const SCOPE: f32 = 141.0;
const LAST: f32 = 151.0;
const DROP: f32 = 155.0;
pub const END: f32 = 182.0;
/// Start of every shot.
const SHOTS: [f32; 31] = [0.0, 6.0, 12.0, 18.0, BARRAGE, 29.5, 35.5, 38.5, 41.0, STRIKE, 51.0, 56.5, FORT, 69.0, 76.0, 82.0, BEACH, 94.0, 99.5, 105.5, 111.5, GUNSHIP, GOGGLES, SCOPE, LAST, DROP, DROP + 3.5, DROP + 8.6, DROP + 12.5, DROP + 18.5, DROP + 23.0];
/// The tiltrotors take off again after the sequence, and are gone by the second time.
const LIFT_OFF: f32 = END + 3.0;
const GONE: f32 = END + 26.0;

/// Batteries that the missiles destroy, and when each missile leaves its rail.
const STRIKES: [(usize, f32); 6] = [(0, 49.6), (1, 49.9), (2, 50.6), (3, 50.9), (6, 51.7), (7, 52.0)];
/// Soldier with a guided missile: his place, and when it is launched, turns to the decoys and blows up.
const SHOOTER: Vec2 = Vec2::new(-12.0, -98.0);
const HUNT: (f32, f32, f32) = (39.5, 43.3, 44.5);
/// Illumination flares of the hovercraft, as soon as they land: craft, time, and where they hang.
const STARS: [(usize, f32, f32, f32); 6] = [(0, 100.9, -40.0, -112.0), (1, 101.5, 36.0, -108.0), (0, 102.3, -8.0, -96.0), (1, 103.2, 62.0, -88.0), (0, 111.0, -30.0, -92.0), (1, 112.0, 24.0, -90.0)];
/// Lanes of the hovercraft and where their centers stop.
const LANES: [f32; 2] = [-34.0, 34.0];
const STOP_Z: f32 = -139.0;
const RAMP_OPEN: f32 = 101.6;
const ROLL_OUT: f32 = 102.6;
const TOUCH: f32 = 80.0;

const JOG: f32 = 4.3;
const ARMOR_RANGE: f32 = 64.0;

/// Takeoff of the first fighter from its spot on deck; the others repeat it later.
const LAUNCH: [Knot; 8] = [
    halt(0.0, 0.0, 0.0, 0.0), halt(6.6, 0.0, 0.0, 0.0), halt(11.8, 0.0, 15.0, 0.0), pass(14.6, 0.0, 18.5, 24.0),
    pass(18.0, 0.0, 29.0, 125.0), pass(21.0, 0.0, 44.0, 250.0), pass(24.0, 6.0, 58.0, 425.0), pass(27.0, 12.0, 70.0, 640.0),
];
const LAUNCH_GAP: f32 = 4.2;
/// Attack run over the fort.
const RUN: [Knot; 7] = [
    pass(43.0, 0.0, 112.0, -870.0), pass(46.0, 0.0, 104.0, -610.0), pass(50.0, 0.0, 80.0, -270.0), pass(53.6, 0.0, 56.0, 40.0),
    pass(56.5, 8.0, 98.0, 280.0), pass(60.0, 60.0, 170.0, 560.0), pass(64.0, 180.0, 210.0, 860.0),
];
const RUN_LANES: [(f32, f32, f32); 3] = [(-26.0, 0.0, 0.0), (6.0, 7.0, 0.9), (38.0, 14.0, 1.8)];
/// Tiltrotor in the lane of its pad. It arrives nose first and turns its ramp to the barracks.
const INBOUND: [Knot; 8] = [
    pass(58.0, 0.0, 58.0, -720.0), pass(62.0, 0.0, 54.0, -505.0), pass(66.0, 0.0, 50.0, -290.0), pass(70.0, 0.0, 44.0, -112.0),
    pass(72.8, 0.0, 36.0, -26.0), halt(75.4, 0.0, 30.0, 0.0), halt(TOUCH, 0.0, YARD_H, 0.0), halt(LIFT_OFF, 0.0, YARD_H, 0.0),
];
const OUTBOUND: [Knot; 6] = [
    halt(LIFT_OFF, 0.0, YARD_H, 0.0), halt(LIFT_OFF + 5.5, 0.0, 34.0, 0.0), pass(LIFT_OFF + 9.0, 0.0, 40.0, 38.0), pass(LIFT_OFF + 13.0, 30.0, 52.0, 190.0),
    pass(LIFT_OFF + 18.0, 90.0, 62.0, 440.0), pass(GONE, 170.0, 70.0, 700.0),
];
/// Four more tiltrotors, in two pairs, cross the beach towards +X: altitude, speed, time over x = 0 and lanes.
const DROP_ALT: f32 = 60.0;
const DROP_SPEED: f32 = 20.0;
const DROP_OVER: f32 = DROP + 11.0;
const DROP_LANES: [(f32, f32, f32); 4] = [(-101.0, 0.0, 0.0), (-121.0, 5.0, 0.9), (-96.0, 2.0, 4.6), (-117.0, 7.0, 5.4)];
/// First jump of each aircraft, seconds between jumps and jumpers.
const JUMP: f32 = DROP + 6.6;
const JUMP_GAP: f32 = 0.42;
const JUMPERS: usize = 11;
/// Edge of the ramp, from the aircraft.
const RAMP_EDGE: Vec3 = Vec3::new(0.0, 0.92, -8.0);
/// Machine guns on the towers of the fort.
const TOWER_GUNS: [Vec3; 6] = [
    Vec3::new(-48.0, YARD_H + 11.0, -48.0), Vec3::new(48.0, YARD_H + 11.0, -48.0), Vec3::new(-9.0, YARD_H + 11.0, -48.0),
    Vec3::new(9.0, YARD_H + 11.0, -48.0), Vec3::new(-48.0, YARD_H + 11.0, 48.0), Vec3::new(48.0, YARD_H + 11.0, 48.0),
];
/// Searchlights: the towers at the back and two in front.
const LAMPS: [Vec3; 4] = [Vec3::new(-44.0, YARD_H + 10.4, 44.0), Vec3::new(44.0, YARD_H + 10.4, 44.0), Vec3::new(-70.0, 6.5, -58.0), Vec3::new(70.0, 6.5, -58.0)];
/// Hovercraft: distance to its stop.
const CRUISE: [Knot; 6] = [
    pass(84.0, 0.0, 0.0, -390.0), pass(88.0, 0.0, 0.0, -286.0), pass(94.5, 0.0, 0.0, -110.0), pass(98.2, 0.0, 0.0, -26.0),
    halt(100.8, 0.0, 0.0, 0.0), halt(END, 0.0, 0.0, 0.0),
];
/// Armored vehicle from the cargo deck to its firing position, on the +X lane.
const ADVANCE: [Knot; 8] = [
    halt(88.0, 34.0, 0.0, STOP_Z + 1.5), halt(ROLL_OUT, 34.0, 0.0, STOP_Z + 1.5), pass(104.6, 34.5, 0.0, -127.0), pass(106.6, 39.5, 0.0, -116.0),
    pass(109.0, 41.0, 0.0, -105.0), pass(112.0, 37.5, 0.0, -93.0), pass(115.0, 33.5, 0.0, -82.0), halt(117.5, 32.5, 0.0, -78.0),
];

#[derive(Copy, Clone, Debug, PartialEq)]
enum Base {
    Ground,
    /// Rides hovercraft `n` until it leaves; its first point is on that deck.
    Craft(usize),
}

/// A scripted soldier.
#[derive(Copy, Clone, Debug)]
struct Actor {
    /// When it is on scene.
    span: (f32, f32),
    base: Base,
    way: [Vec2; 3],
    /// Time it starts walking, and time it falls.
    leave: f32,
    dies: f32,
    /// What it shoots at.
    aim: Vec3,
    /// It only shoots after this.
    opens: f32,
    weapon: WeaponKind,
    outfit: Outfit,
    seed: f32,
}

struct Stance {
    ground: Vec3,
    yaw: f32,
    moving: bool,
    walked: f32,
    /// Shooting right now.
    burst: bool,
    death: f32,
}

/// Armored vehicle once it fights on its own.
#[derive(Copy, Clone, Debug, Default)]
struct Tank {
    turret: f32,
    pitch: f32,
    wait: f32,
    left: u32,
    recoil: f32,
}

pub struct Assault {
    pub active: bool,
    /// The landing force is on the island, in the sequence or after it.
    landed: bool,
    t: f32,
    cast: Vec<Actor>,
    tanks: [Tank; 2],
    /// Field of view and near plane to go back to after the optics.
    lens: Option<(f32, f32)>,
    /// Sounds of the last update.
    pub noises: Vec<(Sfx, Vec3)>,
}

fn on_ground(p: Vec2) -> Vec3 {
    Vec3::new(p.x, terrain_height(p.x, p.y), p.y)
}

fn hash(k: usize, n: u32) -> f32 {
    let x = (k as u32).wrapping_mul(0x9E37_79B1) ^ n.wrapping_mul(0x85EB_CA77);
    ((x ^ x >> 15).wrapping_mul(0x2C1B_3C6D) >> 8) as f32 / (1u32 << 24) as f32
}

/// Shifts a path to another place and time.
fn shifted(path: &[Knot], t: f32, by: Vec3) -> Motion {
    let m = motion(path, t);
    Motion { pos: m.pos + by, ..m }
}

/// Circle over the island while its guns shoot.
fn weave(t: f32, k: usize) -> Motion {
    let at = |t: f32| {
        let a = 0.46 * t + k as f32 * 2.1 + 2.6;
        let r = 150.0 + 24.0 * (t * 0.31 + k as f32).sin();
        Vec3::new(a.cos() * r, 66.0 + 11.0 * k as f32 + 9.0 * (t * 0.8 + k as f32 * 2.0).sin(), -40.0 + a.sin() * r)
    };
    const D: f32 = 0.05;
    let (a, b, c) = (at(t - D), at(t), at(t + D));
    Motion { pos: b, vel: (c - a) / (2.0 * D), acc: (a + c - b * 2.0) / (D * D) }
}

fn jet(t: f32, k: usize) -> Option<JetPose> {
    if t < BARRAGE {
        let home = Vec3::new(CARRIER_AT.x + SPOTS[k].x, DECK_H, CARRIER_AT.y + SPOTS[k].y);
        let own = t - LAUNCH_GAP * k as f32;
        let mut pose = JetPose::new(&shifted(&LAUNCH, own.max(0.0), home + Vec3::new(k as f32 * -9.0 * smooth(16.0, 24.0, own), 0.0, 0.0)), 0.0, DECK_H);
        // The nozzle turns down while the engine warms up.
        pose.hover *= smooth(2.0, 5.0, own);
        pose.thrust = if own > 4.5 { pose.thrust } else { 0.0 };
        return Some(pose);
    }
    if t < STRIKE {
        return Some(JetPose { gear: false, ..JetPose::new(&weave(t, k), 0.0, 0.0) });
    }
    if t < FORT + 2.0 {
        let (x, y, late) = RUN_LANES[k];
        let pose = JetPose::new(&shifted(&RUN, t - late, Vec3::new(x, y, 0.0)), 0.0, 0.0);
        let fired = STRIKES.iter().enumerate().filter(|(n, s)| n / 2 == k && t >= s.1).count();
        return Some(JetPose { gear: false, armed: RAILS.len() - fired, ..pose });
    }
    // Two of them pass over the beach at the end.
    if (LAST - 3.0..LAST + 11.0).contains(&t) && k < 2 {
        let path = [pass(LAST - 4.0, -260.0, 70.0, -330.0), pass(LAST, -70.0, 46.0, -120.0), pass(LAST + 3.0, 90.0, 52.0, 90.0), pass(LAST + 8.0, 330.0, 120.0, 420.0)];
        let m = shifted(&path, t, Vec3::new(-24.0, 9.0, -20.0) * k as f32);
        return Some(JetPose { gear: false, armed: 2, ..JetPose::new(&m, 0.7, 0.0) });
    }
    None
}

/// Position, attitude and engine tilt of a tiltrotor.
fn osprey(t: f32, k: usize) -> Option<(Vec3, Quat, f32)> {
    if !(FORT - 1.0..GONE).contains(&t) {
        return None;
    }
    let pad = YARD_PADS[k];
    if t < LIFT_OFF {
        // A loose wedge far out, abreast over the fort.
        let far = 1.0 - smooth(68.0, 74.0, t);
        let back = if k == 1 { 0.0 } else { -17.0 };
        let by = Vec3::new(pad.x, k as f32 * 2.2 * far, pad.y + back * far);
        let m = shifted(&INBOUND, t, by);
        let rot = m.flight(PI * smooth(74.4, 78.6, t));
        // Nose up to brake
        let flare = smooth(68.5, 71.5, t) * (1.0 - smooth(73.5, 75.4, t));
        let sway = 0.02 * (t * 1.7 + k as f32 * 2.0).sin() * (1.0 - smooth(TOUCH - 1.0, TOUCH, t));
        return Some((m.pos, rot * Quat::from_euler(EulerRot::YXZ, 0.0, -0.20 * flare, sway), smooth(20.0, 48.0, m.pace())));
    }
    let m = shifted(&OUTBOUND, t - k as f32 * 0.9, Vec3::new(pad.x, 0.0, pad.y));
    Some((m.pos, m.flight(0.0) * Quat::from_rotation_y(if m.pace() < 6.0 { PI * (1.0 - smooth(LIFT_OFF + 1.5, LIFT_OFF + 5.0, t - k as f32 * 0.9)) } else { 0.0 }), smooth(20.0, 48.0, m.pace())))
}

/// Tiltrotor of the paratroopers: position and attitude.
fn dropper(t: f32, k: usize) -> Option<(Vec3, Quat)> {
    let (z, rise, late) = DROP_LANES[k];
    let own = t - late;
    (DROP - 1.0..END).contains(&t).then(|| {
        let sway = (t * 0.9 + k as f32 * 2.0).sin();
        (Vec3::new(DROP_SPEED * (own - DROP_OVER), DROP_ALT + rise + 0.35 * sway, z), Quat::from_euler(EulerRot::YXZ, FRAC_PI_2, 0.05, 0.02 * sway))
    })
}

/// What the gunship fires: time of the hit, place and size. Small rounds first, then 40 mm, then
/// the big cannon.
fn gunship_fire() -> impl Iterator<Item = (f32, Vec2, f32)> {
    let sweep = (0..24).map(|n| (119.4 + 0.085 * n as f32, CHARGES[0] + Vec2::new(-9.0 + 0.8 * n as f32, 3.0 * (n as f32 * 0.9).sin()), 0.32));
    let forty = (0..7).map(|n| (123.4 + 0.27 * n as f32, CHARGES[1] + Vec2::new(6.5 * (n as f32 * 2.4).cos(), 5.0 * (n as f32 * 2.4).sin()), 0.95));
    let big = [(127.6, CHARGES[2], 2.6), (129.4, CHARGES[2] + Vec2::new(9.0, 8.0), 2.6)];
    sweep.chain(forty).chain(big)
}

/// Groups that charge down the slope at the marines, and where each one is hit.
const CHARGES: [Vec2; 3] = [Vec2::new(-26.0, -86.0), Vec2::new(24.0, -82.0), Vec2::new(-2.0, -76.0)];
/// Seconds that a round flies to the ground.
const ROUND_TIME: f32 = 1.0;

/// Position of the gunship and the ground that its camera follows.
fn gunship(t: f32) -> (Vec3, Vec3) {
    let s = t - GUNSHIP;
    let a = -2.05 + 0.030 * s;
    let eye = Vec3::new(a.cos() * 215.0, 235.0, -88.0 + a.sin() * 215.0);
    let to = |n: usize| on_ground(CHARGES[n] - Vec2::new(0.0, 5.0));
    let look = to(0).lerp(to(1), smooth(6.0, 7.1, s)).lerp(to(2), smooth(10.2, 11.2, s));
    // The operator corrects all the time
    (eye, look + Vec3::new((t * 1.9).sin() + 0.4 * (t * 5.3).sin(), 0.0, (t * 1.4).cos()) * 0.8)
}

/// Vertical field of view of that camera: it zooms in on every group.
fn gunship_lens(t: f32) -> f32 {
    let s = t - GUNSHIP;
    let zoom = smooth(1.6, 2.2, s) * (1.0 - smooth(6.0, 6.5, s)) + smooth(7.2, 7.7, s) * (1.0 - smooth(10.0, 10.5, s));
    (13.0 - 4.5 * zoom).to_radians()
}

/// A marine seen from his own eyes: where he walks, and the enemies he shoots with the second of
/// each kill.
struct Point {
    from: Vec2,
    to: Vec2,
    start: f32,
    foes: &'static [(Vec2, f32)],
}

static POINTS: [Point; 2] = [
    Point {
        from: Vec2::new(-14.0, -122.0), to: Vec2::new(-11.0, -110.5), start: GOGGLES,
        foes: &[(Vec2::new(-25.0, -92.5), 2.2), (Vec2::new(-15.5, -87.0), 3.7), (Vec2::new(-6.0, -92.0), 5.1), (Vec2::new(5.0, -86.0), 6.6), (Vec2::new(-11.0, -80.0), 8.5)],
    },
    Point {
        from: Vec2::new(21.0, -122.0), to: Vec2::new(23.0, -111.5), start: SCOPE,
        foes: &[(Vec2::new(31.0, -94.0), 1.9), (Vec2::new(17.0, -87.0), 3.2), (Vec2::new(38.0, -90.0), 4.5), (Vec2::new(22.0, -80.0), 6.0), (Vec2::new(10.0, -89.0), 7.4), (Vec2::new(15.0, -76.0), 8.9)],
    },
];

struct Eyes {
    eye: Vec3,
    dir: Vec3,
    /// Pulling the trigger.
    firing: bool,
    stride: f32,
}

fn eyes(t: f32) -> Option<Eyes> {
    let p = POINTS.iter().find(|p| (p.start..p.start + 10.0).contains(&t))?;
    let s = t - p.start;
    let ground = |s: f32| p.from.lerp(p.to, smooth(0.0, 6.5, s));
    let at = ground(s);
    let stride = (ground(s + 0.05).distance(ground(s - 0.05)) / 0.1 / 3.5).min(1.0);
    let bob = Vec3::new(0.0, 0.035 * (s * 9.0).sin().abs(), 0.0) * stride;
    let eye = on_ground(at) + Vec3::Y * 1.62 + bob;
    let chest = |n: usize| on_ground(p.foes[n].0) + Vec3::Y * 1.18;
    // Turns to the next one shortly after each kill
    let n = p.foes.iter().position(|f| s < f.1 + 0.30).unwrap_or(p.foes.len() - 1);
    let aim = if n == 0 { chest(0) } else { chest(n - 1).lerp(chest(n), smooth(0.0, 0.50, s - p.foes[n - 1].1 - 0.30)) };
    let firing = p.foes.iter().any(|f| (f.1 - 0.50..f.1 + 0.06).contains(&s));
    let shake = if firing { 0.010 } else { 0.004 };
    let sway = Vec3::new((t * 2.3).sin() + 0.6 * (t * if firing { 47.0 } else { 5.1 }).sin(), 0.8 * (t * 2.9).cos() + 0.7 * (t * if firing { 53.0 } else { 4.3 }).sin(), 0.0) * shake;
    Some(Eyes { eye, dir: ((aim - eye).normalize_or(Vec3::Z) + sway).normalize(), firing, stride })
}

/// The guided missile that misses: it chases the second fighter and ends in one of its decoys.
fn hunter(t: f32) -> Option<Vec3> {
    let (launch, turn, end) = HUNT;
    if !(launch..end).contains(&t) {
        return None;
    }
    let from = on_ground(SHOOTER) + Vec3::Y * 1.9;
    let prey = weave(t, 1);
    let dir = prey.vel.normalize_or(Vec3::Z);
    let u = (t - launch) / (end - launch);
    // Falls short all the way, and at the end it dives after the decoys.
    let tail = prey.pos - dir * (46.0 - 24.0 * u);
    let bait = Vec3::new(dir.z, 0.0, -dir.x) * 9.0 - Vec3::Y * 17.0 - dir * 12.0;
    let goal = tail + bait * smooth(turn, end, t);
    Some(from.lerp(goal, smooth(-0.35, 0.80, u).max(u * u)))
}

/// Illumination flare `k` of the hovercraft: place and strength.
fn star(t: f32, k: usize) -> Option<(Vec3, f32)> {
    const RISE: f32 = 1.5;
    let (c, at, x, z) = STARS[k];
    let s = t - at;
    if !(0.0..19.0).contains(&s) {
        return None;
    }
    let from = craft(END, c).0 + Vec3::new(0.0, 5.0, 4.0);
    let top = Vec3::new(x, 50.0 + 3.0 * (k % 2) as f32, z);
    if s < RISE {
        let u = s / RISE;
        return Some((from.lerp(top, 1.0 - (1.0 - u) * (1.0 - u)), 0.25));
    }
    Some((top + Vec3::new(0.8 * (s - RISE), -1.45 * (s - RISE), 0.0), smooth(RISE, RISE + 0.4, s) * (1.0 - smooth(16.0, 19.0, s))))
}

/// Paratrooper `n` of aircraft `k`: feet, heading, openness of the canopy, and whether it is still
/// aboard or already on its feet.
#[derive(Copy, Clone, Debug)]
struct Jumper {
    pos: Vec3,
    yaw: f32,
    canopy: f32,
    aboard: bool,
    landed: bool,
}

fn jumper(t: f32, k: usize, n: usize) -> Option<Jumper> {
    let leave = JUMP + DROP_LANES[k].2 + JUMP_GAP * n as f32;
    if t < leave {
        let (p, rot) = dropper(t, k)?;
        // The line shuffles to the edge of the ramp.
        let z = (RAMP_EDGE.z + 2.3 * (leave - t)).min(-5.6 + 0.74 * n as f32);
        let x = if n % 2 == 0 { -0.24 } else { 0.24 };
        let y = 0.97 - 0.09 * smooth(-6.3, -7.6, z);
        return Some(Jumper { pos: p + rot * Vec3::new(x, y, z), yaw: -FRAC_PI_2, canopy: 0.0, aboard: true, landed: false });
    }
    let (p, rot) = dropper(leave, k)?;
    let from = p + rot * RAMP_EDGE;
    let s = t - leave;
    // Free fall, the opening, and then a steady descent.
    const OPEN: f32 = 1.15;
    let fall = if s < OPEN { 4.9 * s * s } else { 4.9 * OPEN * OPEN + 6.4 * (s - OPEN) + 2.4 * (1.0 - (-2.0 * (s - OPEN)).exp()) };
    let drift = DROP_SPEED * (1.0 - (-0.9 * s).exp()) / 0.9;
    let sway = (s * 1.3 + n as f32).sin() * smooth(1.5, 3.0, s);
    let mut pos = from + Vec3::new(drift, -fall, 0.7 * sway + 0.35 * s);
    let floor = terrain_height(pos.x, pos.z);
    let landed = pos.y <= floor;
    pos.y = pos.y.max(floor);
    Some(Jumper { pos, yaw: -FRAC_PI_2 + (0.4 + 0.2 * n as f32) * smooth(0.5, 6.0, s), canopy: smooth(OPEN - 0.35, OPEN + 0.7, s), aboard: false, landed })
}

/// Center and attitude of a hovercraft, on the water or over the sand.
fn craft(t: f32, k: usize) -> (Vec3, Quat, f32) {
    let m = motion(&CRUISE, t - 0.7 * k as f32);
    let (x, z) = (LANES[k], STOP_Z + m.pos.z);
    let at = |dz: f32| terrain_height(x, z + dz);
    let (rear, front) = (at(-8.0), at(8.0));
    let fast = smooth(4.0, 24.0, m.pace());
    let bob = 0.10 * (t * 2.1 + k as f32 * 1.7).sin() * (0.4 + fast);
    let rot = Quat::from_euler(EulerRot::YXZ, 0.0, -((front - rear) / 16.0).atan() - 0.02 * fast + 0.012 * (t * 3.1).sin() * fast, 0.018 * (t * 1.9 + k as f32).sin() * fast);
    (Vec3::new(x, (rear + front) * 0.5 + 0.25 + bob, z), rot, m.pace())
}

/// Height of the way out of hovercraft `k`: cargo deck, ramp, sand.
fn way_out(k: usize, p: Vec2) -> f32 {
    let (c, rot, _) = craft(END, k);
    let out = p.y - c.z - BOW;
    let deck = (c + rot * Vec3::new(0.0, DECK_Y, out.min(0.0) + BOW)).y;
    let ground = terrain_height(p.x, p.y);
    deck + (ground - deck) * (out / 5.0).clamp(0.0, 1.0)
}

/// Ground point and attitude of an armored vehicle.
fn armor(t: f32, k: usize) -> (Vec3, Quat, f32) {
    let side = LANES[k].signum();
    let m = motion(&ADVANCE, t - 0.5 * k as f32);
    let p = Vec2::new(m.pos.x * side, m.pos.z);
    let yaw = m.yaw(0.0, 0.3, 1.5) * side;
    if t < ROLL_OUT {
        let (c, rot, _) = craft(t, k);
        return (c + rot * Vec3::new(0.0, DECK_Y, 1.5), rot, 0.0);
    }
    let ahead = Vec2::new(yaw.sin(), yaw.cos());
    let (front, rear) = (way_out(k, p + ahead * 2.2), way_out(k, p - ahead * 2.2));
    (Vec3::new(p.x, (front + rear) * 0.5, p.y), Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-((front - rear) / 4.4).atan()), m.pace())
}

impl Actor {
    fn stance(&self, t: f32) -> Option<Stance> {
        if t < self.span.0 || t >= self.span.1 {
            return None;
        }
        let clock = t.min(self.dies);
        let walked = (clock - self.leave).max(0.0) * JOG * (0.94 + 0.12 * self.seed);
        let legs = [self.way[0].distance(self.way[1]), self.way[1].distance(self.way[2])];
        let moving = walked > 0.0 && walked < legs[0] + legs[1];
        let p = if walked <= 0.0 {
            self.way[0]
        } else if walked < legs[0] {
            self.way[0].lerp(self.way[1], walked / legs[0])
        } else {
            self.way[1].lerp(self.way[2], ((walked - legs[0]) / legs[1].max(0.01)).min(1.0))
        };
        let ground = match self.base {
            Base::Ground => on_ground(p),
            Base::Craft(k) if t < RAMP_OPEN => {
                let (c, rot, _) = craft(t, k);
                c + rot * Vec3::new(self.way[0].x - LANES[k], DECK_Y, self.way[0].y - STOP_Z)
            }
            Base::Craft(k) => Vec3::new(p.x, way_out(k, p), p.y),
        };
        let to = Vec2::new(self.aim.x, self.aim.z) - p;
        let dir = if !moving { to } else if walked < legs[0] { self.way[1] - self.way[0] } else { self.way[2] - self.way[1] };
        let burst = !moving && t > self.opens && t < self.dies && (t * (0.55 + 0.25 * self.seed) + self.seed * 7.0).fract() < 0.42;
        Some(Stance { ground, yaw: dir.x.atan2(dir.y), moving: moving && t < self.dies, walked, burst, death: ((t - self.dies) / 0.5).clamp(0.0, 1.0) })
    }
}

/// Everybody on foot, with the marks where they stand.
fn cast() -> Vec<Actor> {
    const KIT: [WeaponKind; 5] = [WeaponKind::AssaultRifle, WeaponKind::Smg, WeaponKind::M249, WeaponKind::AssaultRifle, WeaponKind::AssaultRifle];
    let mut all = Vec::with_capacity(80);
    let v = Vec2::new;
    // Garrison of the yard, in front of the barracks
    let yard = [(-35.0, 27.0), (-30.5, 24.0), (-24.0, 28.5), (-12.5, 22.5), (-9.5, 29.0), (-1.2, 27.0), (1.4, 27.2), (8.5, 28.5), (13.8, 22.6), (21.5, 28.0), (29.0, 24.5), (35.5, 27.5)];
    let crowd = (0..22).map(|n| (-38.0 + 76.0 * (n as f32 + 0.6 * hash(n, 21)) / 22.0, 18.5 + 12.5 * hash(n, 22)));
    for (k, (x, z)) in yard.into_iter().chain(crowd).enumerate() {
        let at = v(x, z);
        let foe = on_ground(v(x * 0.8, 12.0)) + Vec3::Y * 1.2;
        all.push(Actor {
            span: (69.0, BEACH), base: Base::Ground, way: [at, at, at], leave: 1e6, dies: 81.4 + 6.2 * hash(k, 7), aim: foe, opens: 69.5 + hash(k, 5) * 2.0,
            weapon: WeaponKind::AssaultRifle, outfit: Outfit::Garrison, seed: hash(k, 1),
        });
    }
    // Marines run down the ramps of the tiltrotors and spread
    for (s, pad) in YARD_PADS.into_iter().enumerate() {
        for n in 0..8 {
            let k = s * 8 + n;
            let side = if n % 2 == 0 { -1.0 } else { 1.0 };
            let door = pad + v(side * 0.55, 6.2);
            let foot = pad + v(side * 0.9, 9.4);
            let post = pad + v(side * (1.4 + 1.9 * (n / 2) as f32), 14.6 - 0.9 * (n / 2) as f32 + hash(k, 3));
            let foe = yard[(s * 4 + n / 2).min(yard.len() - 1)];
            let leave = TOUCH + 0.7 + 0.42 * n as f32;
            all.push(Actor {
                span: (leave, BEACH), base: Base::Ground, way: [door, foot, post], leave, dies: 1e6, aim: on_ground(v(foe.0, foe.1)) + Vec3::Y * 1.1, opens: 0.0,
                weapon: KIT[k % KIT.len()], outfit: Outfit::Marine, seed: hash(k, 2),
            });
        }
    }
    // Trenches over the beach
    let trenches = [(-46.0f32, -84.0f32), (-20.0, -90.0), (0.0, -104.0), (20.0, -90.0), (46.0, -84.0)];
    for (k, i) in (0..5).flat_map(|t| (0..3).map(move |i| (t, i))) {
        let n = k * 3 + i;
        let at = v(trenches[k].0 + (i as f32 - 1.0) * 2.1, trenches[k].1 + 1.7 + 0.5 * hash(n, 4));
        let foe = on_ground(v(at.x * 0.8 + (hash(n, 9) - 0.5) * 30.0, -122.0)) + Vec3::Y * 1.2;
        all.push(Actor {
            span: (BEACH, 1e6), base: Base::Ground, way: [at, at, at], leave: 1e6, dies: 103.0 + 71.0 * hash(n, 8), aim: foe, opens: 97.0 + hash(n, 6) * 3.0,
            weapon: WeaponKind::AssaultRifle, outfit: Outfit::Garrison, seed: hash(n, 11),
        });
    }
    // The rest of the garrison: lines on the slope, and waves that run down from the gate
    for n in 0..34 {
        let x = -78.0 + 156.0 * (n as f32 + 0.7 * hash(n, 31)) / 34.0;
        let at = v(x + if x.abs() < 5.0 { 7.0 } else { 0.0 }, -70.0 - 24.0 * hash(n, 32));
        all.push(Actor {
            span: (BEACH, 1e6), base: Base::Ground, way: [at, at, at], leave: 1e6, dies: 100.0 + 77.0 * hash(n, 33), aim: on_ground(v(x * 0.7 + (hash(n, 34) - 0.5) * 24.0, -120.0)) + Vec3::Y * 1.2,
            opens: 95.0 + hash(n, 35) * 4.0, weapon: WeaponKind::AssaultRifle, outfit: Outfit::Garrison, seed: hash(n, 36),
        });
    }
    for n in 0..40 {
        let side = if n % 2 == 0 { -1.0 } else { 1.0 };
        let leave = 97.0 + 1.85 * n as f32;
        let gate = v(side * (0.8 + 1.4 * hash(n, 41)), -50.0);
        let bend = v(side * (3.0 + 5.0 * hash(n, 42)), -62.0);
        let post = v(side * (6.0 + 46.0 * hash(n, 43)), -84.0 - 15.0 * hash(n, 44));
        all.push(Actor {
            span: (leave, 1e6), base: Base::Ground, way: [gate, bend, post], leave, dies: leave + 4.0 + 13.0 * hash(n, 45), aim: on_ground(v(post.x * 0.9, -121.0)) + Vec3::Y * 1.2,
            opens: 0.0, weapon: WeaponKind::AssaultRifle, outfit: Outfit::Garrison, seed: hash(n, 46),
        });
    }
    // Three groups that charge at the marines until the gunship finds them
    for (g, center) in CHARGES.into_iter().enumerate() {
        for n in 0..14 {
            let k = 100 + g * 14 + n;
            let off = v((hash(k, 51) - 0.5) * 17.0, (hash(k, 52) - 0.5) * 11.0);
            let hit = [120.0, 124.2, 127.6][g] + if g == 2 { 0.05 } else { 1.1 * hash(k, 53) };
            let post = center + off;
            let back = v(center.x * 0.55 + off.x * 0.7, -59.0 + off.y * 0.3);
            // Timed to be on the spot, still running, when it is hit
            let pace = JOG * (0.94 + 0.12 * hash(k, 54));
            let ahead = post + (post - back).normalize_or(Vec2::NEG_Y) * 9.0;
            let leave = hit - back.distance(post) / pace;
            all.push(Actor {
                span: (leave.min(GUNSHIP), 1e6), base: Base::Ground, way: [back, post, ahead], leave, dies: hit, aim: on_ground(v(post.x, -120.0)) + Vec3::Y * 1.2,
                opens: 0.0, weapon: WeaponKind::AssaultRifle, outfit: Outfit::Garrison, seed: hash(k, 54),
            });
        }
    }
    // The ones that the two marines hunt in first person
    for p in &POINTS {
        for (n, &(at, dies)) in p.foes.iter().enumerate() {
            all.push(Actor {
                span: (GUNSHIP, 1e6), base: Base::Ground, way: [at, at, at], leave: 1e6, dies: p.start + dies, aim: on_ground(p.to) + Vec3::Y * 1.3, opens: p.start - 1.0,
                weapon: WeaponKind::AssaultRifle, outfit: Outfit::Garrison, seed: hash(n, 61),
            });
        }
    }
    // Marines of the hovercraft: out by both sides of the vehicle, then in line behind the front
    for (c, lane) in LANES.into_iter().enumerate() {
        for n in 0..12 {
            let k = c * 12 + n;
            let side = if n % 2 == 0 { -1.0 } else { 1.0 };
            let row = (n / 2) as f32;
            let start = v(lane + side * 2.55, STOP_Z + 7.6 - 2.1 * row);
            let foot = v(lane + side * 3.0, STOP_Z + BOW + 5.6);
            let inner = -lane.signum() * side;
            let post = v(lane + side * (3.6 + 2.3 * row) + inner * 0.6, -113.5 - 2.0 * hash(k, 3) + if inner > 0.0 { 4.0 } else { 0.0 });
            let foe = trenches[if lane < 0.0 { [0, 1, 1, 2][n % 4] } else { [4, 3, 3, 2][n % 4] }];
            all.push(Actor {
                span: (BEACH, 1e6), base: Base::Craft(c), way: [start, foot, post], leave: ROLL_OUT - 0.4 + 0.33 * n as f32, dies: 1e6, aim: on_ground(v(foe.0, foe.1)) + Vec3::Y * 1.1, opens: RAMP_OPEN,
                weapon: KIT[k % KIT.len()], outfit: Outfit::Marine, seed: hash(k, 12),
            });
        }
    }
    all
}

impl Assault {
    pub fn new() -> Self {
        Self { active: false, landed: false, t: 0.0, cast: Vec::new(), tanks: [Tank::default(); 2], lens: None, noises: Vec::with_capacity(32) }
    }

    pub fn start(&mut self) {
        *self = Self { active: true, landed: true, cast: cast(), ..Self::new() };
    }

    /// Without the sequence: `landed` leaves the vehicles where it would.
    pub fn settle(&mut self, landed: bool) {
        *self = Self { landed, t: GONE, ..Self::new() };
    }

    /// Batteries that the fighters destroyed.
    pub fn ruined() -> impl Iterator<Item = usize> {
        STRIKES.into_iter().map(|s| s.0)
    }

    /// Jumps to `t` seconds, for the sandbox.
    pub fn seek(&mut self, t: f32, flak: &mut Flak) {
        self.t = t.clamp(0.0, END - 0.1);
        for (k, at) in STRIKES {
            if self.t > at + 3.0 {
                flak.destroy(k);
            }
        }
    }

    /// What the anti-aircraft guns shoot at.
    pub fn targets(&self, out: &mut Vec<Vec3>) {
        if !self.active {
            return;
        }
        let t = self.t;
        if (BARRAGE - 1.0..FORT).contains(&t) {
            out.extend((0..3).filter_map(|k| jet(t, k)).map(|j| j.pos));
        }
        out.extend((0..DROP_LANES.len()).filter_map(|k| dropper(t, k)).map(|d| d.0).filter(|_| t < DROP + 16.0));
        out.extend((0..3).filter_map(|k| osprey(t, k)).map(|o| o.0).filter(|p| p.y > 26.0 && t < 74.0));
    }

    /// Loudest engine around `ear`: place, power and pitch.
    pub fn engine(&self, ear: Vec3) -> Option<(Vec3, f32, f32)> {
        if !self.landed || self.t >= GONE {
            return None;
        }
        let t = self.t;
        let jets = (0..3).filter_map(|k| jet(t, k)).filter(|j| j.thrust > 0.1).map(|j| (j.pos, 1.3 * j.thrust, 1.55));
        let rotors = (0..3).filter_map(|k| osprey(t, k)).map(|o| (o.0, 1.3, 0.62));
        let drops = (0..DROP_LANES.len()).filter(|_| self.active).filter_map(|k| dropper(t, k)).map(|o| (o.0, 1.4, 0.62));
        let crafts = (0..2).filter(|_| (BEACH..RAMP_OPEN + 2.0).contains(&t)).map(|k| (craft(t, k).0, 1.3, 0.85));
        jets.chain(rotors).chain(crafts).chain(drops).min_by(|a, b| a.0.distance_squared(ear).total_cmp(&b.0.distance_squared(ear)))
    }

    /// Runs the sequence, and what is left of it afterwards.
    pub fn update(&mut self, dt: f32, skip: bool, camera: &mut TacticalCamera, effects: &mut Effects, ord: &mut Ordnance, flak: &mut Flak) -> CinematicEvent {
        self.noises.clear();
        if !self.landed || self.t >= GONE {
            return CinematicEvent::None;
        }
        let before = self.t;
        self.t += dt;
        if skip && self.active {
            self.t = END;
            for (k, _) in STRIKES {
                flak.destroy(k);
            }
            ord.clear();
        }
        let t = self.t;
        self.wind(before, effects, ord);
        if !self.active {
            return CinematicEvent::None;
        }
        if !skip {
            // The truck fires in its own shot.
            if before < SHOTS[6] - 0.5 && t >= SHOTS[6] - 0.5 {
                flak.salvo(8);
            }
            self.strikes(before, flak, ord);
            self.gunfire(before, effects, ord);
            self.decoys(before, ord);
            self.shells(before, ord);
            self.gunship_rounds(before, ord);
            self.first_person(before, effects, ord);
        }
        if self.view() == View::Eye {
            if let Some((fov, near)) = self.lens.take() {
                (camera.fov_y, camera.near) = (fov, near);
            }
        } else {
            self.lens.get_or_insert((camera.fov_y, camera.near));
            (camera.fov_y, camera.near) = if self.thermal() { (gunship_lens(t), 0.5) } else { ((if t < SCOPE { 52.0f32 } else { 34.0 }).to_radians(), 0.07) };
        }
        if t >= END {
            self.active = false;
            camera.cinematic = None;
            return CinematicEvent::Finished;
        }
        camera.cinematic = Some(self.shot());
        CinematicEvent::None
    }

    /// Dust, spray and downwash.
    fn wind(&self, before: f32, effects: &mut Effects, ord: &mut Ordnance) {
        let t = self.t;
        if (before * 26.0) as u32 == (t * 26.0) as u32 {
            return;
        }
        for k in 0..3 {
            if let Some(j) = jet(t, k).filter(|j| t < BARRAGE && j.hover > 0.6 && j.thrust > 0.3) {
                downwash(effects, j.pos, t + k as f32);
            }
            if let Some((pos, _, tilt)) = osprey(t, k).filter(|o| o.2 < 0.3 && (t < TOUCH + 2.0 || t > LIFT_OFF)) {
                let height = pos.y - terrain_height(pos.x, pos.z);
                if height < 24.0 && tilt < 0.2 {
                    for s in [-1.0f32, 1.0] {
                        rotor_wash(effects, pos + Vec3::X * 7.0 * s, height.min(12.0), t * 1.3 + k as f32 + s);
                    }
                }
            }
        }
        for k in 0..2 {
            let (c, rot, pace) = craft(t, k);
            if !(BEACH - 1.0..RAMP_OPEN).contains(&t) {
                continue;
            }
            let power = (0.35 + pace / 26.0).min(1.2);
            let n = (t * 26.0) as usize;
            for s in [-1.0f32, 1.0] {
                let z = -11.0 + 23.0 * hash(n, 3 + k as u32 * 2 + (s > 0.0) as u32);
                let at = c + rot * Vec3::new(s * 7.0, 0.0, z);
                let out = Vec3::new(s * 6.5 * power, 3.2 * power, -4.0 * power);
                if terrain_height(at.x, at.z) > 0.05 {
                    effects.spawn_dash_dust(Vec2::new(at.x, at.z), Vec2::new(-s * 2.2, 0.0));
                } else {
                    ord.mist(Vec3::new(at.x, 0.5, at.z), out, 1.0 * power + 0.2, 0.9);
                    ord.mist(c + Vec3::new(s * 4.0, 0.4, -14.0), Vec3::new(s * 2.0, 2.0, 6.0) * power, 1.5 * power + 0.2, 1.6);
                }
            }
        }
    }

    /// Missiles that leave the rails, and batteries lost when they arrive.
    fn strikes(&mut self, before: f32, flak: &mut Flak, ord: &mut Ordnance) {
        let t = self.t;
        for (n, (k, at)) in STRIKES.into_iter().enumerate() {
            if before < at && t >= at {
                if let Some(j) = jet(t, n / 2) {
                    let rail = j.pos + j.rot * RAILS[3 - n % 2];
                    ord.missile(rail, j.rot * Vec3::new(0.0, -6.0, 88.0), Flak::place(k));
                    self.noises.push((Sfx::Dash, rail));
                }
            }
            if t > at && ord.bursts.iter().any(|b| b.pos.distance(Flak::place(k)) < 2.0) {
                flak.destroy(k);
                // Its ammunition goes with it.
                ord.explosion(Flak::place(k) + Vec3::Y, 2.8);
            }
        }
    }

    /// Rifles, machine guns and the cannons of the vehicles.
    fn gunfire(&mut self, before: f32, effects: &mut Effects, ord: &mut Ordnance) {
        const RATE: f32 = 9.0;
        let t = self.t;
        let mut rng = rand::thread_rng();
        for a in &self.cast {
            let beat = |t: f32| (t * RATE + a.seed * 5.0) as u32;
            if beat(before) == beat(t) {
                continue;
            }
            let Some(s) = a.stance(t).filter(|s| s.burst) else { continue };
            let muzzle = soldier::muzzle_world(s.ground, s.yaw, a.weapon);
            let miss = Vec3::new(rng.gen_range(-3.4..3.4), rng.gen_range(-1.0..2.4), rng.gen_range(-3.4..3.4));
            let end = muzzle + (a.aim + miss - muzzle) * rng.gen_range(1.0..1.9);
            if a.outfit == Outfit::Garrison {
                effects.spawn_enemy_tracer(muzzle, end);
            } else {
                effects.spawn_tracer(muzzle, end, false);
            }
            effects.spawn_muzzle_flash(muzzle, Vec2::new(s.yaw.sin(), s.yaw.cos()));
            if rng.gen_bool(0.10) {
                ord.flash(muzzle, 8.0, 0.6);
            }
            let floor = terrain_height(end.x, end.z);
            if end.y < floor + 0.8 {
                effects.spawn_dirt(Vec3::new(end.x, floor, end.z));
            }
            self.noises.push((if a.weapon == WeaponKind::M249 { Sfx::M249 } else { Sfx::Rifle }, muzzle));
        }
        // Streams from the towers: at the aircraft first, then over the beach
        for (k, gun) in TOWER_GUNS.into_iter().enumerate() {
            let on = (t * 0.45 + k as f32 * 0.37).fract() < 0.66;
            let beat = |t: f32| (t * 13.0 + k as f32 * 0.31) as u32;
            if !on || beat(before) == beat(t) {
                continue;
            }
            let wander = Vec3::new((t * 0.9 + k as f32).sin() * 16.0, (t * 1.3 + k as f32 * 2.0).cos() * 6.0, (t * 0.7).cos() * 9.0);
            let sky = (0..3).filter_map(|n| jet(t, n)).map(|j| j.pos).next().filter(|_| (BARRAGE..FORT - 2.0).contains(&t));
            let sky = sky.or_else(|| dropper(t, k % 2).filter(|_| (DROP..DROP + 14.0).contains(&t) && k % 2 == 0).map(|d| d.0 - Vec3::Y * 24.0));
            let (goal, life) = match sky {
                Some(p) => (p + wander, 1.7),
                // Over the heads of the marines, into the sea
                None if t > 92.0 && k < 4 => (Vec3::new(gun.x * 0.9 + wander.x * 1.6, 4.0 + wander.y * 0.5, -165.0), 0.95),
                None => continue,
            };
            let red = k % 2 == 0;
            ord.shell(gun, (goal - gun).normalize_or(Vec3::Y) * 175.0, life, 0.8, if red { [1.0, 0.30, 0.08] } else { [0.30, 1.0, 0.24] });
            if beat(t) % 3 == 0 {
                ord.flash(gun, 11.0, 0.55);
            }
            self.noises.push((Sfx::M249, gun));
        }
        for (k, tank) in self.tanks.iter_mut().enumerate() {
            tank.recoil = (tank.recoil - (t - before) * 9.0).max(0.0);
            let (at, rot, _) = armor(t, k);
            let foe = on_ground(Vec2::new([-20.0, 20.0][k], -89.0)) + Vec3::Y * 0.9;
            let to = foe - at;
            let hull = (rot * Vec3::Z).x.atan2((rot * Vec3::Z).z);
            let want = if t > ROLL_OUT + 1.5 { wrap(to.x.atan2(to.z) - hull) } else { 0.0 };
            tank.turret += wrap(want - tank.turret) * (1.0 - (-2.5 * (t - before)).exp());
            let salvo = t > 104.8 && (t * 0.62 + k as f32 * 0.4).fract() < 0.45;
            if salvo && (before * 5.5) as u32 != (t * 5.5) as u32 {
                let (muzzle, dir) = Self::gun(at, rot, tank);
                tank.recoil = 1.0;
                ord.shell(muzzle, dir * 170.0, 0.45, 0.8, [1.0, 0.50, 0.14]);
                ord.flash(muzzle, 14.0, 0.8);
                effects.spawn_muzzle_flash(muzzle, Vec2::new(dir.x, dir.z));
                effects.spawn_smoke(muzzle, 0.35);
                self.noises.push((Sfx::M249, muzzle));
                if (t * 5.5) as u32 % 3 == 0 {
                    let hit = foe + Vec3::new(rng.gen_range(-4.0..4.0), 0.0, rng.gen_range(-1.0..4.0));
                    ord.explosion(on_ground(Vec2::new(hit.x, hit.z)), 0.45);
                }
            }
        }
    }

    /// Countermeasures, the missile that they fool, and the flares over the beach.
    fn decoys(&mut self, before: f32, ord: &mut Ordnance) {
        let t = self.t;
        // One pair every `step` seconds while `on`
        let beat = |step: f32| (before / step) as u32 != (t / step) as u32;
        for k in 0..3 {
            let on = match k {
                1 => (41.6..45.4).contains(&t),
                0 => (30.6..32.2).contains(&t) || (33.6..34.8).contains(&t) || (52.6..55.0).contains(&t),
                _ => (36.4..38.0).contains(&t) || (54.2..56.4).contains(&t),
            };
            if on && beat(if k == 1 { 0.13 } else { 0.17 }) {
                if let Some(j) = jet(t, k) {
                    let vel = jet(t + 0.02, k).map_or(Vec3::ZERO, |n| (n.pos - j.pos) / 0.02);
                    ord.countermeasures(j.pos, j.rot, vel);
                    self.noises.push((Sfx::Dash, j.pos));
                }
            }
            // The tiltrotors too, on their way in
            if (69.4..73.4).contains(&t) && beat(0.21) {
                if let Some((p, r, _)) = osprey(t, k) {
                    ord.countermeasures(p, r, Vec3::new(0.0, 0.0, 30.0));
                }
            }
        }
        if (DROP + 7.5..DROP + 17.0).contains(&t) && beat(0.26) {
            for (p, r) in (0..DROP_LANES.len()).filter_map(|k| dropper(t, k)) {
                ord.countermeasures(p, r, Vec3::X * DROP_SPEED);
            }
        }
        let (launch, _, end) = HUNT;
        if before < launch && t >= launch {
            let at = on_ground(SHOOTER) + Vec3::Y * 1.7;
            let away = -(weave(t, 1).pos - at).normalize_or(Vec3::Z);
            for k in 0..7 {
                ord.smoke(at + away * k as f32 * 0.5, away * 9.0, 0.8, 2.4, 0.72);
            }
            ord.flash(at, 22.0, 1.0);
            self.noises.push((Sfx::Boom, at));
        }
        if let Some(p) = hunter(t).filter(|_| beat(0.03)) {
            ord.smoke(p, Vec3::ZERO, 0.55, 2.6, 0.80);
        }
        if before < end && t >= end {
            if let Some(p) = hunter(end - 0.001) {
                ord.explosion(p, 1.3);
            }
        }
        for (c, at, _, _) in STARS {
            if before < at && t >= at {
                let from = craft(t, c).0 + Vec3::new(0.0, 5.0, 4.0);
                ord.flash(from, 20.0, 1.0);
                ord.smoke(from, Vec3::Y * 6.0, 0.9, 1.8, 0.7);
                self.noises.push((Sfx::Dash, from));
            }
        }
        for (p, _) in (0..STARS.len()).filter_map(|k| star(t, k)).filter(|_| beat(0.09)) {
            ord.smoke(p, Vec3::Y * 0.8, 0.45, 2.2, 0.66);
        }
    }

    /// The view is the camera of the gunship.
    pub fn thermal(&self) -> bool {
        self.active && (GUNSHIP..GOGGLES).contains(&self.t)
    }

    /// What the current shot is seen through.
    pub fn view(&self) -> View {
        match self.t {
            _ if !self.active => View::Eye,
            t if (GUNSHIP..GOGGLES).contains(&t) || (SCOPE..LAST).contains(&t) => View::Thermal,
            t if (GOGGLES..SCOPE).contains(&t) => View::NightVision,
            _ => View::Eye,
        }
    }

    /// Bursts of the marine whose eyes we see through.
    fn first_person(&mut self, before: f32, effects: &mut Effects, ord: &mut Ordnance) {
        const RATE: f32 = 12.0;
        let t = self.t;
        let Some(e) = eyes(t).filter(|e| e.firing && (before * RATE) as u32 != (t * RATE) as u32) else { return };
        let mut rng = rand::thread_rng();
        let right = e.dir.cross(Vec3::Y).normalize_or(Vec3::X);
        let muzzle = e.eye + e.dir * 1.05 + right * 0.07 - Vec3::Y * 0.10;
        let miss = Vec3::new(rng.gen_range(-0.02..0.02), rng.gen_range(-0.012..0.022), rng.gen_range(-0.02..0.02));
        effects.spawn_tracer(muzzle, e.eye + (e.dir + miss) * 46.0, false);
        ord.flash(muzzle + e.dir * 0.6, 9.0, 0.35);
        self.noises.push((Sfx::Rifle, muzzle));
    }

    /// Weapon and arms of that marine, with the infrared pointer that only his goggles show.
    fn render_first_person(&self, renderer: &mut Renderer) {
        let t = self.t;
        let Some(e) = eyes(t).filter(|_| self.active) else { return };
        let right = e.dir.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = right.cross(e.dir);
        let view = Mat4::from_cols((-right).extend(0.0), up.extend(0.0), e.dir.extend(0.0), e.eye.extend(1.0));
        let kick = if e.firing { 1.0 - (t * 12.0).fract() } else { 0.0 };
        let sway = Vec3::new(0.007 * (t * 4.5).sin(), -0.008 * (t * 9.0).sin().abs(), 0.0) * e.stride;
        let local = Mat4::from_translation(Vec3::new(-0.085, -0.165, 0.33 - 0.035 * kick) + sway) * Mat4::from_rotation_x(-0.030 * kick);
        soldier::submit_viewmodel(renderer, view, local, WeaponKind::AssaultRifle, 0.0, Outfit::Marine, [0.72, 0.92, 1.18, 1.0]);
        if self.view() == View::NightVision {
            let from = e.eye + e.dir * 0.9 + right * 0.085 - up * 0.10;
            let to = e.eye + e.dir * 42.0;
            let d = to - from;
            let m = Mat4::from_scale_rotation_translation(Vec3::new(0.13, 0.13, d.length() / 1.8), Quat::from_rotation_arc(Vec3::Z, d.normalize()), (from + to) * 0.5);
            renderer.submit_uncullable(MeshId::Tracer, InstanceRaw::new(m, [0.5, 1.0, 0.6, 1.3]));
        }
    }

    /// Overlay of the goggles, the sight or the gunship. False when the view is a normal one.
    pub fn optics_hud(&self, renderer: &mut Renderer, aspect: f32) -> bool {
        if self.thermal() {
            self.gunship_hud(renderer, aspect);
            return true;
        }
        let night = match self.view() {
            View::Eye => return false,
            v => v == View::NightVision,
        };
        let black = [0.0, 0.0, 0.0, 1.0];
        // Round tube, cut out in strips
        const STRIPS: usize = 200;
        for k in 0..STRIPS {
            let y = (k as f32 + 0.5) / STRIPS as f32;
            let half = (0.53f32 * 0.53 - (y - 0.5) * (y - 0.5)).max(0.0).sqrt() / aspect * if night { 1.32 } else { 1.12 };
            let edge = (0.5 - half).max(0.0);
            let h = 1.0 / STRIPS as f32 + 0.0002;
            for x in [0.0, 1.0 - edge] {
                renderer.submit_hud_rect(x, k as f32 / STRIPS as f32, edge, h, black);
            }
            // Softer rim
            for (n, a) in [(1.0f32, 0.55), (2.0, 0.28)] {
                let w = 0.007;
                renderer.submit_hud_rect(edge + (n - 1.0) * w, k as f32 / STRIPS as f32, w, h, [0.0, 0.0, 0.0, a]);
                renderer.submit_hud_rect(1.0 - edge - n * w, k as f32 / STRIPS as f32, w, h, [0.0, 0.0, 0.0, a]);
            }
        }
        let ink = if night { [0.55, 1.0, 0.62, 0.9] } else { [0.95, 0.95, 0.95, 0.9] };
        if !night {
            let (px, py) = (0.0016, 0.0016 * aspect);
            let mut bar = |x: f32, y: f32, w: f32, h: f32| renderer.submit_hud_rect(x - w * 0.5, y - h * 0.5, w, h, [0.05, 0.05, 0.05, 0.95]);
            for d in [-1.0f32, 1.0] {
                bar(0.5 + d * 0.075, 0.5, 0.11, py);
                bar(0.5, 0.5 + d * 0.075 * aspect, px, 0.11 * aspect);
            }
            bar(0.5, 0.5, px * 2.0, py * 2.0);
        }
        draw_text_centered(renderer, if night { "VISION NOCTURNA" } else { "MIRA TERMICA" }, 0.5, 0.895, 0.0095, 0.024, ink);
        draw_text_centered(renderer, "SPACE / ENTER: SKIP", 0.5, 0.045, 0.0062, 0.0155, [ink[0], ink[1], ink[2], 0.6]);
        let start = if night { GOGGLES } else { SCOPE };
        let blink = 1.0 - ((self.t - start).min(start + 10.0 - self.t) / 0.20).clamp(0.0, 1.0);
        renderer.submit_hud_rect(0.0, 0.0, 1.0, 1.0, [0.0, 0.0, 0.0, blink]);
        true
    }

    fn gunship_rounds(&mut self, before: f32, ord: &mut Ordnance) {
        let t = self.t;
        for (at, p, size) in gunship_fire() {
            let ground = on_ground(p);
            if before < at - ROUND_TIME && t >= at - ROUND_TIME {
                // Out of the side of the aircraft, under the camera
                let from = gunship(t).0 + Vec3::new(3.0, -9.0, 2.0);
                let vel = (ground - from) / ROUND_TIME + Vec3::Y * 4.9 * ROUND_TIME;
                ord.shell(from, vel, ROUND_TIME, 1.0 + size, [1.0, 0.92, 0.80]);
                self.noises.push((if size > 0.5 { Sfx::Boom } else { Sfx::M249 }, from));
            }
            if before < at && t >= at {
                ord.explosion(ground, size);
            }
        }
    }

    /// Reticle and readings of the gunship.
    fn gunship_hud(&self, renderer: &mut Renderer, aspect: f32) {
        use std::fmt::Write;
        let s = self.t - GUNSHIP;
        let ink = [0.92, 0.94, 0.92, 0.85];
        let mut bar = |x: f32, y: f32, w: f32, h: f32| renderer.submit_hud_rect(x - w * 0.5, y - h * 0.5, w, h, ink);
        let (px, py) = (0.0016, 0.0016 * aspect);
        for d in [-1.0f32, 1.0] {
            // Cross with an open center, and the corners of the frame
            bar(0.5 + d * 0.085, 0.5, 0.11, py);
            bar(0.5, 0.5 + d * 0.085 * aspect, px, 0.11 * aspect);
            for k in 1..4 {
                bar(0.5 + d * (0.03 + 0.03 * k as f32), 0.5, px, 0.012 * aspect);
            }
            for e in [-1.0f32, 1.0] {
                bar(0.5 + d * 0.26, 0.5 + e * 0.36, px, 0.07);
                bar(0.5 + d * (0.26 - 0.02), 0.5 + e * (0.36 + 0.035), 0.04, py);
            }
        }
        let gun = if s < 6.4 { "25MM" } else if s < 10.6 { "40MM" } else { "105MM" };
        let mut text = toaster_engine::font::StackText::<64>::new();
        let (eye, look) = gunship(self.t);
        let _ = write!(text, "RNG {:.0} M   ALT 7800 FT   {:.1}X", eye.distance(look) * 7.4, 45.0 / gunship_lens(self.t).to_degrees());
        draw_text_centered(renderer, "AC-130  -  CAMARA TERMICA  -  BLANCO CALIENTE", 0.5, 0.055, 0.0085, 0.021, ink);
        draw_text_centered(renderer, text.as_str(), 0.5, 0.925, 0.0080, 0.020, ink);
        draw_text_centered(renderer, gun, 0.80, 0.845, 0.0130, 0.032, ink);
        let firing = gunship_fire().any(|(at, _, _)| (at - ROUND_TIME..at - ROUND_TIME + 0.25).contains(&self.t));
        draw_text_centered(renderer, if firing { "FUEGO" } else { "ARMADO" }, 0.80, 0.885, 0.0085, 0.021, ink);
        draw_text_centered(renderer, "SPACE / ENTER: SKIP", 0.5, 0.965, 0.0060, 0.015, [0.8, 0.8, 0.8, 0.6]);
        // Cuts to and from the camera are a blink of static
        let blink = 1.0 - (s.min(GOGGLES - self.t) / 0.22).clamp(0.0, 1.0);
        renderer.submit_hud_rect(0.0, 0.0, 1.0, 1.0, [0.75, 0.75, 0.75, blink]);
    }

    /// Mortars and near misses, by time.
    fn shells(&mut self, before: f32, ord: &mut Ordnance) {
        const WATER: [(f32, f32, f32); 9] = [(88.6, -12.0, -395.0), (89.8, -52.0, -330.0), (90.6, 14.0, -345.0), (91.9, -14.0, -290.0), (92.7, 56.0, -270.0), (93.5, -56.0, -245.0), (95.0, 4.0, -205.0), (96.0, -58.0, -188.0), (97.2, 10.0, -178.0)];
        const LAND: [(f32, f32, f32, f32); 40] = [
            (83.2, -22.0, 27.0, 0.7), (84.6, 18.0, 30.0, 0.8), (86.0, -3.0, 30.0, 0.7), (98.0, -6.0, -128.0, 0.8), (99.0, -8.0, -138.0, 0.9), (100.6, 2.0, -118.0, 0.8), (102.0, -12.0, -124.0, 0.9), (103.6, 8.0, -128.0, 0.9),
            (105.0, -70.0, -96.0, 0.9), (106.8, -9.0, -118.0, 0.9), (108.2, -64.0, -100.0, 1.0), (109.4, -26.0, -98.0, 0.8), (110.6, 12.0, -112.0, 0.9), (112.6, 56.0, -96.0, 0.9), (113.8, 18.0, -96.0, 0.8), (115.0, -44.0, -82.0, 1.0), (151.8, 47.0, -82.0, 1.0), (153.0, -12.0, -70.0, 1.2),
            (154.0, 34.0, 34.0, 2.2), (156.2, -40.0, -64.0, 1.6), (157.6, 20.0, -74.0, 1.5), (160.0, -10.0, -84.0, 1.3), (162.2, 44.0, -70.0, 1.6), (164.6, -34.0, -80.0, 1.6), (165.8, 26.0, -88.0, 1.4),
            (167.0, -62.0, -72.0, 1.7), (168.4, 6.0, -70.0, 1.9), (169.9, 52.0, -84.0, 1.5), (171.2, -20.0, -66.0, 1.8), (173.0, 32.0, -62.0, 2.0), (174.6, -46.0, -62.0, 1.8), (176.2, 12.0, -58.0, 1.9), (178.0, -28.0, 36.0, 2.8), (179.6, 24.0, -64.0, 2.0),
            (132.6, -36.0, -70.0, 1.3), (136.0, 14.0, -68.0, 1.4), (138.6, -24.0, -64.0, 1.6), (143.0, 44.0, -66.0, 1.4), (146.4, 4.0, -64.0, 1.7), (149.2, 40.0, -60.0, 1.6),
        ];
        let now = |at: f32| before < at && self.t >= at;
        for (at, x, z) in WATER {
            if now(at) {
                ord.splash(Vec3::new(x, 0.0, z), 2.0);
                self.noises.push((Sfx::Boom, Vec3::new(x, 0.0, z)));
            }
        }
        for (at, x, z, size) in LAND {
            if now(at) {
                ord.explosion(on_ground(Vec2::new(x, z)), size * 1.35);
            }
        }
    }

    /// Mouth and direction of the cannon of a vehicle.
    fn gun(at: Vec3, rot: Quat, tank: &Tank) -> (Vec3, Vec3) {
        let aim = rot * Quat::from_rotation_y(tank.turret) * Quat::from_rotation_x(-tank.pitch);
        (at + rot * TURRET + aim * GUN, aim * Vec3::Z)
    }

    /// After the sequence, the vehicles shoot at the hostiles they see.
    pub fn support(&mut self, dt: f32, zombies: &ZombieManager, world: &World, shots: &mut Vec<AllyShot>) {
        if !self.landed || self.active {
            return;
        }
        let mut rng = rand::thread_rng();
        for (k, tank) in self.tanks.iter_mut().enumerate() {
            let (at, rot, _) = armor(GONE, k);
            tank.recoil = (tank.recoil - dt * 9.0).max(0.0);
            tank.wait -= dt;
            let ring = at + rot * TURRET + Vec3::Y * 0.38;
            let seen = zombies.find_nearest_alive(Vec2::new(at.x, at.z), ARMOR_RANGE).map(|i| zombies.aim_point(i, crate::game::ballistics::Zone::Torso) - ring);
            let hull = (rot * Vec3::Z).x.atan2((rot * Vec3::Z).z);
            let (yaw, pitch) = seen.map_or((0.0, 0.0), |d| (wrap(d.x.atan2(d.z) - hull), d.y.atan2(d.x.hypot(d.z))));
            let ease = 1.0 - (-3.0 * dt).exp();
            tank.turret += wrap(yaw - tank.turret) * ease;
            tank.pitch += (pitch - tank.pitch) * ease;
            let Some(d) = seen.filter(|_| tank.wait <= 0.0 && wrap(yaw - tank.turret).abs() < 0.05) else { continue };
            let (muzzle, dir) = Self::gun(at, rot, tank);
            if matches!(world.trace(muzzle, dir, d.length() - 4.0), Some((_, Surface::Wall))) {
                tank.wait = 0.6;
                continue;
            }
            let mut off = || rng.gen_range(-0.012..0.012);
            shots.push(AllyShot { muzzle, dir: (dir + Vec3::new(off(), off(), off())).normalize(), range: ARMOR_RANGE + 10.0, damage: 24.0, weapon: WeaponKind::M249 });
            tank.recoil = 1.0;
            tank.left = if tank.left == 0 { 5 } else { tank.left - 1 };
            tank.wait = if tank.left == 0 { rng.gen_range(1.4..2.6) } else { 0.19 };
        }
    }

    /// The craft on the beach block the way.
    pub fn push_out(&self, p: Vec2, radius: f32) -> Vec2 {
        let mut p = p;
        if !self.landed {
            return p;
        }
        for k in 0..2 {
            let (tank, rot, _) = armor(GONE, k);
            let yaw = (rot * Vec3::Z).x.atan2((rot * Vec3::Z).z);
            for (c, yaw, half) in [(craft(END, k).0, 0.0, Vec2::new(6.9, 12.2)), (tank, yaw, Vec2::new(1.5, 3.7))] {
                let d = Quat::from_rotation_y(-yaw) * Vec3::new(p.x - c.x, 0.0, p.y - c.z);
                let room = half + radius;
                let (ox, oz) = (room.x - d.x.abs(), room.y - d.z.abs());
                if ox > 0.0 && oz > 0.0 {
                    let out = if ox < oz { Vec3::new(room.x.copysign(d.x), 0.0, d.z) } else { Vec3::new(d.x, 0.0, room.y.copysign(d.z)) };
                    let w = Quat::from_rotation_y(yaw) * out;
                    p = Vec2::new(c.x + w.x, c.z + w.z);
                }
            }
        }
        p
    }

    /// Camera position and what it looks at.
    fn shot(&self) -> (Vec3, Vec3) {
        let t = self.t;
        let n = SHOTS.partition_point(|s| *s <= t) - 1;
        let (from, to) = (SHOTS[n], SHOTS.get(n + 1).copied().unwrap_or(END));
        let k = (t - from) / (to - from);
        let v = Vec3::new;
        let ship = v(CARRIER_AT.x, 0.0, CARRIER_AT.y);
        let spot = |i: usize| ship + v(SPOTS[i].x, DECK_H, SPOTS[i].y);
        let jet_at = |i: usize| jet(t, i).map_or((Vec3::ZERO, Quat::IDENTITY), |j| (j.pos, j.rot));
        let lift = |i: usize| osprey(t, i).map_or(Vec3::ZERO, |o| o.0);
        match n {
            // The carrier at sunrise, low over the waves
            0 => (ship + v(150.0 - 24.0 * k, 9.0 + 13.0 * k, 118.0 - 30.0 * k), ship + v(0.0, 17.0, 42.0)),
            // First takeoff from the side, on deck
            1 => (spot(0) + v(14.5 - 2.0 * k, 1.9, 8.5 - 2.5 * k), jet_at(0).0 + v(0.0, 1.9 - 0.4 * k, -0.6)),
            // From behind and below: nozzles, flames and the ones that follow
            2 => (spot(1) + v(-21.0, 2.4 + 5.0 * k, -25.0 + 4.0 * k), jet_at(1).0 + v(3.0, 2.0, 9.0)),
            // With the leader towards the island
            3 => {
                let (p, _) = jet_at(0);
                (p + v(21.0 - 7.0 * k, 4.0 + 2.5 * k, 20.0 - 48.0 * k), p + v(0.0, 1.0, 1.0 + 16.0 * k * k))
            }
            // Beside a twin gun
            4 => {
                let g = Flak::place(0);
                (g + v(-7.5 + 1.8 * k, 1.1 + 0.5 * k, 5.6 - 1.2 * k), g + v(1.2, 2.6 + 0.9 * k, -4.6))
            }
            // Behind a fighter, among the bursts
            5 => {
                let (p, r) = jet_at(0);
                (p + r * v(5.5, 0.0, -21.0) + v(0.0, 5.0, 0.0), p + r * v(-2.0, 0.0, 26.0) - v(0.0, 3.0, 0.0))
            }
            // Rocket truck emptying its tubes
            6 => {
                let g = Flak::place(8);
                (g + v(17.0 - 3.0 * k, 1.4 + 1.2 * k, 7.5), g + v(-1.0, 4.4 + 2.0 * k, -2.5))
            }
            // A shoulder-launched missile looks for the fighter
            7 => {
                let g = on_ground(SHOOTER);
                let d = (weave(HUNT.0, 1).pos - g).normalize_or(Vec3::Z);
                let side = d.cross(Vec3::Y).normalize_or(Vec3::X);
                let flat = v(d.x, 0.0, d.z).normalize_or(Vec3::Z);
                let up = smooth(0.42, 0.9, k);
                (g - flat * 4.4 + side * (1.7 - 0.4 * k) + v(0.0, 1.75, 0.0), g + flat * 12.0 + v(0.0, 3.4 + 4.6 * up, 0.0))
            }
            // The fighter drops countermeasures; the missile takes the bait behind it
            8 => {
                let (p, r) = jet_at(1);
                (p + r * v(-10.0 + 3.0 * k, 3.6, 19.0 + 3.0 * k), p + r * v(1.5, -1.5, -15.0))
            }
            // Missiles leave
            9 => {
                let (p, r) = jet_at(0);
                (p + r * v(13.0 - 3.0 * k, 1.6 + 1.6 * k, 14.0 - 24.0 * k), p + r * v(0.0, 0.8, 1.0 + 11.0 * k * k))
            }
            // They arrive; the fighters pass overhead
            10 => {
                let up = smooth(0.42, 0.75, k);
                (v(31.0 + 3.0 * k, 8.6 + 1.2 * k, -103.0 + 2.0 * k), v(56.0 - 34.0 * up, 11.0 + 17.0 * up, -66.0 + 12.0 * up))
            }
            11 => (v(112.0 - 14.0 * k, 34.0 + 5.0 * k, -128.0), v(-6.0, 14.0, -14.0)),
            // Tiltrotors in formation, from the side
            12 => (lift(1) + v(72.0 - 10.0 * k, 11.0 - 6.0 * k, 34.0 - 30.0 * k), lift(1) + v(6.0, 1.0, -3.0)),
            // Over the wall, seen from the yard
            13 => (v(14.0 - 3.0 * k, YARD_H + 1.7, 31.5 - 1.5 * k), lift(1).lerp(lift(0), 0.25) + v(0.0, 1.0 - 3.0 * k, 0.0)),
            // Landing and the first marines out
            14 => (v(17.5 - 2.5 * k, YARD_H + 2.2 + 0.4 * k, 20.5 - 1.5 * k), lift(1) + v(-1.5, 2.6 - 0.9 * k, 4.0 + 3.5 * k)),
            // The fight for the yard, from a flank
            15 => (v(-46.0 + 9.0 * k, YARD_H + 5.6 - 1.2 * k, 13.0 + 1.5 * k), v(2.0 + 6.0 * k, YARD_H + 1.0, 21.0)),
            // Hovercraft at full speed, side by side
            16 => {
                let c = craft(t, 0).0;
                (c + v(-31.0 + 5.0 * k, 4.4 - 1.4 * k, 16.0 - 18.0 * k), c + v(10.0, 2.0, 1.5))
            }
            // They leave the water next to the camera
            17 => {
                let c = craft(t, 0).0;
                (v(-60.0, 3.1, -139.0 + 4.0 * k), c + v(5.0, 2.0, 3.0 - 2.0 * k))
            }
            // Ramp down: vehicle and marines come out, seen from the side
            18 => (v(-53.5 + 1.5 * k, 3.7, -121.5 + 1.5 * k), v(-33.0, 2.6, -128.0 + 7.0 * k)),
            // Along the line of marines
            19 => (v(-57.0 + 9.0 * k, 3.9 + 0.3 * k, -119.5 + 1.0 * k), v(-22.0 + 6.0 * k, 3.4, -106.5)),
            // Beside the armored vehicle
            20 => {
                let a = armor(t, 1).0;
                (a + v(9.5 - 1.5 * k, 2.3 + 0.5 * k, -4.0 - 1.5 * k), a + v(-3.0, 2.1, 7.0))
            }
            // Paratroopers: the aircraft come in over the sea
            25 => {
                let p = dropper(t, 0).map_or(Vec3::ZERO, |d| d.0);
                (p + v(30.0 - 14.0 * k, 5.0 - 2.0 * k, -34.0 + 4.0 * k), p + v(1.0, 1.5, 5.0))
            }
            // Inside the cabin, towards the open ramp
            26 => {
                let (p, r) = dropper(t, 0).unwrap_or((Vec3::ZERO, Quat::IDENTITY));
                let shake = v((t * 31.0).sin(), (t * 43.0).sin(), 0.0) * 0.006;
                (p + r * (v(0.42, 2.34, 3.4 - 1.5 * k) + shake), p + r * v(-0.05, 1.45 - 0.25 * k, -8.0))
            }
            // Behind the ramp: they jump one after another and the canopies open
            27 => {
                let p = dropper(t, 0).map_or(Vec3::ZERO, |d| d.0);
                (p + v(-31.0 - 5.0 * k, 5.0 - 3.0 * k, 21.0 - 3.0 * k), p + v(-10.0 - 6.0 * k, -1.5 - 4.0 * k, -3.0))
            }
            // From the beach: the second pair flies over the camera while its men fall behind it
            28 => {
                let p = dropper(t, 2).map_or(Vec3::ZERO, |d| d.0);
                let hold = smooth(0.55, 1.0, k);
                (v(74.0 - 3.0 * k, 3.4, -140.0), v((p.x - 14.0).min(-6.0) - 14.0 * hold, p.y - 7.0 - 21.0 * hold, -106.0))
            }
            // Among the canopies
            29 => (v(-78.0 + 14.0 * k, 47.0 - 17.0 * k, -142.0 + 4.0 * k), v(-18.0, 27.0 - 11.0 * k, -96.0)),
            // The first ones touch the ground in front of the burning fort
            30 => (v(-66.0 + 10.0 * k, 5.2 + 5.0 * k, -128.0), v(-16.0, 13.0 - 1.0 * k, -84.0)),
            // Thermal camera of the gunship, circling high over the slope
            21 => gunship(t),
            // Through the eyes of a marine
            22 | 23 => eyes(t).map_or((Vec3::ZERO, Vec3::Z), |e| (e.eye, e.eye + e.dir * 10.0)),
            // The whole battle from the air
            _ => (v(-84.0 + 12.0 * k, 35.0 + 6.0 * k, -166.0 + 6.0 * k), v(4.0, 8.0, -72.0)),
        }
    }

    pub fn letterbox(&self) -> f32 {
        if self.active { (self.t / 0.6).min((END - self.t) / 0.8).clamp(0.0, 1.0) } else { 0.0 }
    }

    /// Black between chapters; the rest are straight cuts.
    pub fn fade(&self) -> f32 {
        let near = [0.0, BARRAGE, STRIKE, FORT, BEACH, DROP, END].iter().map(|c| (self.t - c).abs()).fold(f32::MAX, f32::min);
        if self.active { (1.0 - near / 0.4).clamp(0.0, 1.0) } else { 0.0 }
    }

    pub fn caption(&self) -> &'static str {
        match self.t {
            t if t < BARRAGE => "PORTAAVIONES  -  DESPEGUE VERTICAL DE LOS CAZAS",
            t if t < SHOTS[7] => "LA ISLA ABRE FUEGO ANTIAEREO",
            t if t < STRIKE => "MISIL GUIADO  -  CONTRAMEDIDAS",
            t if t < FORT => "MISILES CONTRA LAS BATERIAS",
            t if t < BEACH => "TRES V-22 DESEMBARCAN EN LA FORTALEZA",
            t if t < LAST => "AERODESLIZADORES EN LA PLAYA",
            t if t < DROP => "LA GUARNICION RESISTE",
            t if t < DROP + 23.0 => "PARACAIDISTAS SOBRE LA PLAYA",
            _ => "FORTRESS ISLAND  -  TOMAR LA ISLA",
        }
    }

    pub fn render(&self, renderer: &mut Renderer) {
        if !self.landed {
            return;
        }
        let t = self.t;
        if self.active {
            for j in (0..3).filter_map(|k| jet(t, k)) {
                draw_jet(renderer, &j);
            }
            self.render_first_person(renderer);
            let me = eyes(t);
            for a in &self.cast {
                // Friends keep out of the line of fire of the marine whose eyes we use.
                if let Some(s) = a.stance(t).filter(|s| me.as_ref().map_or(true, |e| {
                    let d = s.ground + Vec3::Y * 1.6 - e.eye;
                    a.outfit == Outfit::Garrison || d.length() > if d.normalize_or(Vec3::Y).dot(e.dir) > 0.88 { 16.0 } else { 2.6 }
                })) {
                    let moving = s.moving as i32 as f32;
                    soldier::submit_soldier(renderer, &SoldierPose {
                        ground: s.ground, yaw: s.yaw, stride: 0.9 * moving, phase: s.walked * 1.9 + a.seed * 6.0, move_angle: 0.0, lean: 0.09 * moving,
                        recoil: if s.burst { (1.0 - (t * 9.0 + a.seed * 5.0).fract() * 1.6).max(0.0) } else { 0.0 },
                        reload: 0.0, death: s.death, weapon: a.weapon, unarmed: None, seated: false, outfit: a.outfit,
                        tint: if a.outfit == Outfit::Marine { [0.72, 0.92, 1.18, 1.0] } else { [1.0; 4] },
                    });
                    // Strobes that tell friends from enemies on the thermal camera
                    if self.thermal() && a.outfit == Outfit::Marine && (t * 1.6 + a.seed).fract() < 0.22 {
                        glow(renderer, s.ground + Vec3::Y * 2.1, 0.9, [255; 3], 3.0);
                    }
                }
            }
        }
        if self.active {
            self.render_lights(renderer);
            self.render_drop(renderer);
        }
        for k in 0..3 {
            if let Some((pos, rot, tilt)) = osprey(t, k) {
                renderer.push_point_light(pos + Vec3::Y * 1.2 + rot * Vec3::Z * -7.0, 13.0, [0.9, 0.95, 1.0], if t > 74.0 && t < BEACH { 1.6 } else { 0.0 });
                draw_osprey(renderer, pos, rot, tilt, t * 24.0 + k as f32);
            }
        }
        if t < BEACH - 1.0 {
            return;
        }
        for k in 0..2 {
            let (c, rot, _) = craft(t.min(END), k);
            let model = Mat4::from_rotation_translation(rot, c);
            let plain = |m: Mat4| InstanceRaw::new(m, [1.0; 4]);
            renderer.submit(MeshId::Hovercraft, plain(model), c + Vec3::Y * 2.5, 15.0);
            let open = smooth(RAMP_OPEN - 0.9, RAMP_OPEN + 0.5, t - 0.3 * k as f32);
            let drop = ((c.y + DECK_Y - terrain_height(c.x, c.z + BOW + 5.0)) / 5.0).clamp(0.0, 0.8).asin();
            let ramp = model * Mat4::from_translation(Vec3::new(0.0, DECK_Y, BOW)) * Mat4::from_rotation_x(-1.25 + (1.25 + drop) * open);
            renderer.submit(MeshId::HoverRamp, plain(ramp), ramp.w_axis.truncate(), 6.0);
            let spin = if t < RAMP_OPEN + 3.0 { t * 31.0 } else { 0.7 };
            for f in FANS {
                let m = model * Mat4::from_translation(f) * Mat4::from_rotation_x(FRAC_PI_2) * Mat4::from_rotation_y((spin + f.x) % TAU) * Mat4::from_scale(Vec3::splat(0.49));
                renderer.submit(MeshId::LittleRotor, plain(m), m.w_axis.truncate(), 2.1);
            }
            let (at, rot, _) = armor(t, k);
            let body = Mat4::from_rotation_translation(rot, at);
            renderer.submit(MeshId::Armor, plain(body), at + Vec3::Y * 1.3, 4.4);
            let tank = &self.tanks[k];
            let turret = body * Mat4::from_translation(TURRET) * Mat4::from_rotation_y(tank.turret) * Mat4::from_rotation_x(-tank.pitch * 0.6) * Mat4::from_translation(Vec3::Z * -0.10 * tank.recoil);
            renderer.submit(MeshId::ArmorTurret, plain(turret), turret.w_axis.truncate(), 3.6);
        }
    }
}

impl Assault {
    /// Searchlights over the fort and flares that hang above the fight.
    fn render_lights(&self, renderer: &mut Renderer) {
        let t = self.t;
        // The thermal camera has no halos.
        let lens = if self.thermal() { 0.35 } else { 1.0 };
        for (k, lamp) in LAMPS.into_iter().enumerate() {
            // The front ones go out with the batteries.
            if t < 18.0 || self.thermal() || k > 1 && t > 52.0 || k == 1 && t > DROP {
                continue;
            }
            let hunted = if t < FORT { jet(t.max(BARRAGE), k % 3).map(|j| j.pos) } else { dropper(t, k % 4).map(|d| d.0) };
            let sweep = Vec3::new((t * 0.42 + k as f32 * 1.7).sin() * 95.0, 80.0, -60.0 + (t * 0.31 + k as f32).cos() * 85.0);
            let goal = hunted.map_or(sweep, |p| p.lerp(sweep, 0.35));
            let dir = (goal - lamp).normalize_or(Vec3::Y);
            glow(renderer, lamp, 3.4, [220, 232, 255], 1.6);
            let mut d = 1.0;
            while d < 175.0 {
                let r = 0.55 + d * 0.030;
                glow(renderer, lamp + dir * d, r * 1.5, [150, 178, 230], 0.115 * (1.0 - d / 175.0));
                d += r * 0.95;
            }
            renderer.push_point_light(lamp, 14.0, [0.8, 0.9, 1.0], 1.6);
        }
        for (at, power) in (0..STARS.len()).filter_map(|k| star(t, k)) {
            let power = power * (0.9 + 0.1 * (t * 27.0 + at.x).sin());
            renderer.push_point_light(at, 84.0, [1.0, 0.86, 0.62], 2.5 * power);
            glow(renderer, at, 4.5 * lens, [255, 214, 150], 1.1 * power);
            glow(renderer, at, 1.1 * lens, [255, 250, 232], 6.0 * power);
        }
        if let Some(p) = hunter(t) {
            let dir = (hunter(t + 0.02).unwrap_or(p) - hunter(t - 0.02).unwrap_or(p)).normalize_or(Vec3::Y);
            let m = Mat4::from_scale_rotation_translation(Vec3::splat(4.0), Quat::from_rotation_arc(Vec3::Z, dir), p);
            renderer.submit(MeshId::Missile, InstanceRaw::new(m, [1.0; 4]), p, 2.5);
            renderer.push_point_light(p, 20.0, [1.0, 0.70, 0.36], 2.6);
            glow(renderer, p - dir * 1.3, 1.9, [255, 190, 110], 3.0);
        }
        if (36.0..STRIKE).contains(&t) {
            // The shooter and his launcher, that follows the fighter
            let g = on_ground(SHOOTER);
            let to = weave(t.min(HUNT.0 + 0.4), 1).pos - g;
            let yaw = to.x.atan2(to.z);
            soldier::submit_soldier(renderer, &SoldierPose {
                ground: g, yaw, stride: 0.0, phase: 0.0, move_angle: 0.0, lean: -0.05, recoil: 0.0, reload: 0.0, death: 0.0, weapon: WeaponKind::AssaultRifle,
                unarmed: Some(0.75), seated: false, outfit: Outfit::Garrison, tint: [1.0; 4],
            });
            let turn = Quat::from_rotation_y(yaw);
            let aim = turn * Quat::from_rotation_x(-to.y.atan2(to.x.hypot(to.z)));
            let hold = g + turn * Vec3::new(-0.20, 1.66, 0.06);
            for (len, wide, off) in [(1.55, 0.13, 0.1), (0.26, 0.19, 0.78), (0.30, 0.17, -0.55)] {
                let m = Mat4::from_rotation_translation(aim * Quat::from_rotation_x(FRAC_PI_2), hold + aim * Vec3::Z * off) * Mat4::from_scale(Vec3::new(wide, len, wide));
                renderer.submit(MeshId::Cylinder, InstanceRaw::new(m, [0.20, 0.23, 0.13, 1.0]), hold, 1.2);
            }
        }
        // Flares: born high, they sink slowly
        for (k, born) in [70.0f32, 86.0, 129.0, 139.0, LAST, DROP + 7.0, DROP + 17.0].into_iter().enumerate() {
            let s = t - born;
            if !(0.0..17.0).contains(&s) {
                continue;
            }
            let fort = born < 80.0;
            let at = Vec3::new([6.0, -30.0, 26.0, -14.0, 38.0, -34.0, 8.0][k] + s * 0.8, 47.0 - 1.5 * s, if fort { 16.0 } else { -106.0 });
            let power = smooth(0.0, 0.6, s) * (1.0 - smooth(14.0, 17.0, s)) * (0.88 + 0.12 * (t * 23.0).sin());
            renderer.push_point_light(at, 74.0, [1.0, 0.86, 0.62], 2.1 * power);
            glow(renderer, at, 4.0 * lens, [255, 214, 150], 1.1 * power);
            glow(renderer, at, 1.0 * lens, [255, 250, 230], 5.0 * power);
        }
    }

    /// Paratroopers, their canopies and the aircraft, or its cabin when the camera is inside.
    fn render_drop(&self, renderer: &mut Renderer) {
        let t = self.t;
        if t < DROP - 1.0 {
            return;
        }
        let inside = self.inside();
        for k in 0..DROP_LANES.len() {
            let Some((p, rot)) = dropper(t, k) else { continue };
            if inside && k == 0 {
                let m = Mat4::from_rotation_translation(rot, p);
                renderer.submit(MeshId::Cabin, InstanceRaw::new(m, [1.0; 4]), p, 9.0);
                // Red until the jump, then green
                let lamp = if t < JUMP - 0.4 { [1.0, 0.10, 0.05] } else { [0.12, 1.0, 0.25] };
                renderer.push_point_light(p + rot * Vec3::new(0.0, 2.6, -3.4), 7.0, lamp, 2.6);
                renderer.push_point_light(p + rot * Vec3::new(0.0, 2.6, 1.2), 7.0, [1.0, 0.20, 0.10], 1.5);
                let at = p + rot * Vec3::new(0.95, 2.62, -6.1);
                glow(renderer, at, 0.22, lamp.map(|c| (c * 255.0) as u8), 5.0);
            } else {
                draw_osprey(renderer, p, rot, 0.45, t * 24.0 + k as f32 * 2.0);
                for (x, c) in [(7.6, [255, 40, 30]), (-7.6, [40, 255, 80])] {
                    glow(renderer, p + rot * Vec3::new(x, 3.8, 0.0), 0.9, c, 1.8);
                }
                renderer.push_point_light(p + rot * Vec3::new(0.0, 0.5, -7.0), 11.0, [1.0, 0.30, 0.16], 1.6);
            }
            for n in 0..JUMPERS {
                let Some(j) = jumper(t, k, n).filter(|j| !j.aboard || k == 0 && inside) else { continue };
                let walking = j.aboard && t > JUMP - 1.0;
                soldier::submit_soldier(renderer, &SoldierPose {
                    ground: j.pos, yaw: j.yaw, stride: if walking { 0.35 } else { 0.0 }, phase: t * 5.0 + n as f32, move_angle: 0.0, lean: if j.aboard { 0.10 } else { 0.0 },
                    recoil: 0.0, reload: 0.0, death: 0.0, weapon: WeaponKind::Smg, unarmed: if j.landed { None } else { Some(if j.aboard { 0.0 } else { 1.0 }) },
                    seated: false, outfit: Outfit::Marine, tint: [0.72, 0.92, 1.18, 1.0],
                });
                if j.canopy > 0.02 {
                    // Once down, the canopy collapses beside its owner.
                    let (up, wide, off) = if j.landed { (0.10, 1.05, Vec3::new(4.5, 0.05, 0.0)) } else { (0.55 + 0.45 * j.canopy, 0.15 + 0.85 * j.canopy, Vec3::ZERO) };
                    let tilt = Quat::from_rotation_z(0.10 * (t * 1.3 + n as f32).sin() * (!j.landed) as i32 as f32);
                    let m = Mat4::from_scale_rotation_translation(Vec3::new(wide, up, wide), tilt, j.pos + off);
                    renderer.submit(MeshId::Parachute, InstanceRaw::new(m, [1.0; 4]), j.pos + Vec3::Y * 6.5, 5.5);
                }
            }
        }
    }

    /// The camera rides in the cabin.
    fn inside(&self) -> bool {
        self.active && (DROP + 3.5..DROP + 8.6).contains(&self.t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::{set_ground_profile, GroundProfile};

    #[test]
    fn nothing_jumps_between_cuts_and_aircraft_stay_over_the_ground() {
        set_ground_profile(GroundProfile::Fortress);
        let cut = |t: f32| SHOTS.iter().any(|s| (t - s).abs() < 0.03) || (t - FORT - 2.0).abs() < 0.03 || (t - LAST + 3.0).abs() < 0.03 || (t - LAST - 11.0).abs() < 0.03;
        const DT: f32 = 0.02;
        for k in 0..3 {
            for i in 0..((GONE / DT) as i32) {
                let (t, u) = (i as f32 * DT, (i + 1) as f32 * DT);
                if let (Some(a), Some(b)) = (jet(t, k), jet(u, k)) {
                    assert!(cut(u) || a.pos.distance(b.pos) < 135.0 * DT, "jet {k} jumps at {t}: {} {}", a.pos, b.pos);
                    assert!(b.pos.y >= terrain_height(b.pos.x, b.pos.z) - 0.02, "jet {k} too low at {t}");
                }
                if let (Some(a), Some(b)) = (osprey(t, k), osprey(u, k)) {
                    assert!(a.0.distance(b.0) < 75.0 * DT, "tiltrotor {k} jumps at {t}");
                    assert!(a.1.angle_between(b.1) < 0.12, "tiltrotor {k} snaps at {t}");
                    assert!(b.0.y >= terrain_height(b.0.x, b.0.z) - 0.02);
                }
                if k < 2 && t > BEACH {
                    let (a, b) = (craft(t, k).0, craft(u, k).0);
                    assert!(a.distance(b) < 40.0 * DT, "hovercraft {k} jumps at {t}");
                    let (a, b) = (armor(t, k), armor(u, k));
                    assert!(a.0.distance(b.0) < 0.8, "vehicle {k} jumps at {t}: {} {}", a.0, b.0);
                }
            }
        }
    }

    #[test]
    fn everybody_reaches_the_fight() {
        set_ground_profile(GroundProfile::Fortress);
        let all = cast();
        for a in all.iter().filter(|a| a.outfit == Outfit::Marine) {
            let limit = if matches!(a.base, Base::Ground) { BEACH } else { 116.0 };
            let s = a.stance(limit - 0.1).expect("on scene");
            assert!(!s.moving, "still running at {limit}: {a:?}");
        }
        // Actors walk; only a cut may move them.
        for a in &all {
            let mut last: Option<Vec3> = None;
            for i in 0..7400 {
                let t = i as f32 * 0.02;
                let now = a.stance(t).map(|s| s.ground);
                if let (Some(p), Some(q)) = (last, now) {
                    assert!(p.distance(q) < 0.75, "{a:?} jumps at {t}: {p} {q}");
                }
                last = now;
            }
        }
    }

    #[test]
    fn paratroopers_leave_by_the_ramp_and_land_on_the_island() {
        set_ground_profile(GroundProfile::Fortress);
        for (k, n) in (0..DROP_LANES.len()).flat_map(|k| (0..JUMPERS).map(move |n| (k, n))) {
            let mut last: Option<Jumper> = None;
            for i in 0..((END - DROP) / 0.02) as i32 {
                let t = DROP + i as f32 * 0.02;
                let Some(j) = jumper(t, k, n) else { continue };
                if let Some(l) = last {
                    assert!(l.pos.distance(j.pos) < 0.62, "jumper {k}/{n} jumps at {t}: {} {}", l.pos, j.pos);
                }
                last = Some(j);
            }
            let end = last.expect("on scene").pos;
            assert!(terrain_height(end.x, end.z) > 0.3, "jumper {k}/{n} falls into the sea at {end}");
        }
        assert!((0..JUMPERS).filter(|&n| jumper(END - 0.5, 0, n).is_some_and(|j| j.landed)).count() >= 5);
    }

    #[test]
    fn the_guided_missile_never_reaches_the_fighter() {
        set_ground_profile(GroundProfile::Fortress);
        let mut last: Option<Vec3> = None;
        for i in 0..260 {
            let t = HUNT.0 + i as f32 * 0.02;
            let Some(p) = hunter(t) else { break };
            assert!(p.distance(weave(t, 1).pos) > 14.0, "hit at {t}");
            assert!(p.y > terrain_height(p.x, p.z));
            assert!(last.map_or(true, |l| l.distance(p) < 5.0), "jumps at {t}");
            last = Some(p);
        }
    }

    #[test]
    fn missiles_silence_their_batteries_in_time() {
        set_ground_profile(GroundProfile::Fortress);
        let (mut a, mut flak, mut ord, mut fx) = (Assault::new(), Flak::default(), Ordnance::default(), Effects::new());
        let mut camera = TacticalCamera::new(1.6);
        a.start();
        flak.reset(crate::game::ids::MapId::Fortress);
        let mut targets = Vec::new();
        let mut finished = false;
        let mut left_at_60 = 0;
        for _ in 0..((END as usize + 1) * 60) {
            targets.clear();
            a.targets(&mut targets);
            finished |= matches!(a.update(1.0 / 60.0, false, &mut camera, &mut fx, &mut ord, &mut flak), CinematicEvent::Finished);
            flak.update(1.0 / 60.0, &targets, &mut ord);
            ord.update(1.0 / 60.0);
            if a.t < 60.0 {
                left_at_60 = flak.alive();
            }
        }
        assert!(finished && camera.cinematic.is_none());
        assert_eq!(left_at_60, 9 - STRIKES.len());
    }
}
