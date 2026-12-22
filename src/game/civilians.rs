//! Scientists and workers of LV-2, and the containment alarm that turns their shift into a rout.

use glam::{Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use crate::engine::mesh::terrain_height;
use crate::engine::renderer::Renderer;
use crate::game::allies::make_room;
use crate::game::nav::Nav;
use crate::game::soldier::{self, Outfit, SoldierPose};
use crate::game::weapons::WeaponKind;
use crate::game::world::refinery::{HABITAT_DOORS, WAREHOUSE};
use crate::game::world::World;

const COUNT: usize = 30;
pub const RADIUS: f32 = 0.38;
const HEALTH: f32 = 45.0;
const STROLL: f32 = 1.25;
const RUN: f32 = 4.6;

#[derive(Copy, Clone, Debug, PartialEq)]
enum State {
    /// At work until the timer ends.
    Busy(f32),
    Walking(Vec2),
    /// Frozen by the sirens until the timer ends.
    Startled(f32),
    /// Running to one of the shelters.
    Fleeing(usize),
    /// Behind the door of a shelter.
    Safe,
    Dead,
}

pub struct Civilian {
    pub pos: Vec2,
    vel: Vec2,
    yaw: f32,
    phase: f32,
    /// 0 calm, 1 arms up.
    fear: f32,
    fall: f32,
    hp: f32,
    state: State,
    outfit: Outfit,
    tint: [f32; 4],
}

impl Civilian {
    /// Still out there: a target for the creatures.
    pub fn exposed(&self) -> bool {
        !matches!(self.state, State::Safe | State::Dead)
    }
}

pub struct Civilians {
    pub list: Vec<Civilian>,
    rng: StdRng,
}

impl Default for Civilians {
    fn default() -> Self {
        Self { list: Vec::with_capacity(COUNT), rng: StdRng::seed_from_u64(0x0C1) }
    }
}

impl Civilians {
    /// Spreads the shift over the warehouse.
    pub fn spawn(&mut self, nav: &Nav) {
        const OUTFITS: [Outfit; 5] = [Outfit::ScientistM, Outfit::Worker, Outfit::ScientistF, Outfit::Worker, Outfit::ScientistM];
        self.list.clear();
        while self.list.len() < COUNT {
            let pos = self.spot();
            if nav.is_blocked(pos) || self.list.iter().any(|c| c.pos.distance_squared(pos) < 1.6) {
                continue;
            }
            let k = self.list.len();
            let shade = self.rng.gen_range(0.86..1.08);
            self.list.push(Civilian {
                pos,
                vel: Vec2::ZERO,
                yaw: self.rng.gen_range(0.0..6.28),
                phase: self.rng.gen_range(0.0..6.28),
                fear: 0.0,
                fall: 0.0,
                hp: HEALTH,
                state: State::Busy(self.rng.gen_range(0.5..7.0)),
                outfit: OUTFITS[k % OUTFITS.len()],
                tint: [shade, shade, shade, 1.0],
            });
        }
    }

    fn spot(&mut self) -> Vec2 {
        WAREHOUSE + Vec2::new(self.rng.gen_range(-18.5..18.5), self.rng.gen_range(-12.5..12.5))
    }

    pub fn panic(&mut self) {
        for c in &mut self.list {
            if c.exposed() {
                c.state = State::Startled(self.rng.gen_range(0.4..7.5));
            }
        }
    }

    /// Returns true when the wound was fatal.
    pub fn hurt(&mut self, i: usize, damage: f32) -> bool {
        let c = &mut self.list[i];
        if !c.exposed() {
            return false;
        }
        c.hp -= damage;
        if c.hp <= 0.0 {
            c.state = State::Dead;
        }
        c.hp <= 0.0
    }

    /// People still exposed, in a shelter and dead.
    pub fn tally(&self) -> [u32; 3] {
        let count = |f: fn(&Civilian) -> bool| self.list.iter().filter(|c| f(c)).count() as u32;
        [count(Civilian::exposed), count(|c| c.state == State::Safe), count(|c| c.state == State::Dead)]
    }

    /// Moves everybody. Returns how many reached a shelter in this step.
    pub fn update(&mut self, dt: f32, world: &World, nav: &mut Nav, player: Vec2) -> u32 {
        let mut rescued = 0;
        for i in 0..self.list.len() {
            let mut push = Vec2::ZERO;
            let at = self.list[i].pos;
            for (j, other) in self.list.iter().enumerate() {
                let away = at - other.pos;
                let d2 = away.length_squared();
                if j != i && other.exposed() && d2 < 0.72 && d2 > 1e-6 {
                    push += away * (0.85 / d2.sqrt() - 1.0);
                }
            }
            // A stroll only goes where the way is clear, so it never needs a path of its own.
            let next = self.spot();
            let pause = self.rng.gen_range(2.5..9.0);
            let c = &mut self.list[i];
            let mut want = Vec2::ZERO;
            match c.state {
                State::Dead => {
                    c.fall = (c.fall + dt * 2.6).min(1.0);
                    continue;
                }
                State::Safe => continue,
                State::Busy(t) if t > 0.0 => {
                    c.state = State::Busy(t - dt);
                    // Look at the soldiers when they walk by
                    let to = player - c.pos;
                    if to.length_squared() < 20.0 {
                        c.yaw = turn(c.yaw, to.x.atan2(to.y), 3.0 * dt);
                    }
                }
                State::Busy(_) => {
                    if !nav.is_blocked(next) && nav.clear(c.pos, next) {
                        c.state = State::Walking(next);
                    }
                }
                State::Walking(goal) => {
                    let to = goal - c.pos;
                    want = to.normalize_or_zero() * STROLL;
                    if to.length_squared() < 0.16 || !nav.clear(c.pos, goal) {
                        c.state = State::Busy(pause);
                    }
                }
                State::Startled(t) if t > 0.0 => {
                    c.state = State::Startled(t - dt);
                    c.yaw += (t * 9.0).sin() * 2.5 * dt;
                }
                State::Startled(_) => c.state = State::Fleeing(i % HABITAT_DOORS.len()),
                State::Fleeing(k) => {
                    let door = HABITAT_DOORS[k];
                    want = nav.steer(c.pos, door) * RUN;
                    if c.pos.distance_squared(door) < 1.4 {
                        c.state = State::Safe;
                        rescued += 1;
                        continue;
                    }
                }
            }
            let scared = matches!(c.state, State::Startled(_) | State::Fleeing(_));
            c.fear += (scared as u32 as f32 - c.fear) * (5.0 * dt).min(1.0);
            c.vel += (want - c.vel) * (8.0 * dt).min(1.0);
            c.pos = world.resolve_circle(make_room(c.pos + (c.vel + push * 3.0) * dt, player), RADIUS);
            let speed = c.vel.length();
            if speed > 0.25 {
                c.yaw = turn(c.yaw, c.vel.x.atan2(c.vel.y), 9.0 * dt);
                c.phase += (2.2 + 1.7 * speed) * dt;
            }
        }
        rescued
    }

    pub fn render(&self, renderer: &mut Renderer) {
        for c in &self.list {
            if c.state == State::Safe {
                continue;
            }
            let stride = (c.vel.length() / 5.0).clamp(0.0, 1.0).sqrt();
            soldier::submit_soldier(
                renderer,
                &SoldierPose {
                    ground: Vec3::new(c.pos.x, terrain_height(c.pos.x, c.pos.y), c.pos.y),
                    yaw: c.yaw,
                    stride: if c.vel.length_squared() < 0.02 { 0.0 } else { stride },
                    phase: c.phase,
                    move_angle: 0.0,
                    lean: 0.12 * c.fear * stride,
                    recoil: 0.0,
                    reload: 0.0,
                    death: c.fall,
                    weapon: WeaponKind::Pistol,
                    unarmed: Some(c.fear),
                    seated: false,
                    outfit: c.outfit,
                    tint: c.tint,
                },
            );
        }
    }
}

fn turn(from: f32, to: f32, step: f32) -> f32 {
    let d = (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    from + d.clamp(-step.max(0.0), step.max(0.0))
}

/// Seconds of calm after the squad enters the warehouse.
const CALM: f32 = 11.0;
/// From the first siren until the containers burst.
const WARNING: f32 = 4.5;

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Stage {
    /// Nobody entered the warehouse yet.
    Approach,
    Calm(f32),
    Alarm(f32),
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Incident {
    /// Sirens go off.
    Alarm,
    /// Containers burst and the creatures come out.
    Breach,
}

/// Script of the contamination.
pub struct Outbreak {
    pub stage: Stage,
}

impl Outbreak {
    pub fn new() -> Self {
        Self { stage: Stage::Approach }
    }

    pub fn update(&mut self, dt: f32, inside: bool) -> Option<Incident> {
        match self.stage {
            Stage::Approach if inside => self.stage = Stage::Calm(0.0),
            Stage::Approach => {}
            Stage::Calm(t) if t + dt < CALM => self.stage = Stage::Calm(t + dt),
            Stage::Calm(_) => {
                self.stage = Stage::Alarm(0.0);
                return Some(Incident::Alarm);
            }
            Stage::Alarm(t) => {
                self.stage = Stage::Alarm(t + dt);
                if t < WARNING && t + dt >= WARNING {
                    return Some(Incident::Breach);
                }
            }
        }
        None
    }

    /// The sirens stay in the background once the message is clear.
    pub fn siren_gain(&self) -> f32 {
        match self.stage {
            Stage::Alarm(t) => 0.17 - 0.12 * ((t - 9.0) / 5.0).clamp(0.0, 1.0),
            _ => 0.10,
        }
    }

    /// Flashing warning: the opacity of the banner while it shows.
    pub fn banner(&self) -> Option<f32> {
        match self.stage {
            Stage::Alarm(t) if t < 9.0 => Some((0.72 + 0.28 * (t * 9.0).sin()) * (9.0 - t).min(1.0)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::types::MapId;

    #[test]
    fn nothing_happens_until_somebody_enters() {
        let mut o = Outbreak::new();
        for _ in 0..10_000 {
            assert_eq!(o.update(0.1, false), None);
        }
        let mut seen = Vec::new();
        for k in 0..400 {
            // Leaving again does not stop it
            if let Some(e) = o.update(0.1, k == 0) {
                seen.push((e, k as f32 * 0.1));
            }
        }
        assert_eq!(seen.iter().map(|s| s.0).collect::<Vec<_>>(), [Incident::Alarm, Incident::Breach]);
        assert!((seen[0].1 - CALM).abs() < 0.5 && (seen[1].1 - seen[0].1 - WARNING).abs() < 0.3);
    }

    #[test]
    fn the_shift_works_in_the_warehouse_and_flees_to_the_shelters() {
        let world = World::generate(MapId::Refinery);
        let mut nav = Nav::new(&world);
        let mut people = Civilians::default();
        people.spawn(&nav);
        assert_eq!(people.list.len(), 30);
        for _ in 0..600 {
            people.update(0.05, &world, &mut nav, Vec2::ZERO);
        }
        assert!(people.list.iter().all(|c| crate::game::world::refinery::inside(c.pos)));
        people.panic();
        let mut rescued = 0;
        for _ in 0..1400 {
            rescued += people.update(0.05, &world, &mut nav, Vec2::ZERO);
        }
        assert_eq!((rescued, people.tally()), (30, [0, 30, 0]));
    }
}
