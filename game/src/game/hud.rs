//! Compass bar and motion tracker, drawn with the 2D rectangles of the HUD pass.

use std::fmt::Write as _;

use glam::Vec2;

use toaster_engine::font::{draw_text_centered, StackText};
use toaster_engine::renderer::Renderer;

/// Meters covered by the motion tracker.
pub const TRACKER_RANGE: f32 = 30.0;
/// Seconds between two sweeps.
pub const SWEEP: f32 = 1.15;
const COMPASS_RANGE: f32 = 60.0;
/// Half of the angle that the compass shows.
const COMPASS_HALF: f32 = 1.25;
const COMPASS_W: f32 = 0.36;
const ENEMY: [f32; 3] = [1.0, 0.24, 0.16];
const FRIEND: [f32; 3] = [0.34, 1.0, 0.46];

/// Compass bearing of a ground direction: north is -Z and east is +X, clockwise.
pub fn bearing(dir: Vec2) -> f32 {
    dir.x.atan2(-dir.y)
}

fn wrap(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (a + PI).rem_euclid(TAU) - PI
}

/// Position on the tracker of something `offset` away: right and up, in meters.
fn tracker_offset(offset: Vec2, heading: f32) -> Vec2 {
    Vec2::from_angle(std::f32::consts::FRAC_PI_2 - wrap(bearing(offset) - heading)) * offset.length()
}

/// What the instruments show, relative to the player.
pub struct Contacts<'a> {
    pub heading: f32,
    pub time: f32,
    pub aspect: f32,
    /// Offsets of the living hostiles and whether they move.
    pub hostiles: &'a [(Vec2, bool)],
    pub friends: &'a [Vec2],
}

pub fn compass(r: &mut Renderer, c: &Contacts) {
    let (y, h) = (0.018, 0.030);
    let left = 0.5 - COMPASS_W * 0.5;
    r.submit_hud_rect(left - 0.004, y - 0.006, COMPASS_W + 0.008, h + 0.026, [0.03, 0.05, 0.04, 0.55]);
    r.submit_hud_rect(left, y + h, COMPASS_W, 0.0016, [0.66, 0.78, 0.60, 0.75]);
    let place = |rel: f32| 0.5 + rel / COMPASS_HALF * COMPASS_W * 0.5;
    // Marks fade toward the ends of the bar.
    let fade = |rel: f32| (1.0 - (rel.abs() / COMPASS_HALF).powi(4)).max(0.0);
    for k in 0..24 {
        let rel = wrap((k as f32 * 15.0).to_radians() - c.heading);
        if rel.abs() > COMPASS_HALF {
            continue;
        }
        let (x, a) = (place(rel), fade(rel));
        if k % 3 == 0 {
            let name = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"][k / 3];
            let big = k % 6 == 0;
            let ch = if big { 0.0185 } else { 0.0125 };
            let col = if k == 0 { [1.0, 0.62, 0.30, a] } else { [0.90, 0.96, 0.86, a * if big { 1.0 } else { 0.75 }] };
            draw_text_centered(r, name, x, y + 0.003, ch * 0.72 / c.aspect, ch, col);
        } else {
            r.submit_hud_rect(x - 0.0005, y + h - 0.008, 0.001, 0.008, [0.72, 0.80, 0.68, 0.6 * a]);
        }
    }
    let mut dot = |offset: Vec2, col: [f32; 3], row: f32| {
        let d = offset.length();
        let rel = wrap(bearing(offset) - c.heading);
        if d < COMPASS_RANGE && rel.abs() < COMPASS_HALF {
            let s = 0.0095 - 0.005 * (d / COMPASS_RANGE);
            let a = fade(rel) * (1.0 - 0.55 * d / COMPASS_RANGE);
            r.submit_hud_rect(place(rel) - s * 0.5 / c.aspect, y + h + row - s * 0.5, s / c.aspect, s, [col[0], col[1], col[2], a]);
        }
    };
    c.friends.iter().for_each(|&f| dot(f, FRIEND, 0.0125));
    c.hostiles.iter().for_each(|&(e, _)| dot(e, ENEMY, 0.0075));
    r.submit_hud_rect(0.5 - 0.0008, y - 0.006, 0.0016, 0.009, [1.0, 0.85, 0.40, 0.95]);
}

/// Distance to the closest moving hostile inside the tracker.
pub fn closest_motion(hostiles: &[(Vec2, bool)]) -> Option<f32> {
    hostiles.iter().filter(|h| h.1).map(|h| h.0.length()).filter(|&d| d < TRACKER_RANGE).min_by(f32::total_cmp)
}

pub fn motion_tracker(r: &mut Renderer, c: &Contacts) {
    let rad = 0.098;
    let center = Vec2::new(1.0 - 0.018 - rad / c.aspect, 1.0 - 0.075 - rad);
    let mut rect = |x: f32, y: f32, w: f32, h: f32, col: [f32; 4]| {
        r.submit_hud_rect(center.x + x / c.aspect, center.y + y, w / c.aspect, h, col);
    };
    const ROWS: usize = 26;
    let step = 2.0 * rad / ROWS as f32;
    for k in 0..ROWS {
        let y = -rad + (k as f32 + 0.5) * step;
        let w = (rad * rad - y * y).max(0.0).sqrt();
        rect(-w, y - step * 0.5, 2.0 * w, step, [0.02, 0.09, 0.05, 0.66]);
    }
    let mut ring = |radius: f32, n: usize, s: f32, col: [f32; 4]| {
        for k in 0..n {
            let p = Vec2::from_angle(k as f32 / n as f32 * std::f32::consts::TAU) * radius;
            rect(p.x - s * 0.5, p.y - s * 0.5, s, s, col);
        }
    };
    let line = [0.30, 0.85, 0.45, 0.42];
    ring(rad, 72, 0.0034, [0.42, 0.95, 0.55, 0.75]);
    ring(rad * 0.66, 40, 0.0018, line);
    ring(rad * 0.33, 22, 0.0018, line);
    let sweep = (c.time / SWEEP).fract();
    ring(rad * sweep, 56, 0.0030, [0.55, 1.0, 0.65, 0.55 * (1.0 - sweep * 0.6)]);
    rect(-0.0007, -rad, 0.0014, 2.0 * rad, [0.30, 0.85, 0.45, 0.22]);
    rect(-rad, -0.0007, 2.0 * rad, 0.0014, [0.30, 0.85, 0.45, 0.22]);
    rect(-0.003, -0.003, 0.006, 0.006, [0.80, 1.0, 0.85, 0.95]);

    for &(offset, moving) in c.hostiles {
        let d = offset.length() / TRACKER_RANGE;
        if !moving || d >= 0.97 {
            continue;
        }
        // Each contact lights up when the sweep passes over it.
        let glow = 1.0 - (sweep - d).rem_euclid(1.0);
        let p = tracker_offset(offset, c.heading) * (rad / TRACKER_RANGE);
        let s = 0.0062 + 0.0045 * glow;
        rect(p.x - s, -p.y - s, 2.0 * s, 2.0 * s, [0.55, 1.0, 0.55, 0.20 * glow]);
        rect(p.x - s * 0.5, -p.y - s * 0.5, s, s, [0.88, 1.0, 0.72, 0.30 + 0.70 * glow]);
    }

    let mut text = StackText::<16>::new();
    let near = closest_motion(c.hostiles);
    let _ = match near {
        Some(d) => write!(text, "{d:.0} M"),
        None => write!(text, "CLEAR"),
    };
    let col = if near.is_some_and(|d| d < 10.0) { [1.0, 0.45, 0.25, 0.98] } else { [0.62, 1.0, 0.70, 0.9] };
    draw_text_centered(r, text.as_str(), center.x, center.y + rad + 0.010, 0.0125 / c.aspect, 0.0165, col);
}

#[cfg(test)]
mod tests {
    use super::*;
    use toaster_engine::camera::TacticalCamera;
    use glam::Vec3;

    #[test]
    fn instruments_agree_with_the_camera() {
        let mut cam = TacticalCamera::new(1.6);
        cam.toggle_mode(Vec3::new(0.0, 1.5, 0.0), 0.0);
        for yaw in [0.0f32, 0.7, 2.0, -2.6] {
            cam.fps_yaw = yaw;
            let heading = bearing(cam.forward_xz());
            let ahead = tracker_offset(cam.forward_xz() * 10.0, heading);
            assert!((ahead - Vec2::new(0.0, 10.0)).length() < 1e-3, "{ahead}");
            let right = tracker_offset(cam.right_xz() * 10.0, heading);
            assert!((right - Vec2::new(10.0, 0.0)).length() < 1e-3, "{right}");
            // The compass puts it on the same side as the screen.
            assert!(wrap(bearing(cam.right_xz()) - heading) > 0.0);
        }
        assert!(bearing(Vec2::NEG_Y).abs() < 1e-6 && (bearing(Vec2::X) - 1.5708).abs() < 1e-3);
    }

    #[test]
    fn tracker_only_reports_motion_in_range() {
        let contacts = [(Vec2::new(5.0, 0.0), false), (Vec2::new(0.0, 12.0), true), (Vec2::new(80.0, 0.0), true)];
        assert_eq!(closest_motion(&contacts), Some(12.0));
        assert_eq!(closest_motion(&contacts[2..]), None);
    }
}
