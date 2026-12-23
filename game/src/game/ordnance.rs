//! Fire that crosses the sky: tracer shells, rockets, missiles, flak bursts and big smoke. It is a
//! show: nothing here hurts anybody by itself, but `bursts` tells the game where things blew up.

use glam::{Mat4, Quat, Vec3};
use rand::Rng;

use toaster_engine::renderer::Renderer;
use toaster_engine::types::{InstanceRaw, Sprite};

use crate::game::ids::MeshId;
use crate::game::models::terrain_height;

const MAX_SHELLS: usize = 900;
const MAX_ROCKETS: usize = 72;
const MAX_PUFFS: usize = 640;
const FLASHES: usize = 8;
const G: f32 = 9.8;

#[derive(Copy, Clone, Debug)]
struct Shell {
    pos: Vec3,
    vel: Vec3,
    life: f32,
    len: f32,
    thick: f32,
    color: [f32; 3],
}

#[derive(Copy, Clone, Debug, PartialEq)]
enum Guide {
    /// Falls and blows up where it lands, or in the air when its time is over.
    Free,
    Target(Vec3),
}

#[derive(Copy, Clone, Debug)]
struct Rocket {
    pos: Vec3,
    vel: Vec3,
    life: f32,
    trail: f32,
    guide: Guide,
    size: f32,
}

#[derive(Copy, Clone, Debug)]
struct Puff {
    pos: Vec3,
    vel: Vec3,
    size: f32,
    /// Growth of the radius in m/s.
    grow: f32,
    age: f32,
    life: f32,
    color: [f32; 3],
    /// Seconds it burns before it is only smoke.
    fire: f32,
    turn: f32,
    /// Opacity while it is young.
    dense: f32,
}

/// Burning decoy dropped by an aircraft.
#[derive(Copy, Clone, Debug)]
struct Decoy {
    pos: Vec3,
    vel: Vec3,
    age: f32,
    trail: f32,
}

const MAX_DECOYS: usize = 96;
const DECOY_LIFE: f32 = 3.2;

/// Something that blew up in the last update.
#[derive(Copy, Clone, Debug)]
pub struct Burst {
    pub pos: Vec3,
    /// 1 for a missile; flak in the air is smaller.
    pub size: f32,
}

pub struct Ordnance {
    shells: Vec<Shell>,
    rockets: Vec<Rocket>,
    puffs: Vec<Puff>,
    decoys: Vec<Decoy>,
    flashes: [(Vec3, f32, f32); FLASHES],
    next_flash: usize,
    pub bursts: Vec<Burst>,
}

impl Default for Ordnance {
    fn default() -> Self {
        Self {
            shells: Vec::with_capacity(MAX_SHELLS),
            rockets: Vec::with_capacity(MAX_ROCKETS),
            puffs: Vec::with_capacity(MAX_PUFFS),
            decoys: Vec::with_capacity(MAX_DECOYS),
            flashes: [(Vec3::ZERO, 0.0, 0.0); FLASHES],
            next_flash: 0,
            bursts: Vec::with_capacity(32),
        }
    }
}

impl Ordnance {
    pub fn clear(&mut self) {
        self.shells.clear();
        self.rockets.clear();
        self.puffs.clear();
        self.decoys.clear();
        self.bursts.clear();
        self.flashes = [(Vec3::ZERO, 0.0, 0.0); FLASHES];
    }

    /// Tracer that flies for `life` seconds. `size` 1 is a 23 mm shell.
    pub fn shell(&mut self, pos: Vec3, vel: Vec3, life: f32, size: f32, color: [f32; 3]) {
        if self.shells.len() < MAX_SHELLS {
            self.shells.push(Shell { pos, vel, life, len: 2.4 * size, thick: 1.5 * size, color });
        }
    }

    /// Unguided rocket: its time over, it bursts in the air.
    pub fn rocket(&mut self, pos: Vec3, vel: Vec3, life: f32) {
        self.launch(Rocket { pos, vel, life, trail: 0.0, guide: Guide::Free, size: 4.5 });
    }

    /// Missile that flies to `target`.
    pub fn missile(&mut self, pos: Vec3, vel: Vec3, target: Vec3) {
        self.launch(Rocket { pos, vel, life: 12.0, trail: 0.0, guide: Guide::Target(target), size: 6.0 });
    }

    fn launch(&mut self, r: Rocket) {
        if self.rockets.len() < MAX_ROCKETS {
            self.rockets.push(r);
        }
    }

    /// Position of the missile launched first, for the camera.
    pub fn missile_pos(&self) -> Option<Vec3> {
        self.rockets.iter().find(|r| r.guide != Guide::Free).map(|r| r.pos)
    }

    /// A pair of countermeasures from an aircraft that flies at `vel` with attitude `rot`.
    pub fn countermeasures(&mut self, pos: Vec3, rot: Quat, vel: Vec3) {
        for s in [-1.0f32, 1.0] {
            if self.decoys.len() < MAX_DECOYS {
                let out = rot * Vec3::new(s * 15.0, -11.0, -14.0);
                self.decoys.push(Decoy { pos: pos + rot * Vec3::new(s * 0.9, 0.2, -4.5), vel: vel * 0.75 + out, age: 0.0, trail: 0.0 });
            }
        }
    }

    fn puff(&mut self, p: Puff) {
        if self.puffs.len() < MAX_PUFFS {
            self.puffs.push(p);
        } else if let Some(old) = self.puffs.iter_mut().max_by(|a, b| (a.age / a.life).total_cmp(&(b.age / b.life))) {
            *old = p;
        }
    }

    pub fn smoke(&mut self, pos: Vec3, vel: Vec3, size: f32, life: f32, shade: f32) {
        let turn = rand::thread_rng().gen_range(0.0..6.28);
        self.puff(Puff { pos, vel, size, grow: size * 0.8 / life.max(0.5), age: 0.0, life, color: [shade, shade * 0.98, shade * 0.95], fire: 0.0, turn, dense: 0.62 });
    }

    /// One lick of a fire that keeps burning.
    pub fn blaze(&mut self, pos: Vec3, size: f32) {
        let mut rng = rand::thread_rng();
        let off = Vec3::new(rng.gen_range(-0.6..0.6), rng.gen_range(0.0..0.4), rng.gen_range(-0.6..0.6)) * size;
        let shade = rng.gen_range(0.04..0.09);
        self.puff(Puff { pos: pos + off, vel: Vec3::new(1.0, rng.gen_range(2.6..4.6), 0.4), size: size * rng.gen_range(0.6..1.0), grow: 0.55 * size, age: 0.0, life: rng.gen_range(2.2..3.8), color: [shade; 3], fire: rng.gen_range(0.6..1.0), turn: off.x * 9.0, dense: 0.9 });
    }

    /// Spray thrown up by a hull.
    pub fn mist(&mut self, pos: Vec3, vel: Vec3, size: f32, life: f32) {
        let turn = rand::thread_rng().gen_range(0.0..6.28);
        self.puff(Puff { pos, vel, size, grow: size * 1.3, age: 0.0, life, color: [0.86, 0.92, 0.95], fire: 0.0, turn, dense: 0.30 });
    }

    /// Black burst of an anti-aircraft shell.
    pub fn flak(&mut self, pos: Vec3) {
        let mut rng = rand::thread_rng();
        self.flash(pos, 26.0, 1.0);
        self.bursts.push(Burst { pos, size: 0.45 });
        for k in 0..4 {
            let off = Vec3::new(rng.gen_range(-1.0..1.0), rng.gen_range(-1.0..1.0), rng.gen_range(-1.0..1.0)) * 1.6;
            let shade = rng.gen_range(0.05..0.13);
            let life = rng.gen_range(2.4..4.2);
            self.puff(Puff { pos: pos + off, vel: off * 0.7 + Vec3::new(1.2, 0.2, 0.4), size: rng.gen_range(0.9..1.7), grow: 0.55, age: 0.0, life, color: [shade; 3], fire: if k == 0 { 0.16 } else { 0.07 }, turn: off.x * 3.0, dense: 0.92 });
        }
    }

    /// Fireball with a rising column of smoke.
    pub fn explosion(&mut self, pos: Vec3, size: f32) {
        let mut rng = rand::thread_rng();
        self.flash(pos + Vec3::Y * 2.0 * size, 38.0 * size.max(0.6), 1.0);
        self.bursts.push(Burst { pos, size });
        for k in 0..16 {
            let dir = Vec3::new(rng.gen_range(-1.0..1.0), rng.gen_range(0.05..1.2), rng.gen_range(-1.0..1.0));
            let column = k % 3 == 0;
            let shade = rng.gen_range(0.05..0.16);
            self.puff(Puff {
                pos: pos + dir * size * 0.9,
                vel: if column { Vec3::new(1.0, rng.gen_range(3.5..7.0), 0.4) } else { dir * rng.gen_range(3.0..8.0) * size.sqrt() },
                size: rng.gen_range(0.8..1.7) * size,
                grow: rng.gen_range(0.9..1.7) * size.sqrt(),
                age: 0.0,
                life: if column { rng.gen_range(3.0..5.5) } else { rng.gen_range(0.9..2.0) },
                color: [shade; 3],
                fire: rng.gen_range(0.18..0.55) * size.sqrt(),
                turn: rng.gen_range(0.0..6.28),
                dense: 0.95,
            });
        }
        for _ in 0..8 {
            let dir = Vec3::new(rng.gen_range(-1.0..1.0), rng.gen_range(0.5..1.6), rng.gen_range(-1.0..1.0));
            self.shell(pos + Vec3::Y * 0.4, dir * rng.gen_range(12.0..24.0), rng.gen_range(0.4..0.9), 0.35, [1.0, 0.55, 0.16]);
        }
    }

    /// Column of water.
    pub fn splash(&mut self, pos: Vec3, size: f32) {
        let mut rng = rand::thread_rng();
        for k in 0..7 {
            let up = 6.0 + k as f32 * 2.2;
            let off = Vec3::new(rng.gen_range(-0.7..0.7), 0.0, rng.gen_range(-0.7..0.7)) * size;
            self.puff(Puff { pos: pos + off, vel: Vec3::Y * up * size.sqrt() + off, size: 0.8 * size, grow: 0.8, age: 0.0, life: 1.1, color: [0.80, 0.88, 0.92], fire: 0.0, turn: k as f32, dense: 0.75 });
        }
    }

    pub fn flash(&mut self, pos: Vec3, radius: f32, strength: f32) {
        self.flashes[self.next_flash] = (pos, radius, strength);
        self.next_flash = (self.next_flash + 1) % FLASHES;
    }

    pub fn update(&mut self, dt: f32) {
        self.bursts.clear();
        for f in &mut self.flashes {
            f.2 = (f.2 - dt * 4.5).max(0.0);
        }
        self.shells.retain_mut(|s| {
            s.life -= dt;
            s.vel.y -= G * dt;
            s.pos += s.vel * dt;
            s.life > 0.0 && s.pos.y > 0.0
        });
        for i in 0..self.decoys.len() {
            let d = &mut self.decoys[i];
            d.age += dt;
            d.vel *= 1.0 - (0.85 * dt).min(1.0);
            d.vel.y -= 5.5 * dt;
            d.pos += d.vel * dt;
            d.trail -= dt;
            if d.trail <= 0.0 && d.age < DECOY_LIFE * 0.8 {
                d.trail = 0.07;
                let (pos, vel) = (d.pos, d.vel);
                self.smoke(pos, vel * 0.15, 0.55, 1.9, 0.75);
            }
        }
        self.decoys.retain(|d| d.age < DECOY_LIFE && d.pos.y > 0.0);
        let mut i = 0;
        while i < self.rockets.len() {
            let r = &mut self.rockets[i];
            r.life -= dt;
            let mut arrived = false;
            match r.guide {
                Guide::Free => r.vel.y -= G * 0.55 * dt,
                Guide::Target(goal) => {
                    let to = goal - r.pos;
                    let speed = (r.vel.length() + 95.0 * dt).min(190.0);
                    let turn = 1.0 - (-5.0 * dt).exp();
                    r.vel = r.vel.lerp(to.normalize_or(Vec3::NEG_Y) * speed, turn).normalize_or(Vec3::NEG_Y) * speed;
                    arrived = to.length() < speed * dt * 1.5 + 1.0;
                    if arrived {
                        r.pos = goal;
                    }
                }
            }
            if !arrived {
                r.pos += r.vel * dt;
            }
            r.trail -= dt;
            let (pos, back, size, guide) = (r.pos, -r.vel.normalize_or(Vec3::Z), r.size, r.guide);
            let puff = r.trail <= 0.0;
            if puff {
                r.trail = 0.035;
            }
            let floor = terrain_height(pos.x, pos.z);
            // Guided ones skim over the ground until they arrive.
            let done = arrived || r.life <= 0.0 || guide == Guide::Free && pos.y <= floor + 0.1;
            if puff && !done {
                self.smoke(pos + back * size * 0.45, back * 5.0, 0.42, 1.5, 0.72);
            }
            if !done {
                i += 1;
                continue;
            }
            self.rockets.swap_remove(i);
            match guide {
                Guide::Target(_) => self.explosion(pos, 1.5),
                Guide::Free if pos.y > floor + 0.2 => self.flak(pos),
                Guide::Free if floor <= 0.05 => self.splash(Vec3::new(pos.x, 0.0, pos.z), 1.3),
                Guide::Free => self.explosion(Vec3::new(pos.x, floor, pos.z), 0.8),
            }
        }
        self.puffs.retain_mut(|p| {
            p.age += dt;
            p.vel *= 1.0 - (1.1 * dt).min(1.0);
            p.vel.y += 0.7 * dt;
            p.pos += p.vel * dt;
            p.size += p.grow * dt;
            p.age < p.life
        });
    }

    /// `zoomed` is a long lens far away: nothing is enlarged to stay visible.
    pub fn render(&self, renderer: &mut Renderer, zoomed: bool) {
        for f in self.flashes.iter().filter(|f| f.2 > 0.0) {
            renderer.push_point_light(f.0, f.1, [1.0, 0.62, 0.28], 5.0 * f.2);
            glow(renderer, f.0, f.1 * if zoomed { 0.12 } else { 0.24 }, [255, 160, 76], 0.7 * f.2);
        }
        for (k, d) in self.decoys.iter().enumerate() {
            let power = (1.0 - d.age / DECOY_LIFE).sqrt() * (0.8 + 0.2 * (d.age * 47.0 + k as f32).sin());
            glow(renderer, d.pos, 1.8, [255, 178, 96], 0.8 * power);
            glow(renderer, d.pos, 0.50, [255, 246, 220], 5.0 * power);
            // Enough lights to follow them, without filling the budget
            if k % 6 == 0 {
                renderer.push_point_light(d.pos, 30.0, [1.0, 0.80, 0.52], 2.4 * power);
            }
        }
        for s in &self.shells {
            let rot = Quat::from_rotation_arc(Vec3::Z, s.vel.normalize_or(Vec3::Z));
            // Thicker far away, or thin tracers would flicker between pixels.
            let far = if zoomed { 0.8 } else { 1.0 + s.pos.distance(renderer.camera_pos()) * 0.012 };
            let m = Mat4::from_scale_rotation_translation(Vec3::new(s.thick * far, s.thick * far, s.len / 1.8), rot, s.pos);
            renderer.submit(MeshId::Tracer, InstanceRaw::new(m, [s.color[0], s.color[1], s.color[2], 1.7]), s.pos, s.len * 0.5 + 1.5 + far);
            if !zoomed {
                glow(renderer, s.pos, 0.17 * s.thick * far, s.color.map(|c| (c * 255.0) as u8), 0.8);
            }
        }
        for r in &self.rockets {
            let rot = Quat::from_rotation_arc(Vec3::Z, r.vel.normalize_or(Vec3::Z));
            let m = Mat4::from_scale_rotation_translation(Vec3::splat(r.size), rot, r.pos);
            renderer.submit(MeshId::Missile, InstanceRaw::new(m, [1.0; 4]), r.pos, r.size * 0.6);
            let tail = r.pos - rot * Vec3::Z * r.size * 0.62;
            let m = Mat4::from_scale_rotation_translation(Vec3::new(5.0, 5.0, r.size * 0.45), rot, tail);
            renderer.submit(MeshId::Tracer, InstanceRaw::new(m, [1.0, 0.62, 0.22, 3.4]), tail, r.size);
        }
        for p in &self.puffs {
            let k = p.age / p.life;
            let grown = 0.5 + 0.5 * (p.age / 0.12).min(1.0);
            let heat = if p.age < p.fire { 1.0 - 0.75 * p.age / p.fire } else if p.fire > 0.0 { (0.25 - (p.age - p.fire) * 0.8).max(0.0) } else { 0.0 };
            // Cools down and mixes with the air
            let color = p.color.map(|c| ((c + 0.22 * k).min(1.0) * 255.0) as u8);
            let fade = (1.0 - k) * (1.0 - k * 0.4);
            renderer.submit_sprite(Sprite {
                pos: p.pos.to_array(),
                size: p.size * grown * 1.7,
                color: [color[0], color[1], color[2], (p.dense * fade.clamp(0.0, 1.0) * 255.0) as u8],
                turn: p.turn + p.age * 0.12,
                heat,
                erosion: k * k * 0.75,
            });
        }
    }
}

/// Halo of light in the air.
pub fn glow(renderer: &mut Renderer, pos: Vec3, size: f32, color: [u8; 3], strength: f32) {
    renderer.submit_sprite(Sprite { pos: pos.to_array(), size, color: [color[0], color[1], color[2], 255], turn: 0.0, heat: -strength.max(0.001), erosion: 0.0 });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missiles_hit_their_target_and_lists_stay_bounded() {
        let mut o = Ordnance::default();
        let goal = Vec3::new(60.0, 1.0, -140.0);
        o.missile(Vec3::new(0.0, 70.0, 0.0), Vec3::new(0.0, 0.0, 80.0), goal);
        let mut hit = None;
        for _ in 0..720 {
            o.update(1.0 / 60.0);
            if let Some(b) = o.bursts.first() {
                hit = Some(b.pos);
                break;
            }
        }
        assert!(hit.is_some_and(|p| p.distance(goal) < 1.0), "{hit:?}");
        for _ in 0..400 {
            o.explosion(goal, 1.0);
            o.flak(goal);
        }
        assert!(o.puffs.len() <= MAX_PUFFS && o.shells.len() <= MAX_SHELLS);
    }
}
