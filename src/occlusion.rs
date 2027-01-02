//! Conservative, current-frame occlusion for standard forward-depth cameras.
//! Each cell stores an upper bound on the depth of a solid covering the entire cell.

use glam::{Mat4, Vec2, Vec3, Vec4};

const WIDTH: usize = 192;
const HEIGHT: usize = 108;
const TILE: usize = 8;
const TILE_W: usize = (WIDTH + TILE - 1) / TILE;
const TILE_H: usize = (HEIGHT + TILE - 1) / TILE;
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

use crate::math::Frustum;

/// Rectangular window or doorway opening in an indoor room, used for conservative portal frustum culling.
#[derive(Copy, Clone, Debug)]
pub struct RoomPortal {
    pub center: Vec3,
    /// Unit vector along the portal's horizontal axis.
    pub right: Vec3,
    /// Unit vector along the portal's vertical axis.
    pub up: Vec3,
    /// Half-width and half-height of the opening in meters.
    pub half_size: Vec2,
    /// Whether the opening is currently open/transparent (`false` for closed opaque doors).
    pub open: bool,
}

const MAX_INDOOR_PORTALS: usize = 16;

#[derive(Copy, Clone)]
struct PortalFrustum {
    /// Four inward-facing side planes through `camera_pos` and the portal edges, plus the outward portal plane.
    planes: [Vec4; 5],
}

impl PortalFrustum {
    const ZERO: Self = Self { planes: [Vec4::ZERO; 5] };

    #[inline]
    fn contains_sphere(&self, center: Vec3, radius: f32) -> bool {
        for p in &self.planes {
            if p.x * center.x + p.y * center.y + p.z * center.z + p.w < -radius {
                return false;
            }
        }
        true
    }
}

/// Zero-allocation indoor room/window portal culler.
/// Objects inside `room_min..=room_max` bypass portal culling; objects outside are culled unless
/// they intersect at least one front-facing, in-frustum open portal's projected frustum.
pub(crate) struct PortalCuller {
    active: bool,
    room_min: Vec3,
    room_max: Vec3,
    count: usize,
    portals: [PortalFrustum; MAX_INDOOR_PORTALS],
}

impl Default for PortalCuller {
    fn default() -> Self {
        Self::new()
    }
}

impl PortalCuller {
    pub fn new() -> Self {
        Self {
            active: false,
            room_min: Vec3::ZERO,
            room_max: Vec3::ZERO,
            count: 0,
            portals: [PortalFrustum::ZERO; MAX_INDOOR_PORTALS],
        }
    }

    pub fn clear(&mut self) {
        self.active = false;
        self.count = 0;
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Configures indoor portal culling for the current frame from `camera_pos` and `frustum`.
    /// Fails open (disables culling) if the camera is outside the room, poking through a portal,
    /// or if more than `MAX_INDOOR_PORTALS` open portals are in view.
    pub fn set(
        &mut self,
        camera_pos: Vec3,
        frustum: &Frustum,
        room_min: Vec3,
        room_max: Vec3,
        portals: &[RoomPortal],
    ) {
        self.clear();
        if !room_min.cmple(room_max).all() {
            return;
        }
        // Camera must be inside the room AABB.
        if !camera_pos.cmpge(room_min).all() || !camera_pos.cmple(room_max).all() {
            return;
        }
        let mut count = 0usize;
        for portal in portals {
            if !portal.open || portal.half_size.x <= 0.01 || portal.half_size.y <= 0.01 {
                continue;
            }
            let right = portal.right.normalize_or_zero();
            let up = portal.up.normalize_or_zero();
            let mut out = right.cross(up).normalize_or_zero();
            if out.length_squared() < 0.5 {
                continue;
            }
            let to_portal = portal.center - camera_pos;
            let dist_along = to_portal.dot(out);
            let (r, u) = if dist_along >= 0.0 {
                (right, up)
            } else {
                out = -out;
                (-right, up)
            };
            let plane_dist = to_portal.dot(out);
            // If the camera is right in or straddling an open portal, fail open so exterior is never culled.
            if plane_dist < 0.15 {
                let dx = to_portal.dot(r).abs();
                let dy = to_portal.dot(u).abs();
                if dx <= portal.half_size.x + 0.35 && dy <= portal.half_size.y + 0.35 {
                    self.clear();
                    return;
                }
                continue;
            }
            let portal_radius = portal.half_size.length();
            if !frustum.contains_sphere(portal.center, portal_radius) {
                continue;
            }
            if count >= MAX_INDOOR_PORTALS {
                // Too many visible portals to track inline: fail open conservatively.
                self.clear();
                return;
            }
            let hw = portal.half_size.x;
            let hh = portal.half_size.y;
            let c0 = portal.center - r * hw - u * hh;
            let c1 = portal.center + r * hw - u * hh;
            let c2 = portal.center + r * hw + u * hh;
            let c3 = portal.center - r * hw + u * hh;
            let v0 = c0 - camera_pos;
            let v1 = c1 - camera_pos;
            let v2 = c2 - camera_pos;
            let v3 = c3 - camera_pos;
            let make_plane = |n_raw: Vec3, pt: Vec3| -> Option<Vec4> {
                let n = n_raw.normalize_or_zero();
                (n.length_squared() > 0.5).then(|| Vec4::new(n.x, n.y, n.z, -n.dot(pt)))
            };
            let (Some(p0), Some(p1), Some(p2), Some(p3)) = (
                make_plane(v0.cross(v1), camera_pos),
                make_plane(v1.cross(v2), camera_pos),
                make_plane(v2.cross(v3), camera_pos),
                make_plane(v3.cross(v0), camera_pos),
            ) else {
                continue;
            };
            let p_near = Vec4::new(out.x, out.y, out.z, -out.dot(portal.center));
            self.portals[count] = PortalFrustum { planes: [p0, p1, p2, p3, p_near] };
            count += 1;
        }
        self.active = true;
        self.room_min = room_min;
        self.room_max = room_max;
        self.count = count;
    }

    /// Returns `true` when the sphere `(center, radius)` is outside the indoor room and does not
    /// intersect any visible open portal frustum.
    #[inline]
    pub fn culls(&self, center: Vec3, radius: f32) -> bool {
        if !self.active || radius <= 0.0 {
            return false;
        }
        let closest = center.clamp(self.room_min, self.room_max);
        if closest.distance_squared(center) <= radius * radius {
            return false;
        }
        for i in 0..self.count {
            if self.portals[i].contains_sphere(center, radius) {
                return false;
            }
        }
        true
    }
}

pub struct Occlusion {
    vp: Mat4,
    extent: Vec4,
    depth: Box<[[f32; WIDTH]]>,
    /// 8x8 hierarchical tile max-depth pyramid (`24x14` = 1.3 KB, L1-resident) for O(1) bulk queries.
    tile_max: Box<[[f32; TILE_W]]>,
    tiles_valid: bool,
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
            tile_max: vec![[f32::INFINITY; TILE_W]; TILE_H].into_boxed_slice(),
            tiles_valid: true,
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
            self.tile_max.fill([f32::INFINITY; TILE_W]);
            self.tiles_valid = true;
            self.nearest = f32::INFINITY;
        }
    }

    /// Rebuilds the 8x8 coarse max-depth pyramid once after occluder rasterization (takes ~5 us).
    pub fn build_hierarchy(&mut self) {
        if self.tiles_valid || !self.nearest.is_finite() {
            return;
        }
        for ty in 0..TILE_H {
            let y0 = ty * TILE;
            let y1 = (y0 + TILE).min(HEIGHT);
            for tx in 0..TILE_W {
                let x0 = tx * TILE;
                let mut m = 0.0_f32;
                for y in y0..y1 {
                    let row = &self.depth[y][x0..x0 + TILE];
                    // 8-wide unrolled max so LLVM emits AVX2/SSE2 vmaxps.
                    let m0 = row[0].max(row[1]).max(row[2].max(row[3]));
                    let m1 = row[4].max(row[5]).max(row[6].max(row[7]));
                    m = m.max(m0.max(m1));
                }
                self.tile_max[ty][tx] = m;
            }
        }
        self.tiles_valid = true;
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
        let mut wrote = false;
        for y in first..end {
            let x0 = (left[y].max(left[y + 1]) + PAD).ceil() as usize;
            let x1 = ((right[y].min(right[y + 1]) - PAD) as usize).min(WIDTH);
            if x0 < x1 {
                wrote = true;
                self.nearest = self.nearest.min(far);
                let span = &mut self.depth[y][x0..x1];
                let mut chunks = span.chunks_exact_mut(8);
                for c in &mut chunks {
                    for d in c.iter_mut() {
                        *d = d.min(far);
                    }
                }
                for d in chunks.into_remainder() {
                    *d = d.min(far);
                }
            }
        }
        if wrote {
            self.tiles_valid = false;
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
        // Fast hierarchical 8x8 tile reject when the coarse pyramid is up to date.
        if self.tiles_valid {
            let tx0 = x0 / TILE;
            let tx1 = (x1 - 1) / TILE;
            let ty0 = y0 / TILE;
            let ty1 = (y1 - 1) / TILE;
            let mut all_tiles_occluded = true;
            'coarse: for ty in ty0..=ty1 {
                for tx in tx0..=tx1 {
                    if self.tile_max[ty][tx] >= min.z {
                        all_tiles_occluded = false;
                        break 'coarse;
                    }
                }
            }
            if all_tiles_occluded {
                return true;
            }
        }
        for row in &self.depth[y0..y1] {
            let slice = &row[x0..x1];
            let mut chunks = slice.chunks_exact(8);
            for c in &mut chunks {
                let m = c[0].max(c[1]).max(c[2].max(c[3])).max(c[4].max(c[5]).max(c[6].max(c[7])));
                if m >= min.z {
                    return false;
                }
            }
            for &z in chunks.remainder() {
                if z >= min.z {
                    return false;
                }
            }
        }
        true
    }

    /// Batch-tests `centers` and `radii` against the hierarchical 192x108 occlusion buffer,
    /// writing `1` for occluded and `0` for visible into `out`.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn hidden_batch(&mut self, centers: &[Vec3], radii: &[f32], out: &mut [u8]) {
        assert_eq!(centers.len(), radii.len());
        assert_eq!(centers.len(), out.len());
        if self.nearest == f32::INFINITY {
            out.fill(0);
            return;
        }
        self.build_hierarchy();
        let n = centers.len();
        let threads = std::thread::available_parallelism().map(|t| (t.get() / 2).clamp(1, 4)).unwrap_or(1);
        if threads <= 1 || n < 512 {
            for i in 0..n {
                out[i] = u8::from(self.hidden(centers[i], radii[i]));
            }
            return;
        }
        let occ: &Occlusion = self;
        let chunk = (n + threads - 1) / threads;
        std::thread::scope(|s| {
            for ((c_part, r_part), o_part) in centers.chunks(chunk).zip(radii.chunks(chunk)).zip(out.chunks_mut(chunk)) {
                s.spawn(move || {
                    for i in 0..c_part.len() {
                        o_part[i] = u8::from(occ.hidden(c_part[i], r_part[i]));
                    }
                });
            }
        });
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

    #[test]
    fn hierarchical_batch_matches_single_queries() {
        let mut grid = Occlusion::new();
        grid.reset(perspective());
        grid.insert(Vec3::new(-3.0, -3.0, -6.0), Vec3::new(3.0, 3.0, -5.0));
        let centers: Vec<Vec3> = (0..1024)
            .map(|k| {
                let x = ((k % 32) as f32 - 16.0) * 0.4;
                let y = (((k / 32) % 32) as f32 - 16.0) * 0.4;
                Vec3::new(x, y, -12.0 - (k % 5) as f32 * 2.0)
            })
            .collect();
        let radii = vec![0.45_f32; centers.len()];
        let single: Vec<u8> = centers.iter().zip(&radii).map(|(&c, &r)| u8::from(grid.hidden(c, r))).collect();
        let mut batch = vec![0u8; centers.len()];
        grid.hidden_batch(&centers, &radii, &mut batch);
        assert_eq!(single, batch);
        assert!(batch.iter().filter(|&&v| v == 1).count() > 200);
    }

    /// Benchmark 200 city occluders + 10,000 sphere queries:
    /// `cargo test --release occlusion_bench -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn occlusion_bench() {
        let vp = Mat4::perspective_rh(60f32.to_radians(), 16.0 / 9.0, 0.2, 400.0)
            * Mat4::look_at_rh(Vec3::new(0.0, 14.0, 0.0), Vec3::new(0.0, 6.0, -60.0), Vec3::Y);
        let occluders: Vec<(Vec3, Vec3)> = (0..200)
            .map(|k| {
                let row = (k / 10) as f32;
                let col = (k % 10) as f32 - 4.5;
                let cx = col * 14.0 + (row % 2.0) * 4.0;
                let cz = -15.0 - row * 14.0;
                let h = 10.0 + (k % 5) as f32 * 4.0;
                (Vec3::new(cx - 4.0, 0.0, cz - 4.0), Vec3::new(cx + 4.0, h, cz + 4.0))
            })
            .collect();
        let centers: Vec<Vec3> = (0..10_000)
            .map(|k| {
                let a = k as f32 * 2.399_963_2;
                let r = 12.0 + (k as f32).sqrt() * 2.6;
                Vec3::new(a.cos() * r * 0.7, 1.0 + (k % 12) as f32 * 0.8, -10.0 - a.sin().abs() * r)
            })
            .collect();
        let radii = vec![0.8_f32; centers.len()];
        let mut out = vec![0u8; centers.len()];
        let mut grid = Occlusion::new();

        let mut rast_ms = Vec::new();
        let mut query_ms = Vec::new();
        for _ in 0..60 {
            let t0 = std::time::Instant::now();
            grid.reset(vp);
            for &(lo, hi) in &occluders {
                grid.insert(lo, hi);
            }
            grid.build_hierarchy();
            rast_ms.push(t0.elapsed().as_secs_f64() * 1e3);

            let t1 = std::time::Instant::now();
            for i in 0..centers.len() {
                out[i] = u8::from(grid.hidden(centers[i], radii[i]));
            }
            query_ms.push(t1.elapsed().as_secs_f64() * 1e3);
        }
        rast_ms.sort_by(f64::total_cmp);
        query_ms.sort_by(f64::total_cmp);
        let culled = out.iter().filter(|&&v| v == 1).count();
        println!(
            "192x108 HiZ CPU Occlusion (200 buildings, 10,000 spheres): raster+HiZ {:.3} ms | 10k queries {:.3} ms | culled {culled}/10000 ({:.1}%)",
            rast_ms[30],
            query_ms[30],
            culled as f64 / 100.0
        );
    }

    #[test]
    fn indoor_portal_culler_keeps_room_and_window_view_and_culls_behind_walls() {
        let eye = Vec3::new(0.0, 1.6, 0.0);
        let vp = Mat4::perspective_rh(60f32.to_radians(), 16.0 / 9.0, 0.1, 200.0)
            * Mat4::look_at_rh(eye, Vec3::new(0.0, 1.6, -10.0), Vec3::Y);
        let frustum = Frustum::from_view_proj(vp);
        let room_min = Vec3::new(-4.0, 0.0, -4.0);
        let room_max = Vec3::new(4.0, 3.2, 4.0);
        let window = RoomPortal {
            center: Vec3::new(0.0, 1.6, -4.0),
            right: Vec3::X,
            up: Vec3::Y,
            half_size: Vec2::new(1.0, 0.8),
            open: true,
        };
        let mut culler = PortalCuller::new();
        culler.set(eye, &frustum, room_min, room_max, &[window]);
        assert!(culler.is_active());
        // Object inside the room is kept.
        assert!(!culler.culls(Vec3::new(2.0, 1.0, -2.0), 0.5));
        // Exterior object visible straight through the open window is kept.
        assert!(!culler.culls(Vec3::new(0.0, 1.6, -20.0), 0.8));
        // Exterior object far to the side behind a solid wall is culled.
        assert!(culler.culls(Vec3::new(18.0, 1.6, -20.0), 0.8));
        // Closed portal culls everything outside the room.
        let closed = RoomPortal { open: false, ..window };
        culler.set(eye, &frustum, room_min, room_max, &[closed]);
        assert!(culler.culls(Vec3::new(0.0, 1.6, -20.0), 0.8));
        assert!(!culler.culls(Vec3::new(0.0, 1.0, -1.0), 0.5));
        // Clearing (equivalent to `set_indoor_portals(None, &[])`) bypasses culling completely.
        culler.clear();
        assert!(!culler.is_active());
        assert!(!culler.culls(Vec3::new(18.0, 1.6, -20.0), 0.8));
        // Camera outside the room fails open conservatively.
        culler.set(Vec3::new(0.0, 1.6, 8.0), &frustum, room_min, room_max, &[window]);
        assert!(!culler.is_active());
        assert!(!culler.culls(Vec3::new(18.0, 1.6, -20.0), 0.8));
    }
}
