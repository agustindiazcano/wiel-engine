//! Routes for boats around the carrier and the islands: the shortest path over the corners of what
//! is in the way.

use glam::Vec2;

use crate::game::models::carrier::{DECK, ISLETS};

const RING: usize = 8;
const NODES: usize = DECK.len() * 4 + ISLETS.len() * RING + 2;
const MAX_STEPS: usize = 12;
/// Water kept free along the way, and how far beyond it the corners are.
const MARGIN: f32 = 6.0;
const CORNER: f32 = 3.5;

/// Points still to visit.
#[derive(Copy, Clone, Debug, Default)]
pub struct Route {
    points: [Vec2; MAX_STEPS],
    len: usize,
    at: usize,
}

impl Route {
    pub fn next(&self) -> Option<Vec2> {
        (self.at < self.len).then(|| self.points[self.at])
    }

    pub fn advance(&mut self) {
        self.at += 1;
    }

    pub fn left(&self) -> usize {
        self.len - self.at.min(self.len)
    }

    fn push(&mut self, p: Vec2) {
        if self.len < MAX_STEPS {
            self.points[self.len] = p;
            self.len += 1;
        }
    }
}

fn boxes() -> [(Vec2, Vec2); DECK.len()] {
    DECK.map(|d| (Vec2::new(d[0], d[2]) - MARGIN, Vec2::new(d[1], d[3]) + MARGIN))
}

fn circles() -> [(Vec2, f32); ISLETS.len()] {
    // The widest point of the coast.
    ISLETS.map(|(c, s)| (c, 36.0 * 1.15 * s + MARGIN))
}

/// Whether the segment `a`-`b` enters the box.
pub fn crosses_box(a: Vec2, b: Vec2, lo: Vec2, hi: Vec2) -> bool {
    let d = b - a;
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for k in 0..2 {
        if d[k].abs() < 1e-6 {
            if a[k] <= lo[k] || a[k] >= hi[k] {
                return false;
            }
            continue;
        }
        let (p, q) = ((lo[k] - a[k]) / d[k], (hi[k] - a[k]) / d[k]);
        t0 = t0.max(p.min(q));
        t1 = t1.min(p.max(q));
    }
    t0 < t1 - 1e-5
}

fn clear(a: Vec2, b: Vec2) -> bool {
    let d = b - a;
    boxes().iter().all(|&(lo, hi)| !crosses_box(a, b, lo, hi))
        && circles().iter().all(|&(c, r)| {
            let t = ((c - a).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
            (a + d * t).distance(c) > r - 0.01
        })
}

/// `p` moved out to open water.
fn open_water(p: Vec2) -> Vec2 {
    let mut p = crate::game::vehicles::keep_off_hull(p, MARGIN + 0.1);
    for (c, r) in circles() {
        if p.distance(c) < r + 0.1 {
            p = c + (p - c).normalize_or(Vec2::X) * (r + 0.1);
        }
    }
    p
}

/// Shortest way from `from` to `goal`, both in the water.
pub fn find(from: Vec2, goal: Vec2) -> Route {
    let (start, end) = (open_water(from), open_water(goal));
    let mut nodes = [Vec2::ZERO; NODES];
    nodes[0] = start;
    nodes[1] = end;
    let mut n = 2;
    for (lo, hi) in boxes() {
        let (lo, hi) = (lo - CORNER, hi + CORNER);
        for p in [lo, Vec2::new(hi.x, lo.y), hi, Vec2::new(lo.x, hi.y)] {
            nodes[n] = p;
            n += 1;
        }
    }
    for (c, r) in circles() {
        for k in 0..RING {
            nodes[n] = c + Vec2::from_angle(k as f32 / RING as f32 * std::f32::consts::TAU) * (r + CORNER) * 1.09;
            n += 1;
        }
    }

    // Dijkstra: few nodes, so no heap.
    let mut cost = [f32::INFINITY; NODES];
    let mut back = [0usize; NODES];
    let mut done = [false; NODES];
    cost[0] = 0.0;
    while let Some(i) = (0..NODES).filter(|&i| !done[i] && cost[i].is_finite()).min_by(|&a, &b| cost[a].total_cmp(&cost[b])) {
        if i == 1 {
            break;
        }
        done[i] = true;
        for k in 0..NODES {
            let through = cost[i] + nodes[i].distance(nodes[k]);
            if !done[k] && through < cost[k] && clear(nodes[i], nodes[k]) {
                cost[k] = through;
                back[k] = i;
            }
        }
    }

    let mut route = Route::default();
    if start.distance(from) > 1.0 {
        route.push(start);
    }
    if cost[1].is_finite() {
        let mut steps = [0usize; NODES];
        let (mut len, mut i) = (0, 1);
        while i != 0 {
            steps[len] = i;
            len += 1;
            i = back[i];
        }
        for &i in steps[..len].iter().rev() {
            route.push(nodes[i]);
        }
    }
    if end.distance(goal) > 0.5 {
        route.push(goal);
    }
    route
}
