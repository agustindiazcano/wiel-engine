//! Path finding on a 1 m grid. Units walk straight while the way is clear and otherwise follow a
//! flow field: a map of walking distances to a goal, shared by everyone who goes there.

use std::collections::VecDeque;

use glam::Vec2;

use crate::game::world::World;

/// Clearance kept from walls, about the radius of a soldier.
const CLEARANCE: f32 = 0.42;
const FAR: u16 = u16::MAX;
/// Fields kept at once: the player, move orders and patients.
const FIELDS: usize = 12;
/// Seconds between updates of the field that hostiles follow.
const PREY_PERIOD: f32 = 0.2;

struct Field {
    goal: usize,
    used: u32,
    dist: Vec<u16>,
}

pub struct Nav {
    /// Cells per side; the grid covers `World::walk_half` around the origin.
    size: usize,
    blocked: Vec<bool>,
    fields: Vec<Field>,
    /// Distance to the closest prey of the hostiles.
    prey: Vec<u16>,
    prey_timer: f32,
    queue: VecDeque<u32>,
    clock: u32,
}

fn cell(size: usize, p: Vec2) -> usize {
    let c = |v: f32| ((v + size as f32 * 0.5).max(0.0) as usize).min(size - 1);
    c(p.y) * size + c(p.x)
}

fn center(size: usize, i: usize) -> Vec2 {
    Vec2::new((i % size) as f32, (i / size) as f32) + Vec2::splat(0.5 - size as f32 * 0.5)
}

/// Walking distances from every free cell to the nearest seed.
fn flood(size: usize, blocked: &[bool], seeds: impl Iterator<Item = usize>, dist: &mut [u16], queue: &mut VecDeque<u32>) {
    dist.fill(FAR);
    queue.clear();
    for s in seeds {
        if dist[s] != 0 {
            dist[s] = 0;
            queue.push_back(s as u32);
        }
    }
    while let Some(i) = queue.pop_front() {
        let i = i as usize;
        let (x, y, next) = (i % size, i / size, dist[i] + 1);
        let mut visit = |n: usize| {
            if dist[n] == FAR && !blocked[n] {
                dist[n] = next;
                queue.push_back(n as u32);
            }
        };
        if x > 0 {
            visit(i - 1);
        }
        if x + 1 < size {
            visit(i + 1);
        }
        if y > 0 {
            visit(i - size);
        }
        if y + 1 < size {
            visit(i + size);
        }
    }
}

impl Nav {
    pub fn new(world: &World) -> Self {
        let mut nav = Self {
            size: 0,
            blocked: Vec::new(),
            fields: Vec::with_capacity(FIELDS),
            prey: Vec::new(),
            prey_timer: 0.0,
            queue: VecDeque::new(),
            clock: 0,
        };
        nav.rebuild(world);
        nav
    }

    pub fn rebuild(&mut self, world: &World) {
        let size = world.walk_half.ceil() as usize * 2;
        let cells = size * size;
        self.size = size;
        self.fields.clear();
        self.prey.clear();
        self.prey.resize(cells, FAR);
        self.prey_timer = 0.0;
        self.blocked.clear();
        self.blocked.extend((0..cells).map(|i| !world.walkable(center(size, i))));
        self.queue.reserve(cells);
        let half = size as f32 * 0.5;
        for c in world.props.iter().filter_map(|p| p.collider.as_ref()) {
            let lo = Vec2::new(c.min.x, c.min.z) - CLEARANCE;
            let hi = Vec2::new(c.max.x, c.max.z) + CLEARANCE;
            let range = |a: f32, b: f32| {
                // Cells whose center lies inside the inflated box.
                let first = (a + half - 0.5).ceil().max(0.0) as usize;
                let last = (b + half - 0.5).floor();
                first..if last < 0.0 { 0 } else { (last as usize + 1).min(size) }
            };
            for y in range(lo.y, hi.y) {
                for x in range(lo.x, hi.x) {
                    self.blocked[y * size + x] = true;
                }
            }
        }
    }

    pub fn is_blocked(&self, p: Vec2) -> bool {
        self.blocked[cell(self.size, p)]
    }

    /// Whether a unit can walk straight from `a` to `b`.
    pub fn clear(&self, a: Vec2, b: Vec2) -> bool {
        let d = b - a;
        let (size, goal, start) = (self.size, cell(self.size, b), cell(self.size, a));
        let (mut x, mut y) = ((start % size) as i32, (start / size) as i32);
        let step = |v: f32| if v < 0.0 { -1 } else { 1 };
        // Distance along the line, in units of `d`, to the next border and between borders.
        let border = |c: i32, p: f32, v: f32| {
            let edge = (c + (v >= 0.0) as i32) as f32 - self.size as f32 * 0.5;
            if v == 0.0 { f32::INFINITY } else { (edge - p) / v }
        };
        let (mut tx, mut ty) = (border(x, a.x, d.x), border(y, a.y, d.y));
        let (dx, dy) = (1.0 / d.x.abs(), 1.0 / d.y.abs());
        while tx.min(ty) < 1.0 {
            if tx < ty {
                (x, tx) = (x + step(d.x), tx + dx);
            } else {
                (y, ty) = (y + step(d.y), ty + dy);
            }
            if !(0..size as i32).contains(&x) || !(0..size as i32).contains(&y) {
                return true;
            }
            // The ends may touch a wall: units stand next to them.
            let i = y as usize * size + x as usize;
            if i == goal {
                return true;
            }
            if self.blocked[i] {
                return false;
            }
        }
        true
    }

    fn free_near(&self, p: Vec2) -> usize {
        let i = cell(self.size, p);
        if !self.blocked[i] {
            return i;
        }
        for r in 1..8 {
            let best = (0..r * 8)
                .map(|k| p + Vec2::from_angle(k as f32 / (r * 8) as f32 * std::f32::consts::TAU) * r as f32)
                .map(|p| cell(self.size, p))
                .find(|&c| !self.blocked[c]);
            if let Some(c) = best {
                return c;
            }
        }
        i
    }

    /// Direction downhill in a field, or `None` where it does not reach.
    fn descend(size: usize, blocked: &[bool], dist: &[u16], p: Vec2) -> Option<Vec2> {
        let i = cell(size, p);
        let (x, y) = ((i % size) as i32, (i / size) as i32);
        let at = |dx: i32, dy: i32| {
            let (nx, ny) = (x + dx, y + dy);
            let inside = (0..size as i32).contains(&nx) && (0..size as i32).contains(&ny);
            inside.then(|| ny as usize * size + nx as usize).filter(|&n| !blocked[n])
        };
        let mut best = (dist[i], None);
        for dy in -1..=1 {
            for dx in -1..=1 {
                let Some(n) = at(dx, dy) else { continue };
                // Do not cut corners.
                if dx != 0 && dy != 0 && (at(dx, 0).is_none() || at(0, dy).is_none()) {
                    continue;
                }
                if dist[n] < best.0 {
                    best = (dist[n], Some(n));
                }
            }
        }
        best.1.map(|n| (center(size, n) - p).normalize_or_zero())
    }

    /// Unit direction to walk from `from` to `goal`.
    pub fn steer(&mut self, from: Vec2, goal: Vec2) -> Vec2 {
        let direct = (goal - from).normalize_or_zero();
        if self.clear(from, goal) {
            return direct;
        }
        self.clock += 1;
        let target = self.free_near(goal);
        let slot = match self.fields.iter().position(|f| f.goal == target) {
            Some(k) => k,
            None => {
                let k = if self.fields.len() < FIELDS {
                    self.fields.push(Field { goal: 0, used: 0, dist: vec![FAR; self.blocked.len()] });
                    self.fields.len() - 1
                } else {
                    (0..FIELDS).min_by_key(|&k| self.fields[k].used).unwrap_or(0)
                };
                self.fields[k].goal = target;
                flood(self.size, &self.blocked, std::iter::once(target), &mut self.fields[k].dist, &mut self.queue);
                k
            }
        };
        self.fields[slot].used = self.clock;
        Self::descend(self.size, &self.blocked, &self.fields[slot].dist, from).unwrap_or(direct)
    }

    /// Refreshes the field that leads hostiles to the nearest of `prey`.
    pub fn update_prey(&mut self, dt: f32, prey: impl Iterator<Item = Vec2>) {
        self.prey_timer -= dt;
        if self.prey_timer <= 0.0 {
            self.prey_timer = PREY_PERIOD;
            let size = self.size;
            flood(self.size, &self.blocked, prey.map(|p| cell(size, p)), &mut self.prey, &mut self.queue);
        }
    }

    /// Direction of a hostile at `from` that wants to reach `goal`, the prey it chose.
    pub fn hunt(&self, from: Vec2, goal: Vec2) -> Vec2 {
        let direct = (goal - from).normalize_or_zero();
        if self.clear(from, goal) {
            return direct;
        }
        Self::descend(self.size, &self.blocked, &self.prey, from).unwrap_or(direct)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::types::MapId;

    /// An open grid with a wall along x = 0 that leaves a gap at the north end.
    fn walled() -> Nav {
        let mut nav = Nav::new(&World::generate(MapId::EarthOutpost));
        nav.blocked.fill(false);
        for y in 0..90 {
            nav.blocked[y * nav.size + nav.size / 2] = true;
        }
        nav
    }

    #[test]
    fn units_walk_around_a_wall() {
        let mut nav = walled();
        let goal = Vec2::new(10.0, 0.0);
        let (mut a, mut b) = (Vec2::new(-10.0, 0.0), Vec2::new(-10.0, 3.0));
        nav.update_prey(0.0, std::iter::once(goal));
        for _ in 0..1200 {
            a += nav.steer(a, goal) * 0.12;
            b += nav.hunt(b, goal) * 0.12;
            assert!(!nav.is_blocked(a) && !nav.is_blocked(b));
        }
        assert!(a.distance(goal) < 1.0 && b.distance(goal) < 1.0, "{a} {b}");
        assert_eq!(nav.fields.len(), 1);
    }

    #[test]
    fn straight_way_needs_no_field() {
        let mut nav = walled();
        let d = nav.steer(Vec2::new(5.0, 0.0), Vec2::new(5.0, 20.0));
        assert!((d - Vec2::Y).length() < 1e-5 && nav.fields.is_empty());
    }

    #[test]
    fn many_goals_reuse_the_oldest_field() {
        let mut nav = walled();
        for k in 0..FIELDS * 2 {
            nav.steer(Vec2::new(-10.0, 0.0), Vec2::new(10.0, k as f32 - 10.0));
        }
        assert_eq!(nav.fields.len(), FIELDS);
        // A goal inside a wall still leads somewhere.
        assert!(nav.steer(Vec2::new(-10.0, 0.0), Vec2::new(0.5, 0.0)).length() > 0.9);
    }
}
