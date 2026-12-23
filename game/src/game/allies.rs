use glam::{Mat4, Quat, Vec2, Vec3};
use rand::Rng;

use toaster_engine::camera::TacticalCamera;
use crate::game::models::terrain_height;
use toaster_engine::renderer::Renderer;
use toaster_engine::types::InstanceRaw;
use crate::game::ids::MeshId;
use crate::game::soldier::{self, Outfit, SoldierPose};
use crate::game::nav::Nav;
use crate::game::weapons::WeaponKind;
use crate::game::ballistics::Zone;
use crate::game::world::{Surface, World};
use crate::game::zombie::ZombieManager;

const ALLY_RADIUS: f32 = 0.42;
const ALLY_MAX_HP: f32 = 90.0;
const ALLY_SPAWN_OFFSET: f32 = 3.2;
const ALLY_ACQUIRE_RANGE: f32 = 26.0;
const ALLY_SHOT_RANGE: f32 = 40.0;
/// Share of the weapon's damage: a squad fires many bullets.
const ALLY_DAMAGE: f32 = 0.55;
/// Aim error in radians of the first bullet of a burst, and how much each bullet adds.
const ALLY_AIM_ERROR: f32 = 0.020;
const ALLY_CLIMB: f32 = 0.0045;
/// Wounds only close up to this share of the health, and only out of the fight: medics do the rest.
const REST_HEAL: f32 = 0.45;
const REST_HEAL_PER_SEC: f32 = 1.5;
const REST_AFTER: f32 = 6.0;
/// Seconds a soldier lies wounded before dying.
pub const BLEED_OUT: f32 = 28.0;
const CORPSE_TIME: f32 = 12.0;
const MEDIC_RANGE: f32 = 32.0;
const MEDIC_REACH: f32 = 1.7;
const MEDIC_HEAL_PER_SEC: f32 = 20.0;
/// Health at which a wounded soldier stands up again.
const REVIVE_AT: f32 = 32.0;
const ALLY_WALK_SPEED: f32 = 5.8;
const ALLY_CATCHUP_SPEED: f32 = 8.4;
const ALLY_MUZZLE_FLASH_DUR: f32 = 0.075;
const GOLDEN_ANGLE: f32 = 2.399_963_1;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Role {
    Rifleman,
    Smg,
    Gunner,
    /// Looks for the wounded and treats them; carries an SMG.
    Medic,
}

impl Role {
    pub const ALL: [Role; 4] = [Role::Rifleman, Role::Smg, Role::Gunner, Role::Medic];

    pub fn weapon(self) -> WeaponKind {
        match self {
            Role::Rifleman => WeaponKind::AssaultRifle,
            Role::Smg | Role::Medic => WeaponKind::Smg,
            Role::Gunner => WeaponKind::M249,
        }
    }

    pub fn cost(self) -> u32 {
        match self {
            Role::Rifleman => 120,
            Role::Smg => 90,
            Role::Gunner => 220,
            Role::Medic => 160,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Vital {
    Up,
    /// Wounded on the ground, with the seconds left to live.
    Down(f32),
    /// Seconds until the body is removed.
    Dead(f32),
}

/// The player, as the squad sees them.
#[derive(Copy, Clone, Debug)]
pub struct Leader {
    pub pos: Vec2,
    /// Share of the health, 0 when dead.
    pub health: f32,
}

/// Shot emitted by an allied squad soldier for the game loop to trace and resolve.
#[derive(Copy, Clone, Debug)]
pub struct AllyShot {
    pub muzzle: Vec3,
    pub dir: Vec3,
    pub range: f32,
    pub damage: f32,
    pub weapon: WeaponKind,
}

/// How a passenger travels.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Ride {
    Standing,
    Sitting,
    /// Out of sight in a closed cabin.
    Inside,
}

/// Friendly AI tactical soldier that escorts the player in formation and lays down rifle fire.
#[derive(Copy, Clone, Debug)]
pub struct Ally {
    pub pos: Vec2,
    pub yaw: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub walk_phase: f32,
    pub role: Role,
    pub weapon: WeaponKind,
    pub vital: Vital,
    /// 0 standing, 1 on the ground.
    fall: f32,
    /// Seconds since the last wound.
    unhurt: f32,
    /// Being treated or treating somebody.
    pub healing: f32,
    /// Bullets left in the current burst.
    burst: u32,
    pub fire_cooldown: f32,
    pub muzzle_timer: f32,
    pub hit_flash: f32,
    pub formation_angle: f32,
    pub selected: bool,
    pub order_pos: Option<Vec2>,
    /// Common goal of the units that got the same order: they share its path.
    order_center: Vec2,
    /// How it travels while `seat` is set.
    pub ride: Ride,
    /// Vehicle and seat where it rides. The vehicle moves it.
    pub seat: Option<(u8, u8)>,
    /// Vehicle it is walking to.
    pub boarding: Option<u8>,
    /// Where its feet are when that is not the ground.
    pub stand: Option<Vec3>,
}

impl Ally {
    #[inline]
    pub fn forward_xz(&self) -> Vec2 {
        Vec2::new(self.yaw.sin(), self.yaw.cos())
    }

    /// World position of the feet.
    pub fn feet(&self) -> Vec3 {
        self.stand.unwrap_or_else(|| Vec3::new(self.pos.x, terrain_height(self.pos.x, self.pos.y), self.pos.y))
    }

    pub fn is_up(&self) -> bool {
        self.vital == Vital::Up
    }

    fn new(role: Role, pos: Vec2, yaw: f32, angle: f32) -> Self {
        let max_hp = if role == Role::Gunner { ALLY_MAX_HP * 1.3 } else { ALLY_MAX_HP };
        Self {
            pos,
            yaw,
            hp: max_hp,
            max_hp,
            walk_phase: angle,
            role,
            weapon: role.weapon(),
            vital: Vital::Up,
            fall: 0.0,
            unhurt: REST_AFTER,
            healing: 0.0,
            burst: 0,
            fire_cooldown: 0.2 + 0.1 * angle.sin().abs(),
            muzzle_timer: 0.0,
            hit_flash: 0.0,
            formation_angle: angle,
            selected: false,
            order_pos: None,
            order_center: pos,
            ride: Ride::Standing,
            seat: None,
            boarding: None,
            stand: None,
        }
    }

    pub fn order(&mut self, goal: Vec2, center: Vec2) {
        self.order_pos = Some(goal);
        self.order_center = center;
    }
}

/// Nobody walks through the player: in first person that is through the camera.
pub fn make_room(p: Vec2, player: Vec2) -> Vec2 {
    const ROOM: f32 = 1.0;
    let away = p - player;
    if away.length_squared() < ROOM * ROOM {
        player + away.normalize_or(Vec2::X) * ROOM
    } else {
        p
    }
}

/// Manages the player's allied tactical squad with zero per-frame heap allocations.
pub struct AllyManager {
    pub allies: Vec<Ally>,
    velocities: Vec<Vec2>,
    sep_buf: Vec<Vec2>,
    spawn_counter: u32,
}

impl Default for AllyManager {
    fn default() -> Self {
        Self::new()
    }
}

impl AllyManager {
    pub fn new() -> Self {
        Self {
            allies: Vec::with_capacity(16),
            velocities: Vec::with_capacity(16),
            sep_buf: Vec::with_capacity(16),
            spawn_counter: 0,
        }
    }

    pub fn reset(&mut self) {
        self.allies.clear();
        self.velocities.clear();
        self.sep_buf.clear();
        self.spawn_counter = 0;
    }

    #[inline]
    pub fn count(&self) -> u32 {
        self.allies.iter().filter(|a| !matches!(a.vital, Vital::Dead(_))).count() as u32
    }

    /// Spawns a friendly tactical soldier at a safe staggered offset around `player_pos`.
    pub fn spawn_near(&mut self, role: Role, player_pos: Vec2, world: &World) {
        let angle = 0.45 + self.spawn_counter as f32 * GOLDEN_ANGLE;
        self.spawn_counter = self.spawn_counter.wrapping_add(1);

        let raw_pos = player_pos + Vec2::new(angle.cos(), angle.sin()) * ALLY_SPAWN_OFFSET;
        let pos = world.resolve_circle(raw_pos, ALLY_RADIUS);
        let away = (pos - player_pos).normalize_or(Vec2::new(angle.cos(), angle.sin()));

        self.allies.push(Ally::new(role, pos, away.x.atan2(away.y), angle));
        self.velocities.push(Vec2::ZERO);
    }

    /// Spawns a platoon of ten in two ranks per side in front of `origin`.
    pub fn spawn_platoon(&mut self, origin: Vec2) {
        for k in 0..10 {
            let side = if k % 2 == 0 { -1.0 } else { 1.0 };
            self.enlist(k, origin + Vec2::new(side * (1.5 + 1.3 * (k / 4) as f32), 2.0 + 1.5 * (k % 4 / 2) as f32), 0.0);
        }
    }

    /// Adds number `k` of a platoon, with the role that number has.
    pub fn enlist(&mut self, k: usize, pos: Vec2, yaw: f32) {
        use Role::*;
        const ROLES: [Role; 10] = [Gunner, Rifleman, Smg, Rifleman, Medic, Smg, Rifleman, Gunner, Smg, Rifleman];
        let angle = 0.45 + self.spawn_counter as f32 * GOLDEN_ANGLE;
        self.spawn_counter = self.spawn_counter.wrapping_add(1);
        self.allies.push(Ally::new(ROLES[k % ROLES.len()], pos, yaw, angle));
        self.velocities.push(Vec2::ZERO);
    }

    /// Spawns a 4-soldier Colonial Marine squad in a crisp tactical arc in front of the Dropship ramp.
    pub fn spawn_marine_squad(&mut self, origin: Vec2, world: &World) {
        const ARC_OFFSETS: [Vec2; 4] = [
            Vec2::new(-2.4, 2.2),
            Vec2::new(-0.85, 3.1),
            Vec2::new(0.85, 3.1),
            Vec2::new(2.4, 2.2),
        ];

        const ROLES: [Role; 4] = [Role::Gunner, Role::Rifleman, Role::Smg, Role::Medic];
        for (role, offset) in ROLES.into_iter().zip(&ARC_OFFSETS) {
            let pos = world.resolve_circle(origin + *offset, ALLY_RADIUS);
            let facing = offset.normalize_or(Vec2::Y);
            let angle = 0.45 + self.spawn_counter as f32 * GOLDEN_ANGLE;
            self.spawn_counter = self.spawn_counter.wrapping_add(1);

            self.allies.push(Ally::new(role, pos, facing.x.atan2(facing.y), angle));
            self.velocities.push(Vec2::ZERO);
        }
    }

    #[inline]
    pub fn selected_count(&self) -> u32 {
        let mut c = 0u32;
        for ally in &self.allies {
            if ally.selected {
                c += 1;
            }
        }
        c
    }

    pub fn select_all(&mut self) {
        for ally in &mut self.allies {
            ally.selected = ally.is_up() && ally.seat.is_none();
        }
    }

    pub fn deselect_all(&mut self) {
        for ally in &mut self.allies {
            ally.selected = false;
        }
    }

    /// Selects the closest ally within `radius` meters of `world_xz`.
    /// Returns `true` if at least one ally was selected.
    pub fn select_near_world(&mut self, world_xz: Vec2, radius: f32, additive: bool) -> bool {
        let r2 = radius * radius;
        let mut best_idx: Option<usize> = None;
        let mut best_d2 = r2;

        for (i, ally) in self.allies.iter().enumerate() {
            let d2 = (ally.pos - world_xz).length_squared();
            if d2 <= best_d2 && ally.is_up() && ally.seat.is_none() {
                best_d2 = d2;
                best_idx = Some(i);
            }
        }

        if let Some(idx) = best_idx {
            if !additive {
                self.deselect_all();
            }
            self.allies[idx].selected = true;
            true
        } else {
            false
        }
    }

    /// Box-selects all allies whose torso projects inside the normalized `0..1` screen rectangle.
    /// Returns the number of allies newly inside the rectangle.
    pub fn select_in_screen_rect(
        &mut self,
        min01: Vec2,
        max01: Vec2,
        camera: &TacticalCamera,
        additive: bool,
    ) -> u32 {
        let lo = Vec2::new(min01.x.min(max01.x), min01.y.min(max01.y));
        let hi = Vec2::new(min01.x.max(max01.x), min01.y.max(max01.y));

        if !additive {
            self.deselect_all();
        }

        let mut count = 0u32;
        for ally in self.allies.iter_mut().filter(|a| a.is_up() && a.seat.is_none()) {
            let torso = ally.feet() + Vec3::Y * 0.9;
            if let Some(uv) = camera.world_to_screen01(torso) {
                if uv.x >= lo.x && uv.x <= hi.x && uv.y >= lo.y && uv.y <= hi.y {
                    ally.selected = true;
                    count += 1;
                }
            }
        }
        count
    }

    /// Issues an RTS move-and-hold order to all selected allies with neat formation offsets.
    pub fn command_move_selected(&mut self, target_xz: Vec2) {
        let sel_count = self.selected_count() as usize;
        if sel_count == 0 {
            return;
        }
        let cols = (sel_count as f32).sqrt().ceil().max(1.0) as usize;
        let rows = (sel_count + cols - 1) / cols;
        let spacing = 1.75_f32;

        let mut k = 0usize;
        for ally in &mut self.allies {
            if !ally.selected {
                continue;
            }
            let offset = if sel_count == 1 {
                Vec2::ZERO
            } else {
                let col = k % cols;
                let row = k / cols;
                let ox = (col as f32 - (cols.saturating_sub(1) as f32) * 0.5) * spacing;
                let oz = (row as f32 - (rows.saturating_sub(1) as f32) * 0.5) * spacing;
                Vec2::new(ox, oz)
            };
            ally.order(target_xz + offset, target_xz);
            k += 1;
        }
    }

    /// Selected allies stay where they are.
    pub fn command_hold_selected(&mut self) {
        for ally in self.allies.iter_mut().filter(|a| a.selected) {
            let at = ally.pos;
            ally.order(at, at);
        }
    }

    /// Clears hold orders for all selected allies so they resume escorting the player.
    pub fn command_follow_selected(&mut self) {
        for ally in &mut self.allies {
            if ally.selected {
                ally.order_pos = None;
            }
        }
    }

    /// Damages unit `i`. Returns true when it falls wounded.
    pub fn hurt(&mut self, i: usize, damage: f32) -> bool {
        let a = &mut self.allies[i];
        if !a.is_up() {
            return false;
        }
        a.hp = (a.hp - damage).max(0.0);
        a.hit_flash = 1.0;
        a.unhurt = 0.0;
        if a.hp > 0.0 {
            return false;
        }
        a.vital = Vital::Down(BLEED_OUT);
        a.selected = false;
        a.burst = 0;
        true
    }

    /// Who medic `m` should treat: the wounded on the ground first, then the most hurt.
    /// `None` inside the option means the player.
    fn patient(&self, m: usize, leader: Leader) -> Option<Option<usize>> {
        let medic = &self.allies[m];
        // An ordered medic holds the position and only treats who is close.
        let range = if medic.order_pos.is_some() { MEDIC_RANGE * 0.3 } else { MEDIC_RANGE };
        let mut best: Option<(f32, Option<usize>)> = None;
        let mut consider = |score: f32, who| {
            if best.map_or(true, |b| score < b.0) {
                best = Some((score, who));
            }
        };
        for (i, a) in self.allies.iter().enumerate() {
            let d = a.pos.distance(medic.pos);
            let health = a.hp / a.max_hp;
            // Another medic closer to the patient takes care of it.
            let taken = self.allies.iter().enumerate().any(|(k, o)| k != m && k != i && o.role == Role::Medic && o.is_up() && o.healing > 0.0 && o.pos.distance(a.pos) < d.min(MEDIC_REACH + 0.3));
            if i == m || d > range || taken {
                continue;
            }
            match a.vital {
                Vital::Down(_) => consider(d * 0.02, Some(i)),
                Vital::Up if health < 0.8 => consider(1.0 + health + d * 0.02, Some(i)),
                _ => {}
            }
        }
        let d = leader.pos.distance(medic.pos);
        if leader.health > 0.0 && leader.health < 0.75 && d < range {
            consider(0.8 + leader.health + d * 0.02, None);
        }
        best.map(|b| b.1)
    }

    /// Updates squad formation movement, separation, zombie target acquisition, LOS checks and
    /// medical care, and fills `out_shots` with newly fired shots. Returns the healing given to
    /// the player.
    pub fn update(
        &mut self,
        dt: f32,
        leader: Leader,
        world: &World,
        zombies: &ZombieManager,
        nav: &mut Nav,
        out_shots: &mut Vec<AllyShot>,
    ) -> f32 {
        out_shots.clear();
        let player_pos = leader.pos;
        let mut healed = 0.0;
        let mut i = 0;
        while i < self.allies.len() {
            if matches!(self.allies[i].vital, Vital::Dead(t) if t <= 0.0) {
                self.allies.swap_remove(i);
                self.velocities.swap_remove(i);
            } else {
                i += 1;
            }
        }

        let len = self.allies.len();
        if len == 0 {
            self.velocities.clear();
            self.sep_buf.clear();
            return 0.0;
        }

        // Keep parallel scratch buffers aligned with `self.allies` (no alloc in steady state).
        if self.velocities.len() != len {
            self.velocities.resize(len, Vec2::ZERO);
        }
        self.sep_buf.clear();
        self.sep_buf.resize(len, Vec2::ZERO);

        // Compute soft ally-ally and ally-player separation forces.
        let min_ally_dist = 1.45_f32;
        let min_ally_dist_sq = min_ally_dist * min_ally_dist;
        for i in 0..len {
            let pi = self.allies[i].pos;
            let mut sep = Vec2::ZERO;

            for j in 0..len {
                if i == j || !self.allies[j].is_up() || self.allies[j].seat.is_some() {
                    continue;
                }
                let diff = pi - self.allies[j].pos;
                let d2 = diff.length_squared();
                if d2 < min_ally_dist_sq {
                    if d2 > 1e-5 {
                        let d = d2.sqrt();
                        let strength = (min_ally_dist - d) / min_ally_dist;
                        sep += (diff / d) * (strength * 4.2);
                    } else {
                        let a = i as f32 * GOLDEN_ANGLE;
                        sep += Vec2::new(a.cos(), a.sin()) * 2.0;
                    }
                }
            }

            // Gently avoid crowding right on top of the player.
            let from_player = pi - player_pos;
            let pd2 = from_player.length_squared();
            let min_player_dist = 1.75_f32;
            if pd2 < min_player_dist * min_player_dist && pd2 > 1e-5 {
                let d = pd2.sqrt();
                let strength = (min_player_dist - d) / min_player_dist;
                sep += (from_player / d) * (strength * 3.8);
            }

            self.sep_buf[i] = sep;
        }

        let accel = 1.0 - (-11.0 * dt).exp();
        let yaw_blend = (12.0 * dt).min(1.0);
        let mut rng = rand::thread_rng();

        for i in 0..len {
            let sep = self.sep_buf[i];
            let patient = if self.allies[i].role == Role::Medic && self.allies[i].is_up() && self.allies[i].seat.is_none() { self.patient(i, leader) } else { None };
            let patient_pos = patient.map(|p| p.map_or(player_pos, |k| self.allies[k].pos));
            let treating = patient_pos.is_some_and(|p| p.distance(self.allies[i].pos) < MEDIC_REACH);
            if treating {
                let amount = MEDIC_HEAL_PER_SEC * dt;
                match patient {
                    Some(Some(k)) => {
                        let p = &mut self.allies[k];
                        p.hp = (p.hp + amount).min(p.max_hp);
                        p.healing = 0.25;
                        if matches!(p.vital, Vital::Down(_)) && p.hp >= REVIVE_AT {
                            p.vital = Vital::Up;
                            p.unhurt = 0.0;
                        }
                    }
                    Some(None) => healed += amount,
                    None => {}
                }
                self.allies[i].healing = 0.25;
            }
            let ally = &mut self.allies[i];
            ally.healing = (ally.healing - dt).max(0.0);
            ally.unhurt += dt;
            let lying = !ally.is_up();
            ally.fall = if lying { (ally.fall + dt * 2.6).min(1.0) } else { (ally.fall - dt * 1.8).max(0.0) };
            match &mut ally.vital {
                Vital::Up => {}
                Vital::Down(t) => {
                    // Treatment stops the bleeding.
                    if ally.healing <= 0.0 {
                        *t -= dt;
                    }
                    if *t <= 0.0 {
                        ally.vital = Vital::Dead(CORPSE_TIME);
                    }
                }
                Vital::Dead(t) => *t -= dt,
            }

            // Decay timers & apply slow passive regeneration.
            ally.fire_cooldown = (ally.fire_cooldown - dt).max(0.0);
            ally.muzzle_timer = (ally.muzzle_timer - dt).max(0.0);
            ally.hit_flash = (ally.hit_flash - dt * 4.5).max(0.0);
            if lying || ally.seat.is_some() {
                self.velocities[i] = Vec2::ZERO;
                continue;
            }
            if ally.unhurt > REST_AFTER && ally.hp < ally.max_hp * REST_HEAL {
                ally.hp += REST_HEAL_PER_SEC * dt;
            }

            // Medics go to their patient; the rest hold an RTS order or follow the player in a ring.
            let seek_vel = if let Some(goal) = patient_pos {
                if treating { Vec2::ZERO } else { nav.steer(ally.pos, goal) * ALLY_CATCHUP_SPEED }
            } else if let Some(goal) = ally.order_pos {
                let to_goal = goal - ally.pos;
                let goal_dist = to_goal.length();
                if goal_dist > 0.35 {
                    let max_speed = if goal_dist > 4.5 {
                        ALLY_CATCHUP_SPEED
                    } else {
                        ALLY_WALK_SPEED
                    };
                    let desired_speed = (goal_dist * 3.0).min(max_speed);
                    let way = if nav.clear(ally.pos, goal) { goal } else { ally.order_center };
                    nav.steer(ally.pos, way) * desired_speed
                } else {
                    Vec2::ZERO
                }
            } else {
                let slot_radius = 3.4 + (i as f32).sqrt() * 0.85;
                let slot_offset =
                    Vec2::new(ally.formation_angle.cos(), ally.formation_angle.sin()) * slot_radius;
                let slot_pos = player_pos + slot_offset;

                let to_slot = slot_pos - ally.pos;
                let slot_dist = to_slot.length();
                let player_dist = (player_pos - ally.pos).length();

                let open = nav.clear(ally.pos, slot_pos);
                // A place inside a wall: stay close to the player instead of on top of them.
                if slot_dist > 0.35 && (open || player_dist > 2.4) {
                    let max_speed = if player_dist > 9.0 {
                        ALLY_CATCHUP_SPEED
                    } else {
                        ALLY_WALK_SPEED
                    };
                    let desired_speed = (slot_dist * 2.6).min(max_speed);
                    let way = if open { slot_pos } else { player_pos };
                    nav.steer(ally.pos, way) * desired_speed
                } else {
                    Vec2::ZERO
                }
            };

            let desired_vel = seek_vel + sep;
            let vel = self.velocities[i].lerp(desired_vel, accel);
            let max_vel = ALLY_CATCHUP_SPEED;
            let vel_sq = vel.length_squared();
            let clamped_vel = if vel_sq > max_vel * max_vel {
                vel * (max_vel / vel_sq.sqrt())
            } else {
                vel
            };

            let next = make_room(ally.pos + clamped_vel * dt, player_pos);
            ally.pos = world.resolve_circle(next, ALLY_RADIUS);
            self.velocities[i] = clamped_vel;

            let speed = clamped_vel.length();
            if speed > 0.30 {
                ally.walk_phase += dt * speed * 1.9;
            }

            // Target nearest living zombie within 26m.
            // A medic at work only defends against what is on top of them.
            let range = if treating { 7.0 } else { ALLY_ACQUIRE_RANGE };
            let target = zombies.find_nearest_alive(ally.pos, range);
            if let Some(target) = target {
                let target_pos = zombies.position(target);
                let to_target = target_pos - ally.pos;
                let dist_sq = to_target.length_squared();
                if dist_sq > 1e-4 {
                    let target_yaw = to_target.x.atan2(to_target.y);
                    ally.yaw = lerp_angle(ally.yaw, target_yaw, yaw_blend);

                    let angle_err = angle_diff(ally.yaw, target_yaw).abs();
                    if ally.fire_cooldown <= 0.0 && angle_err < 0.45 {
                        let ground = Vec3::new(ally.pos.x, terrain_height(ally.pos.x, ally.pos.y), ally.pos.y);
                        let muzzle = soldier::muzzle_world(ground, ally.yaw, ally.weapon);
                        let stats = ally.weapon.stats();
                        let (rounds, pause) = ally.weapon.burst();
                        let zone = if rng.gen_bool(0.1) { Zone::Head } else { Zone::Torso };
                        let to = zombies.aim_point(target, zone) - muzzle;
                        let dist = to.length().max(0.01);
                        let dir = to / dist;

                        // Do not fire into walls.
                        if !matches!(world.trace(muzzle, dir, dist - 0.6), Some((_, Surface::Wall))) {
                            if ally.burst == 0 {
                                ally.burst = rng.gen_range(rounds.div_ceil(2)..=rounds + 1);
                            }
                            let fired = rounds.saturating_sub(ally.burst) as f32;
                            let error = ALLY_AIM_ERROR + ALLY_CLIMB * fired.min(6.0);
                            // Two uniform samples: most bullets go near the center, a few go wide.
                            let mut off = || (rng.gen_range(-1.0..1.0_f32) + rng.gen_range(-1.0..1.0)) * error;
                            let side = dir.cross(Vec3::Y).normalize_or(Vec3::X);
                            let dir = (dir + side * off() + Vec3::Y * (off() + ALLY_CLIMB * fired.min(4.0) * 0.5)).normalize();
                            out_shots.push(AllyShot {
                                muzzle,
                                dir,
                                range: stats.range.min(ALLY_SHOT_RANGE),
                                damage: stats.damage * ALLY_DAMAGE,
                                weapon: ally.weapon,
                            });

                            ally.burst -= 1;
                            ally.fire_cooldown = if ally.burst == 0 { pause * rng.gen_range(0.7..1.4) } else { stats.fire_interval };
                            ally.muzzle_timer = ALLY_MUZZLE_FLASH_DUR;
                        }
                    }
                }
            } else if let Some(p) = patient_pos.filter(|_| treating) {
                let d = p - ally.pos;
                ally.yaw = lerp_angle(ally.yaw, d.x.atan2(d.y), yaw_blend);
            } else if speed > 0.45 {
                let move_yaw = clamped_vel.x.atan2(clamped_vel.y);
                ally.yaw = lerp_angle(ally.yaw, move_yaw, (8.0 * dt).min(1.0));
            }
        }
        healed
    }

    /// Invokes `f(head_world_pos, hp_ratio, vital)` for every damaged ally (zero allocations).
    #[inline]
    pub fn for_each_damaged(&self, mut f: impl FnMut(Vec3, f32, Vital)) {
        for ally in &self.allies {
            if ally.hp < ally.max_hp - 0.5 && !matches!(ally.vital, Vital::Dead(_)) {
                let head_pos = Vec3::new(
                    ally.pos.x,
                    terrain_height(ally.pos.x, ally.pos.y) + 1.85 - 1.3 * ally.fall,
                    ally.pos.y,
                );
                let ratio = (ally.hp / ally.max_hp.max(0.001)).clamp(0.0, 1.0);
                f(head_pos, ratio, ally.vital);
            }
        }
    }

    /// Renders articulated friendly soldiers with blue-gray fatigues.
    pub fn render(&self, renderer: &mut Renderer) {
        let flash_col = [1.60, 0.35, 0.25, 1.0];

        for (i, ally) in self.allies.iter().enumerate() {
            if ally.seat.is_some() && ally.ride == Ride::Inside {
                continue;
            }
            let ground = ally.feet();
            let vel = self.velocities.get(i).copied().unwrap_or(Vec2::ZERO);
            let stride = (vel.length() / ALLY_WALK_SPEED).clamp(0.0, 1.25);
            let recoil = (ally.muzzle_timer / ALLY_MUZZLE_FLASH_DUR).clamp(0.0, 1.0);

            // Crisp glowing RTS selection ring under selected soldiers
            if ally.selected {
                let ring_mat = Mat4::from_scale_rotation_translation(
                    Vec3::new(0.95, 0.04, 0.95),
                    Quat::IDENTITY,
                    ground + Vec3::new(0.0, 0.04, 0.0),
                );
                submit_part(
                    renderer,
                    MeshId::Cylinder,
                    ring_mat,
                    [0.15, 1.3, 0.35, 1.8],
                    ground,
                );
            }

            let weapon = ally.weapon;
            let weapon_mat = soldier::submit_soldier(
                renderer,
                &SoldierPose {
                    ground,
                    yaw: ally.yaw,
                    stride,
                    phase: ally.walk_phase,
                    move_angle: vel.x.atan2(vel.y) - ally.yaw,
                    lean: 0.09 * stride,
                    recoil,
                    reload: 0.0,
                    death: ally.fall,
                    weapon,
                    unarmed: None,
                    seated: ally.seat.is_some() && ally.ride == Ride::Sitting,
                    outfit: Outfit::Marine,
                    // Blue-gray fatigues tell the squad apart from the player.
                    tint: lerp_col([0.72, 0.92, 1.18, 1.0], flash_col, ally.hit_flash),
                },
            );

            if ally.role == Role::Medic && ally.fall < 0.05 {
                // White kit with a red cross on the back.
                let back = Mat4::from_translation(ground) * Mat4::from_rotation_y(ally.yaw + 0.25) * Mat4::from_translation(Vec3::new(0.0, 1.22, -0.27 + 0.10 * stride));
                let kit = |at: Vec3, size: Vec3| back * Mat4::from_translation(at) * Mat4::from_scale(size);
                submit_part(renderer, MeshId::Box, kit(Vec3::ZERO, Vec3::new(0.30, 0.36, 0.13)), [0.92, 0.92, 0.88, 1.0], ground);
                for size in [Vec3::new(0.20, 0.06, 0.02), Vec3::new(0.06, 0.20, 0.02)] {
                    submit_part(renderer, MeshId::Box, kit(Vec3::Z * -0.066, size), [0.85, 0.04, 0.04, 1.0], ground);
                }
            }

            if ally.muzzle_timer > 0.0 {
                let m = soldier::flash_matrix(weapon_mat, weapon, 0.08 + recoil * 0.18, recoil * 3.1);
                submit_part(renderer, MeshId::Particle, m, [1.0, 0.86, 0.32, 2.3], ground);
            }
        }
    }
}

#[inline]
fn submit_part(renderer: &mut Renderer, mesh: MeshId, model: Mat4, color: [f32; 4], center: Vec3) {
    renderer.submit(
        mesh,
        InstanceRaw::new(model, color),
        center,
        1.35,
    );
}

#[inline]
fn angle_diff(a: f32, b: f32) -> f32 {
    let mut diff = b - a;
    while diff > std::f32::consts::PI {
        diff -= std::f32::consts::TAU;
    }
    while diff < -std::f32::consts::PI {
        diff += std::f32::consts::TAU;
    }
    diff
}

#[inline]
fn lerp_angle(a: f32, b: f32, t: f32) -> f32 {
    a + angle_diff(a, b) * t
}

#[inline]
fn lerp_col(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;

    #[test]
    fn medic_revives_the_wounded_and_heals_the_player() {
        let world = World::generate(MapId::EarthOutpost);
        let mut nav = Nav::new(&world);
        let mut zombies = ZombieManager::new();
        zombies.to_spawn = 0;
        let mut squad = AllyManager::new();
        squad.spawn_near(Role::Rifleman, Vec2::ZERO, &world);
        squad.spawn_near(Role::Medic, Vec2::ZERO, &world);
        squad.allies[0].pos = Vec2::new(9.0, 2.0);
        assert!(!squad.hurt(0, 50.0) && squad.hurt(0, 50.0) && !squad.hurt(0, 50.0));
        let leader = |health| Leader { pos: Vec2::ZERO, health };
        let mut shots = Vec::new();
        for _ in 0..400 {
            squad.update(0.016, leader(1.0), &world, &zombies, &mut nav, &mut shots);
        }
        assert!(squad.allies[0].is_up() && squad.allies[0].hp > REVIVE_AT);
        let healed: f32 = (0..600).map(|_| squad.update(0.016, leader(0.3), &world, &zombies, &mut nav, &mut shots)).sum();
        assert!(healed > 10.0, "{healed}");
    }

    #[test]
    fn nobody_survives_without_a_medic() {
        let world = World::generate(MapId::EarthOutpost);
        let mut nav = Nav::new(&world);
        let mut zombies = ZombieManager::new();
        zombies.to_spawn = 0;
        let mut squad = AllyManager::new();
        squad.spawn_near(Role::Gunner, Vec2::ZERO, &world);
        assert!(squad.hurt(0, 500.0));
        for _ in 0..((BLEED_OUT + CORPSE_TIME + 1.0) / 0.05) as usize {
            squad.update(0.05, Leader { pos: Vec2::ZERO, health: 1.0 }, &world, &zombies, &mut nav, &mut Vec::new());
        }
        assert_eq!(squad.count(), 0);
        assert!(squad.allies.is_empty());
    }
}
