//! Smooth paths through points at fixed times, for everything that flies or drives by itself.

use std::f32::consts::{PI, TAU};

use glam::{EulerRot, Quat, Vec3};

/// A point of a path. The mover rests there when `stop` is set.
#[derive(Copy, Clone, Debug)]
pub struct Knot {
    pub t: f32,
    pub p: Vec3,
    pub stop: bool,
}

pub const fn pass(t: f32, x: f32, y: f32, z: f32) -> Knot {
    Knot { t, p: Vec3::new(x, y, z), stop: false }
}

pub const fn halt(t: f32, x: f32, y: f32, z: f32) -> Knot {
    Knot { t, p: Vec3::new(x, y, z), stop: true }
}

#[derive(Copy, Clone, Debug)]
pub struct Motion {
    pub pos: Vec3,
    pub vel: Vec3,
    pub acc: Vec3,
}

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// `a` as the shortest turn, from -PI to PI.
pub fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

/// Velocity at a knot: the slopes around it, the closer one weighing more.
fn slope(path: &[Knot], i: usize) -> Vec3 {
    if path[i].stop {
        return Vec3::ZERO;
    }
    let secant = |a: &Knot, b: &Knot| (b.p - a.p) / (b.t - a.t);
    if i == 0 {
        return secant(&path[0], &path[1]);
    }
    if i + 1 == path.len() {
        return secant(&path[i - 1], &path[i]);
    }
    let (a, k, b) = (&path[i - 1], &path[i], &path[i + 1]);
    let (h0, h1) = (k.t - a.t, b.t - k.t);
    (secant(a, k) * h1 + secant(k, b) * h0) / (h0 + h1)
}

fn at(path: &[Knot], t: f32) -> (Vec3, Vec3) {
    let last = path.len() - 1;
    if t <= path[0].t {
        let v = slope(path, 0);
        return (path[0].p + v * (t - path[0].t), v);
    }
    if t >= path[last].t {
        let v = slope(path, last);
        return (path[last].p + v * (t - path[last].t), v);
    }
    let i = path.partition_point(|k| k.t <= t) - 1;
    let (a, b) = (&path[i], &path[i + 1]);
    let h = b.t - a.t;
    let s = (t - a.t) / h;
    let (m0, m1) = (slope(path, i) * h, slope(path, i + 1) * h);
    let (s2, s3) = (s * s, s * s * s);
    let pos = a.p * (2.0 * s3 - 3.0 * s2 + 1.0) + m0 * (s3 - 2.0 * s2 + s) + b.p * (3.0 * s2 - 2.0 * s3) + m1 * (s3 - s2);
    let vel = (a.p * (6.0 * s2 - 6.0 * s) + m0 * (3.0 * s2 - 4.0 * s + 1.0) + b.p * (6.0 * s - 6.0 * s2) + m1 * (3.0 * s2 - 2.0 * s)) / h;
    (pos, vel)
}

/// Where a path of at least two knots is at `t`. It goes on straight past its ends.
pub fn motion(path: &[Knot], t: f32) -> Motion {
    const D: f32 = 0.55;
    let (pos, vel) = at(path, t);
    Motion { pos, vel, acc: (at(path, t + D).1 - at(path, t - D).1) / (2.0 * D) }
}

impl Motion {
    /// Speed over the ground.
    pub fn pace(&self) -> f32 {
        self.vel.x.hypot(self.vel.z)
    }

    /// Heading of the movement, or `rest` while it is slow.
    pub fn yaw(&self, rest: f32, slow: f32, fast: f32) -> f32 {
        rest + wrap(self.vel.x.atan2(self.vel.z) - rest) * smooth(slow, fast, self.pace())
    }

    /// Attitude of an aircraft: nose along the path and banked into the turns. Hovering, it keeps
    /// the heading `rest`.
    pub fn flight(&self, rest: f32) -> Quat {
        let w = smooth(6.0, 32.0, self.pace());
        let yaw = self.yaw(rest, 6.0, 32.0);
        let left = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
        let climb = self.vel.y.atan2(self.pace().max(1.0));
        Quat::from_euler(EulerRot::YXZ, yaw, -climb * w, -(self.acc.dot(left) / 17.0).atan().clamp(-1.25, 1.25) * w)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_reach_their_knots_and_rest_where_told() {
        let path = [halt(0.0, 0.0, 0.0, 0.0), halt(3.0, 0.0, 18.0, 0.0), pass(6.0, 0.0, 22.0, 60.0), pass(8.0, 90.0, 30.0, 160.0), halt(12.0, 200.0, 0.0, 160.0)];
        for k in &path {
            let m = motion(&path, k.t);
            assert!(m.pos.distance(k.p) < 1e-3 && (!k.stop || m.vel.length() < 1e-3));
        }
        let mut last = path[0].p;
        for i in 1..=1200 {
            let p = motion(&path, i as f32 * 0.01).pos;
            assert!(p.distance(last) < 1.2);
            last = p;
        }
    }

    #[test]
    fn aircraft_bank_into_the_turn() {
        // Turning left, toward +X, the left wing goes down.
        let m = Motion { pos: Vec3::ZERO, vel: Vec3::Z * 80.0, acc: Vec3::X * 12.0 };
        assert!((m.flight(0.0) * Vec3::X).y < -0.5);
        assert!((m.flight(0.0) * Vec3::Z).z > 0.99);
    }
}
