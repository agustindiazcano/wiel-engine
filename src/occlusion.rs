//! Conservative, current-frame occlusion for standard forward-depth cameras.
//! Each cell stores an upper bound on the depth of a solid covering the entire cell.

use glam::{Mat4, Vec2, Vec3, Vec4};

const WIDTH: usize = 96;
const HEIGHT: usize = 54;
const SCALE: Vec2 = Vec2::new(WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5);
// Keep both sides of a rounded silhouette boundary visible.
const PAD: f32 = 0.01;

/// Compare short, adjacent off/on windows in real frame time, including any
/// extra CPU work. Discard queued frames at each transition. Reprobe periodically.
#[derive(Default)]
pub(crate) struct Adaptive {
    frame: usize,
    samples: [f32; 21],
    baseline: f32,
    enabled: bool,
    useful: usize,
}

impl Adaptive {
    pub fn step(&mut self, ms: f32, hidden: u32) -> bool {
        if !ms.is_finite() || ms <= 0.0 || ms > 100.0 {
            *self = Self::default();
            return false;
        }
        let i = self.frame % 26;
        if self.frame < 52 && i >= 5 {
            self.samples[i - 5] = ms;
            if self.frame >= 26 && hidden > 0 {
                self.useful += 1;
            }
        }
        self.frame += 1;
        match self.frame {
            26 => {
                self.baseline = *self.samples.select_nth_unstable_by(10, f32::total_cmp).1;
                self.enabled = true;
            }
            52 => {
                let trial = *self.samples.select_nth_unstable_by(10, f32::total_cmp).1;
                self.enabled = self.useful >= 11 && trial < self.baseline * 0.97;
            }
            292 => *self = Self::default(),
            _ => {}
        }
        self.enabled
    }
}

#[test]
fn auto_requires_a_measurable_gain_and_actual_occlusion() {
    for (trial, count, expected) in [(18., 100, true), (21., 100, false), (19.8, 100, false), (15., 0, false)] {
        let mut auto = Adaptive::default();
        for _ in 0..26 { auto.step(20., 0); }
        assert!(auto.enabled);
        for _ in 0..26 { auto.step(trial, count); }
        assert_eq!(auto.enabled, expected);
        for _ in 0..240 { auto.step(trial, count); }
        assert!(!auto.enabled);
    }
}

pub struct Occlusion {
    vp: Mat4,
    extent: Vec4,
    depth: Box<[[f32; WIDTH]]>,
    nearest: f32,
}

impl Default for Occlusion {
    fn default() -> Self {
        Self::new()
    }
}

impl Occlusion {
    pub fn new() -> Self {
        Self {
            vp: Mat4::IDENTITY,
            extent: Vec4::new(1.0, 1.0, 1.0, 0.0),
            depth: vec![[f32::INFINITY; WIDTH]; HEIGHT].into_boxed_slice(),
            nearest: f32::INFINITY,
        }
    }

    /// Begin a view with a standard wgpu perspective or orthographic matrix.
    /// Clip z (before division by w) increases with distance in both cases.
    pub fn reset(&mut self, vp: Mat4) {
        self.vp = vp;
        // The length of each linear row bounds the change over a unit sphere.
        let rows = vp.transpose();
        self.extent = Vec4::new(
            rows.x_axis.truncate().length(),
            rows.y_axis.truncate().length(),
            rows.z_axis.truncate().length(),
            rows.w_axis.truncate().length(),
        );
        if self.nearest.is_finite() {
            self.depth.fill([f32::INFINITY; WIDTH]);
            self.nearest = f32::INFINITY;
        }
    }

    /// The entire box (or planar quad with one zero extent) must be opaque
    /// and drawn in this view.
    pub fn insert(&mut self, min: Vec3, max: Vec3) {
        if !min.cmple(max).all() {
            return;
        }
        // Collapse the constant axis of a panel. The remaining two bits
        // enumerate its four corners and its four edges exactly once.
        if min.z == max.z {
            self.raster::<4>(min, max, [1, 2, 0]);
        } else if min.x == max.x {
            self.raster::<4>(min, max, [0, 2, 1]);
        } else if min.y == max.y {
            self.raster::<4>(min, max, [1, 0, 2]);
        } else {
            self.raster::<8>(min, max, [1, 2, 4]);
        }
    }

    #[inline]
    fn raster<const N: usize>(&mut self, min: Vec3, max: Vec3, axes: [usize; 3]) {
        let mut points = [Vec2::ZERO; N];
        let mut far = 0.0_f32;
        let mut lo = Vec2::splat(f32::INFINITY);
        let mut hi = Vec2::splat(f32::NEG_INFINITY);
        for (i, point) in points.iter_mut().enumerate() {
            let p = Vec3::new(
                if i & axes[0] == 0 { min.x } else { max.x },
                if i & axes[1] == 0 { min.y } else { max.y },
                if i & axes[2] == 0 { min.z } else { max.z },
            );
            let clip = self.vp * p.extend(1.0);
            // A clipped box can expose its interior. Ignore it altogether.
            if clip.w <= 0.0 || clip.z <= 0.0 || clip.z > clip.w || !clip.is_finite() {
                return;
            }
            far = far.max(clip.z);
            *point = (clip.truncate().truncate() / clip.w + Vec2::ONE) * SCALE;
            if !point.is_finite() {
                return;
            }
            lo = lo.min(*point);
            hi = hi.max(*point);
        }
        self.fill(&points, lo, hi, far);
    }

    pub fn triangle(&mut self, tri: [Vec3; 3]) {
        let mut points = [Vec2::ZERO; 3];
        let mut far = 0.0_f32;
        for (point, p) in points.iter_mut().zip(tri) {
            let q = self.vp * p.extend(1.0);
            if !q.is_finite() || q.z <= 0.0 || q.z > q.w { return; }
            far = far.max(q.z);
            *point = (q.truncate().truncate() / q.w + Vec2::ONE) * SCALE;
            if !point.is_finite() || point.abs().max_element() > 4096.0 { return; }
        }
        let [a, b, c] = points;
        // The main pass draws counterclockwise faces only.
        if (b - a).perp_dot(c - a) < 2.0 { return; }
        self.fill(&points, a.min(b).min(c), a.max(b).max(c), far);
    }

    fn fill<const N: usize>(&mut self, points: &[Vec2; N], lo: Vec2, hi: Vec2, far: f32) {
        let first = (lo.y + PAD).ceil() as usize;
        let end = ((hi.y - PAD) as usize).min(HEIGHT);
        if first >= end || (lo.x.max(0.0) + PAD).ceil() >= hi.x.min(WIDTH as f32) - PAD {
            return;
        }

        // Intersect projected edges with horizontal grid lines.
        // Each pair of extrema spans a segment inside the convex silhouette.
        // Intersect consecutive spans so that all four cell corners are inside.
        let mut left = [f32::INFINITY; HEIGHT + 1];
        let mut right = [f32::NEG_INFINITY; HEIGHT + 1];
        for (i, &a) in points.iter().enumerate() {
            for bit in [1, 2, 4] {
                if N == 3 && bit != 1 { continue; }
                if N != 3 && (bit >= N || i & bit != 0) {
                    continue;
                }
                let b = points[if N == 3 { (i + 1) % 3 } else { i | bit }];
                let start = first.max(a.y.min(b.y).ceil() as usize);
                let stop = end.min(a.y.max(b.y) as usize);
                if start > stop || a.y == b.y {
                    continue;
                }
                let slope = (b.x - a.x) / (b.y - a.y);
                for y in start..=stop {
                    let x = a.x + (y as f32 - a.y) * slope;
                    left[y] = left[y].min(x);
                    right[y] = right[y].max(x);
                }
            }
        }
        let far = far + 1e-5 * far.max(1.0);
        for y in first..end {
            let x0 = (left[y].max(left[y + 1]) + PAD).ceil() as usize;
            let x1 = ((right[y].min(right[y + 1]) - PAD) as usize).min(WIDTH);
            if x0 < x1 {
                self.nearest = self.nearest.min(far);
                for depth in &mut self.depth[y][x0..x1] {
                    *depth = depth.min(far);
                }
            }
        }
    }

    /// True only when the entire visible portion of the sphere is occluded.
    pub fn hidden(&self, center: Vec3, radius: f32) -> bool {
        if self.nearest == f32::INFINITY || radius < 0.0 {
            return false;
        }
        let clip = self.vp * center.extend(1.0);
        let delta = self.extent * radius;
        let min = clip - delta;
        if min.z <= self.nearest || min.w <= 0.0 || !min.is_finite() {
            return false;
        }
        // One uncovered cell at the projected center proves the full test
        // cannot succeed. Only survivors need bounds and a rectangle scan.
        let center_px = (clip.truncate().truncate() / clip.w + Vec2::ONE) * SCALE;
        let x = (center_px.x as usize).min(WIDTH - 1);
        let y = (center_px.y as usize).min(HEIGHT - 1);
        if self.depth[y][x] >= min.z {
            return false;
        }
        let max = clip + delta;
        if !max.is_finite() {
            return false;
        }
        // Either endpoint of the w interval can be the worst case, depending
        // on the sign of the numerator. Include both for each screen axis.
        let a = min.truncate().truncate();
        let b = max.truncate().truncate();
        let lo = ((a / min.w).min(a / max.w) + Vec2::ONE) * SCALE - Vec2::splat(PAD);
        let hi = ((b / min.w).max(b / max.w) + Vec2::ONE) * SCALE + Vec2::splat(PAD);
        let x0 = lo.x as usize;
        let y0 = lo.y as usize;
        let x1 = (hi.x.ceil() as usize).min(WIDTH);
        let y1 = (hi.y.ceil() as usize).min(HEIGHT);
        if x0 >= x1 || y0 >= y1 {
            return false;
        }
        self.depth[y0..y1]
            .iter()
            .all(|row| row[x0..x1].iter().all(|&z| z < min.z))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn perspective() -> Mat4 {
        Mat4::perspective_rh(std::f32::consts::FRAC_PI_2, 1.0, 0.1, 100.0)
    }

    #[test]
    fn moving_view_matches_box_raster_on_all_panel_axes() {
        let mut panels = Occlusion::new();
        let mut boxes = Occlusion::new();
        for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
            let half = (Vec3::ONE - axis) * 2.0;
            let up = if axis == Vec3::Y { Vec3::Z } else { Vec3::Y };
            for i in -12..=12 {
                let eye = axis * 6.0 + axis.cross(up) * (i as f32 * 0.25);
                let vp = perspective() * Mat4::look_at_rh(eye, Vec3::ZERO, up);
                panels.reset(vp);
                boxes.reset(vp);
                panels.insert(-half, half);
                boxes.raster::<8>(-half, half, [1, 2, 4]);
                assert_eq!(panels.depth, boxes.depth);
                assert!(panels.hidden(-eye, 0.5));
                assert!(!panels.hidden(eye * 0.5, 0.5));
            }
        }
    }

    #[test]
    fn only_the_visible_triangle_interior_occludes() {
        let mut grid = Occlusion::new();
        grid.reset(perspective());
        let a = Vec3::new(-3., -3., -5.);
        let b = Vec3::new(3., -3., -5.);
        let c = Vec3::new(0., 3., -5.);
        let behind = Vec3::new(0., 0., -10.);
        grid.triangle([a, c, b]);
        grid.triangle([a, b, c.with_z(0.)]);
        assert!(!grid.hidden(behind, 0.25));
        grid.triangle([a, b, c]);
        assert!(grid.hidden(behind, 0.25));
        assert!(!grid.hidden(Vec3::new(4., 4., -10.), 0.25));
        assert!(!grid.hidden(behind, 3.));
    }

    #[test]
    fn planar_occluder_covers_only_its_projected_area() {
        let mut grid = Occlusion::new();
        grid.reset(perspective());
        grid.insert(Vec3::new(-2., -2., -5.), Vec3::new(2., 2., -5.));
        assert!(grid.hidden(Vec3::new(0., 0., -10.), 1.));
        assert!(!grid.hidden(Vec3::new(0., 0., -5.), 0.));
        assert!(!grid.hidden(Vec3::new(5., 0., -10.), 0.1));
    }

    #[test]
    fn only_culls_fully_covered_spheres_behind_the_box() {
        let mut grid = Occlusion::new();
        grid.reset(perspective());
        grid.insert(Vec3::new(-2., -2., -6.), Vec3::new(2., 2., -5.));
        assert!(grid.hidden(Vec3::new(0., 0., -10.), 1.));
        assert!(!grid.hidden(Vec3::new(0., 0., -4.), 0.5));
        assert!(!grid.hidden(Vec3::new(0., 0., -6.), 1.5));
        for x in [-3.8, 3.8] {
            assert!(!grid.hidden(Vec3::new(x, 0., -10.), 0.5));
        }
        grid.reset(perspective());
        assert!(!grid.hidden(Vec3::new(0., 0., -10.), 1.));
    }

    #[test]
    fn near_plane_and_subcell_gaps_fail_open() {
        let mut grid = Occlusion::new();
        grid.reset(perspective());
        grid.insert(Vec3::new(-2., -2., -1.), Vec3::new(2., 2., -0.05));
        grid.insert(Vec3::new(-2., -2., -6.), Vec3::new(0.02, 2., -5.));
        grid.insert(Vec3::new(0.04, -2., -6.), Vec3::new(2., 2., -5.));
        assert!(!grid.hidden(Vec3::new(0.06, 0., -10.), 0.001));
        assert!(grid.hidden(Vec3::new(1., 0., -10.), 0.1));
        assert!(!grid.hidden(Vec3::new(0., 0., -0.2), 0.15));
    }

    #[test]
    fn rotated_silhouette_leaves_bounding_rectangle_corners_visible() {
        let mut grid = Occlusion::new();
        grid.reset(
            Mat4::orthographic_rh(-5., 5., -5., 5., 0.1, 100.)
                * Mat4::from_rotation_z(std::f32::consts::FRAC_PI_4),
        );
        grid.insert(Vec3::new(-2., -2., -6.), Vec3::new(2., 2., -5.));
        assert!(grid.hidden(Vec3::new(0., 0., -10.), 0.5));
        assert!(!grid.hidden(Vec3::new(3., 0., -10.), 0.1));
    }
}
