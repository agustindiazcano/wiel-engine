//! Combat drones that hover around the player: one with a rotary gun, one with guided missiles.

use glam::{Mat4, Quat, Vec2, Vec3};
use rand::Rng;

use crate::game::models::{drones as model, terrain_height};
use toaster_engine::renderer::Renderer;
use toaster_engine::types::InstanceRaw;
use crate::game::ids::MeshId;
use crate::game::allies::AllyShot;
use crate::game::ballistics::Zone;
use crate::game::effects::Effects;
use crate::game::nav::Nav;
use crate::game::weapons::WeaponKind;
use crate::game::world::{Surface, World};
use crate::game::zombie::ZombieManager;

/// Units of each kind that can follow the player.
pub const MAX_EACH: usize = 2;
const HOVER: f32 = 2.7;
const RANGE: f32 = 27.0;
const GUN_DAMAGE: f32 = 9.0;
const GUN_ROUNDS: u32 = 9;
const MISSILE_SPEED: f32 = 21.0;
const MISSILE_LIFE: f32 = 3.0;
pub const BLAST_RADIUS: f32 = 3.8;
pub const BLAST_DAMAGE: f32 = 105.0;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DroneKind {
    Gun,
    Missile,
}

struct Drone {
    kind: DroneKind,
    pos: Vec3,
    vel: Vec3,
    yaw: f32,
    pitch: f32,
    cooldown: f32,
    burst: u32,
    flash: f32,
}

struct Missile {
    pos: Vec3,
    vel: Vec3,
    aim: Vec3,
    life: f32,
}

#[derive(Default)]
pub struct Drones {
    units: Vec<Drone>,
    missiles: Vec<Missile>,
    /// Missiles launched and places where they exploded in the last update.
    pub launched: Vec<Vec3>,
    pub blasts: Vec<Vec3>,
    time: f32,
}

impl Drones {
    pub fn reset(&mut self) {
        self.units.clear();
        self.missiles.clear();
        self.launched.clear();
        self.blasts.clear();
    }

    pub fn count(&self, kind: DroneKind) -> usize {
        self.units.iter().filter(|d| d.kind == kind).count()
    }

    pub fn positions(&self) -> impl Iterator<Item = Vec3> + '_ {
        self.units.iter().map(|d| d.pos)
    }

    pub fn spawn(&mut self, kind: DroneKind, player: Vec3) -> bool {
        if self.count(kind) >= MAX_EACH {
            return false;
        }
        self.units.push(Drone { kind, pos: player + Vec3::Y * (HOVER + 1.5), vel: Vec3::ZERO, yaw: 0.0, pitch: 0.0, cooldown: 0.8, burst: 0, flash: 0.0 });
        true
    }

    /// Follows the player at `player`, facing `yaw`. Gunfire goes to `shots`; the caller applies `blasts`.
    #[allow(clippy::too_many_arguments)]
    pub fn update(&mut self, dt: f32, player: Vec3, yaw: f32, zombies: &ZombieManager, world: &World, nav: &mut Nav, shots: &mut Vec<AllyShot>, effects: &mut Effects) {
        self.time += dt;
        self.launched.clear();
        self.blasts.clear();
        let mut rng = rand::thread_rng();
        let center = Vec2::new(player.x, player.z);
        for (i, d) in self.units.iter_mut().enumerate() {
            d.cooldown = (d.cooldown - dt).max(0.0);
            d.flash = (d.flash - dt * 14.0).max(0.0);
            // Beside the player, one per side, so they do not cover them from above.
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let angle = yaw + side * (1.75 + 0.45 * (i / 2) as f32);
            let slot = center + Vec2::new(angle.sin(), angle.cos()) * (2.6 + 0.7 * (i / 2) as f32);
            let at = Vec2::new(d.pos.x, d.pos.z);
            let goal = if nav.clear(at, slot) { slot } else { center };
            let gap = at.distance(goal);
            let flat = if gap > 0.05 { nav.steer(at, goal) * (gap * 2.6).min(13.0) } else { Vec2::ZERO };
            let bob = (self.time * 1.9 + i as f32 * 2.3).sin() * 0.10;
            let height = terrain_height(d.pos.x, d.pos.z).max(player.y) + HOVER + bob + 0.25 * i as f32;
            let want = Vec3::new(flat.x, (height - d.pos.y) * 3.0, flat.y);
            d.vel = d.vel.lerp(want, 1.0 - (-5.0 * dt).exp());
            d.pos += d.vel * dt;
            // Left far behind by a teleport or a cinematic.
            if gap > 45.0 {
                d.pos = Vec3::new(slot.x, player.y + HOVER, slot.y);
            }

            let target = zombies.find_nearest_alive(Vec2::new(d.pos.x, d.pos.z), RANGE);
            let aim = target.map(|t| zombies.aim_point(t, Zone::Torso));
            let (want_yaw, want_pitch) = match aim {
                Some(a) => {
                    let to = a - d.pos;
                    (to.x.atan2(to.z), to.y.atan2(Vec2::new(to.x, to.z).length()).clamp(-0.9, 0.4))
                }
                None => (yaw, 0.0),
            };
            let turn = (want_yaw - d.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            let blend = (9.0 * dt).min(1.0);
            d.yaw += turn * blend;
            d.pitch += (want_pitch - d.pitch) * blend;

            let Some(aim) = aim.filter(|_| d.cooldown <= 0.0 && turn.abs() < 0.2) else { continue };
            let rot = Quat::from_rotation_y(d.yaw) * Quat::from_rotation_x(-d.pitch);
            let mouth = match d.kind {
                DroneKind::Gun => model::MUZZLE,
                DroneKind::Missile => model::TUBE * Vec3::new(if d.burst % 2 == 0 { 1.0 } else { -1.0 }, 1.0, 1.0),
            };
            let muzzle = d.pos + rot * mouth;
            let to = aim - muzzle;
            let dist = to.length().max(0.01);
            let dir = to / dist;
            if matches!(world.trace(muzzle, dir, dist - 0.5), Some((_, Surface::Wall))) {
                continue;
            }
            match d.kind {
                DroneKind::Gun => {
                    if d.burst == 0 {
                        d.burst = GUN_ROUNDS;
                    }
                    d.burst -= 1;
                    d.cooldown = if d.burst == 0 { rng.gen_range(0.7..1.1) } else { 0.07 };
                    d.flash = 1.0;
                    let mut off = || (rng.gen_range(-1.0..1.0_f32) + rng.gen_range(-1.0..1.0)) * 0.020;
                    let dir = (dir + Vec3::new(off(), off(), off())).normalize();
                    shots.push(AllyShot { muzzle, dir, range: 40.0, damage: GUN_DAMAGE, weapon: WeaponKind::Smg });
                }
                DroneKind::Missile => {
                    // Too close would hit the squad's own legs in the smoke.
                    if dist < 4.5 {
                        continue;
                    }
                    d.burst = d.burst.wrapping_add(1);
                    d.cooldown = rng.gen_range(2.2..2.9);
                    self.launched.push(muzzle);
                    self.missiles.push(Missile { pos: muzzle, vel: (dir + Vec3::Y * 0.25) * 9.0, aim, life: MISSILE_LIFE });
                }
            }
        }

        let mut i = 0;
        while i < self.missiles.len() {
            let m = &mut self.missiles[i];
            // Keeps chasing whoever is closest to the place it was sent to.
            if let Some(t) = zombies.find_nearest_alive(Vec2::new(m.aim.x, m.aim.z), 5.0) {
                m.aim = zombies.aim_point(t, Zone::Torso);
            }
            let want = (m.aim - m.pos).normalize_or(Vec3::NEG_Y) * MISSILE_SPEED;
            m.vel = m.vel.lerp(want, 1.0 - (-6.0 * dt).exp());
            m.life -= dt;
            let step = m.vel.length() * dt;
            let dir = m.vel.normalize_or(Vec3::Z);
            let hit = zombies.trace(m.pos, dir, step + 0.2).map(|h| h.2).or_else(|| world.trace(m.pos, dir, step + 0.1).map(|h| h.0));
            m.pos += dir * hit.map_or(step, |t| t.min(step));
            effects.spawn_smoke(m.pos - dir * 0.3, 0.13);
            if hit.is_some() || m.life <= 0.0 || m.pos.distance(m.aim) < 0.6 {
                self.blasts.push(m.pos);
                self.missiles.swap_remove(i);
            } else {
                i += 1;
            }
        }
    }

    pub fn render(&self, r: &mut Renderer) {
        for d in &self.units {
            // Leans into its motion.
            let local = Quat::from_rotation_y(-d.yaw) * d.vel;
            let rot = Quat::from_rotation_y(d.yaw) * Quat::from_rotation_z(-local.x * 0.035) * Quat::from_rotation_x(-d.pitch * 0.7 + local.z * 0.030);
            let mesh = if d.kind == DroneKind::Gun { MeshId::DroneGun } else { MeshId::DroneMissile };
            r.submit(mesh, InstanceRaw::new(Mat4::from_rotation_translation(rot, d.pos), [1.0; 4]), d.pos, 0.85);
            if d.flash > 0.05 {
                let at = d.pos + rot * model::MUZZLE;
                let m = Mat4::from_scale_rotation_translation(Vec3::splat(0.05 + 0.10 * d.flash), Quat::from_rotation_z(d.flash * 3.0), at);
                r.submit(MeshId::Particle, InstanceRaw::new(m, [1.0, 0.85, 0.35, 2.4]), at, 0.4);
            }
        }
        for m in &self.missiles {
            let rot = Quat::from_rotation_arc(Vec3::Z, m.vel.normalize_or(Vec3::Z));
            r.submit(MeshId::Missile, InstanceRaw::new(Mat4::from_rotation_translation(rot, m.pos), [1.0; 4]), m.pos, 0.4);
            r.push_point_light(m.pos, 5.0, [1.0, 0.6, 0.25], 1.2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;

    #[test]
    fn drones_follow_shoot_and_launch() {
        let world = World::generate(MapId::EarthOutpost);
        let mut nav = Nav::new(&world);
        let mut zombies = ZombieManager::new();
        zombies.to_spawn = 0;
        zombies.lineup(Vec2::new(0.0, 6.0));
        zombies.update(0.0, Vec2::ZERO, &[], &world, &nav, &mut Vec::new());
        let mut drones = Drones::default();
        for _ in 0..MAX_EACH {
            assert!(drones.spawn(DroneKind::Gun, Vec3::ZERO) && drones.spawn(DroneKind::Missile, Vec3::ZERO));
        }
        assert!(!drones.spawn(DroneKind::Gun, Vec3::ZERO));
        let (mut shots, mut effects, mut blasts) = (Vec::new(), Effects::new(), 0);
        for _ in 0..400 {
            drones.update(0.016, Vec3::new(0.0, 0.0, 4.0), 0.0, &zombies, &world, &mut nav, &mut shots, &mut effects);
            blasts += drones.blasts.len();
        }
        assert!(shots.len() > 30 && blasts > 1, "{} shots, {blasts} blasts", shots.len());
        for p in drones.positions() {
            assert!(Vec2::new(p.x, p.z - 4.0).length() < 4.0 && p.y > 2.0, "{p}");
        }
    }
}
