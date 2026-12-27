//! Procedural modeling toolkit: smooth lofts, chamfered boxes, tubes, ellipsoids, noise sculpting
//! and voxel ambient occlusion baked into vertex colors. Runs once at startup.

use std::f32::consts::{PI, TAU};

use glam::{Mat4, Quat, Vec3};

use crate::types::{MeshData, Vertex};

pub type Rgb = [f32; 3];

/// Converts approximate sRGB (0..1) palette colors into linear RGB for correct wgpu shading.
#[inline]
pub fn srgb(r: f32, g: f32, b: f32) -> Rgb {
    [r.powf(2.2), g.powf(2.2), b.powf(2.2)]
}

#[inline]
pub fn mul_rgb(c: Rgb, k: f32) -> Rgb {
    [c[0] * k, c[1] * k, c[2] * k]
}

#[inline]
pub fn lerp_rgb(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

#[inline]
pub fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Small deterministic spatial hash in [0, 1].
#[inline]
pub fn hash2(x: i32, z: i32) -> f32 {
    let mut n = (x as u32).wrapping_mul(374_761_393).wrapping_add((z as u32).wrapping_mul(668_265_263));
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    (n ^ (n >> 16)) as f32 / u32::MAX as f32
}

/// Smooth 3D value noise in [0, 1].
pub fn noise3(p: Vec3) -> f32 {
    let i = p.floor();
    let f = p - i;
    let u = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let (ix, iy, iz) = (i.x as i32, i.y as i32, i.z as i32);
    let h = |dx: i32, dy: i32, dz: i32| hash2((ix + dx).wrapping_add((iz + dz).wrapping_mul(7919)), iy + dy);
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let layer = |dz: i32| l(l(h(0, 0, dz), h(1, 0, dz), u.x), l(h(0, 1, dz), h(1, 1, dz), u.x), u.y);
    l(layer(0), layer(1), u.z)
}

pub fn fbm3(p: Vec3, octaves: u32) -> f32 {
    let (mut s, mut a, mut q, mut n) = (0.0, 0.5, p, 0.0);
    for _ in 0..octaves {
        s += noise3(q) * a;
        n += a;
        a *= 0.5;
        q = q * 2.03 + Vec3::splat(11.7);
    }
    s / n
}

/// Loft cross-section: a superellipse (`p` = 2 ellipse, larger = boxier) in the `u`/`v` plane.
#[derive(Copy, Clone)]
pub struct Ring {
    pub c: Vec3,
    pub u: Vec3,
    pub v: Vec3,
    pub p: f32,
    pub col: Rgb,
}

/// Horizontal ring (body parts, helmets, posts).
pub fn ry(x: f32, y: f32, z: f32, rx: f32, rz: f32, col: Rgb) -> Ring {
    Ring { c: Vec3::new(x, y, z), u: Vec3::X * rx, v: Vec3::Z * rz, p: 2.0, col }
}

/// Ring facing along Z (weapon parts, hulls).
pub fn rz(x: f32, y: f32, z: f32, rx: f32, ry: f32, col: Rgb) -> Ring {
    Ring { c: Vec3::new(x, y, z), u: Vec3::X * rx, v: Vec3::Y * ry, p: 2.0, col }
}

impl Ring {
    pub fn p(mut self, p: f32) -> Self {
        self.p = p;
        self
    }

    /// Tilts the cross-section around its own center.
    pub fn tilt(mut self, q: Quat) -> Self {
        self.u = q * self.u;
        self.v = q * self.v;
        self
    }

    fn point(&self, a: f32) -> Vec3 {
        let (s, c) = a.sin_cos();
        let e = 2.0 / self.p;
        self.c + self.u * (c.signum() * c.abs().powf(e)) + self.v * (s.signum() * s.abs().powf(e))
    }
}

#[derive(Copy, Clone)]
struct RawVertex {
    pos: Vec3,
    n: Vec3,
    col: Rgb,
    part: i8,
    mat: u8,
}

/// Position in the builder, used to post-process everything emitted after it.
#[derive(Copy, Clone)]
pub struct Mark {
    v: usize,
    i: usize,
}

impl Mark {
    /// Marks the whole mesh.
    pub fn start() -> Self {
        Mark { v: 0, i: 0 }
    }
}

pub struct MeshBuilder {
    verts: Vec<RawVertex>,
    indices: Vec<u16>,
    part: i8,
    mat: u8,
    xf: Mat4,
    /// Level of detail: 0 = full, 1 = low (fewer sides, `detail()` is false).
    pub lod: u8,
}

impl MeshBuilder {
    pub fn new(mat: u8) -> Self {
        Self { verts: Vec::new(), indices: Vec::new(), part: 0, mat, xf: Mat4::IDENTITY, lod: 0 }
    }

    pub fn with_lod(mat: u8, lod: u8) -> Self {
        Self { lod, ..Self::new(mat) }
    }

    pub fn detail(&self) -> bool {
        self.lod == 0
    }

    pub fn part(&mut self, part: i8) -> &mut Self {
        self.part = part;
        self
    }

    pub fn mat(&mut self, mat: u8) -> &mut Self {
        self.mat = mat;
        self
    }

    /// Local-to-mesh transform applied to everything emitted afterwards (mirroring is allowed).
    pub fn set_xf(&mut self, xf: Mat4) {
        self.xf = xf;
    }

    pub fn mark(&self) -> Mark {
        Mark { v: self.verts.len(), i: self.indices.len() }
    }

    fn sides(&self, n: usize) -> usize {
        if self.lod == 0 { n } else { (n / 2).clamp(3, 6).min(n) }
    }

    fn vert(&mut self, pos: Vec3, n: Vec3, col: Rgb) -> u16 {
        let idx = self.verts.len();
        assert!(idx < u16::MAX as usize, "mesh exceeds u16 indices");
        // Rotation, translation and mirroring only: the linear part also maps normals.
        let n = self.xf.transform_vector3(n).normalize_or(Vec3::Y);
        self.verts.push(RawVertex { pos: self.xf.transform_point3(pos), n, col, part: self.part, mat: self.mat });
        idx as u16
    }

    fn tri_idx(&mut self, a: u16, b: u16, c: u16) {
        if self.xf.determinant() < 0.0 {
            self.indices.extend_from_slice(&[a, c, b]);
        } else {
            self.indices.extend_from_slice(&[a, b, c]);
        }
    }

    /// Appends a pre-indexed surface `(position, normal, color)` under the active transform,
    /// part and material so it participates in grounded finishing and AO baking.
    pub fn indexed(&mut self, verts: &[(Vec3, Vec3, Rgb)], indices: &[u16]) {
        let base = self.verts.len();
        assert!(base + verts.len() <= u16::MAX as usize, "mesh exceeds u16 indices");
        for &(pos, n, col) in verts {
            self.vert(pos, n, col);
        }
        let base = base as u16;
        for t in indices.chunks_exact(3) {
            self.tri_idx(base + t[0], base + t[1], base + t[2]);
        }
    }

    // ------------------------------------------------------------------ flat primitives

    /// Flat triangle facing `hint`.
    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, col: Rgb, hint: Vec3) {
        let n = (b - a).cross(c - a);
        if n.length_squared() < 1e-14 {
            return;
        }
        let (b, c, n) = if n.dot(hint) < 0.0 { (c, b, -n) } else { (b, c, n) };
        let n = n.normalize();
        let (i, j, k) = (self.vert(a, n, col), self.vert(b, n, col), self.vert(c, n, col));
        self.tri_idx(i, j, k);
    }

    /// Flat quad (perimeter order) facing `hint`.
    pub fn quad(&mut self, p: [Vec3; 4], col: Rgb, hint: Vec3) {
        let n = (p[2] - p[0]).cross(p[3] - p[1]);
        if n.length_squared() < 1e-14 {
            return;
        }
        let flip = n.dot(hint) < 0.0;
        let n = if flip { -n } else { n }.normalize();
        let i = p.map(|q| self.vert(q, n, col));
        if flip {
            self.tri_idx(i[0], i[2], i[1]);
            self.tri_idx(i[0], i[3], i[2]);
        } else {
            self.tri_idx(i[0], i[1], i[2]);
            self.tri_idx(i[0], i[2], i[3]);
        }
    }

    /// Two-sided triangle with a custom shading normal (grass blades, leaves, torn cloth).
    /// `bend` is the wind weight of the tip vertex `c`.
    pub fn blade(&mut self, a: Vec3, b: Vec3, c: Vec3, n: Vec3, base: Rgb, tip: Rgb, bend: i8) {
        let part = self.part;
        let i = self.vert(a, n, base);
        let j = self.vert(b, n, base);
        self.part = bend;
        let k = self.vert(c, n, tip);
        self.part = part;
        self.indices.extend_from_slice(&[i, j, k, i, k, j]);
    }

    /// Sharp box: cheapest option for tiny details.
    pub fn bx(&mut self, c: Vec3, size: Vec3, col: Rgb) {
        self.bx_rot(c, size, Quat::IDENTITY, col);
    }

    pub fn bx_rot(&mut self, c: Vec3, size: Vec3, q: Quat, col: Rgb) {
        let h = size * 0.5;
        for axis in 0..3 {
            for s in [-1.0f32, 1.0] {
                let (mut n, mut a, mut b) = (Vec3::ZERO, Vec3::ZERO, Vec3::ZERO);
                n[axis] = s;
                a[(axis + 1) % 3] = 1.0;
                b[(axis + 2) % 3] = 1.0;
                let f = |x: f32, y: f32| c + q * ((n + a * x + b * y) * h);
                self.quad([f(-1.0, -1.0), f(1.0, -1.0), f(1.0, 1.0), f(-1.0, 1.0)], col, q * n);
            }
        }
    }

    // ------------------------------------------------------------------ smooth primitives

    /// Chamfered box: 24 shared vertices with face normals, so the bevels catch highlights like
    /// real rounded edges for only 44 triangles.
    pub fn rbox(&mut self, c: Vec3, size: Vec3, bevel: f32, col: Rgb) {
        self.rbox_rot(c, size, Quat::IDENTITY, bevel, col);
    }

    pub fn rbox_rot(&mut self, c: Vec3, size: Vec3, q: Quat, bevel: f32, col: Rgb) {
        if self.lod > 0 {
            return self.bx_rot(c, size, q, col);
        }
        let h = size * 0.5;
        let b = bevel.min(h.min_element() * 0.95);
        let mut id = [[0u16; 3]; 8];
        for (k, corner) in id.iter_mut().enumerate() {
            let s = Vec3::new(
                if k & 1 != 0 { 1.0 } else { -1.0 },
                if k & 2 != 0 { 1.0 } else { -1.0 },
                if k & 4 != 0 { 1.0 } else { -1.0 },
            );
            for (axis, slot) in corner.iter_mut().enumerate() {
                let mut p = (h - Vec3::splat(b)) * s;
                p[axis] = h[axis] * s[axis];
                let mut n = Vec3::ZERO;
                n[axis] = s[axis];
                *slot = self.vert(c + q * p, q * n, col);
            }
        }
        for axis in 0..3 {
            let (a1, a2) = (1usize << ((axis + 1) % 3), 1usize << ((axis + 2) % 3));
            for side in 0..2usize {
                let base = side << axis;
                let f = [base, base | a1, base | a1 | a2, base | a2].map(|k| id[k][axis]);
                self.oriented(&f);
            }
            // Edge bevels running along `axis`.
            let (f1, f2) = ((axis + 1) % 3, (axis + 2) % 3);
            for e in 0..4usize {
                let k0 = ((e & 1) * a1) | ((e >> 1) * a2);
                let k1 = k0 | (1 << axis);
                self.oriented(&[id[k0][f1], id[k1][f1], id[k1][f2], id[k0][f2]]);
            }
        }
        for corner in id {
            self.oriented(&corner);
        }
    }

    /// Emits a convex polygon whose winding is fixed to agree with its vertex normals.
    fn oriented(&mut self, idx: &[u16]) {
        let v = |i: u16| self.verts[i as usize];
        let (a, b, c) = (v(idx[0]), v(idx[1]), v(idx[2]));
        let hint: Vec3 = idx.iter().map(|&i| v(i).n).sum();
        let flip = (b.pos - a.pos).cross(c.pos - a.pos).dot(hint) < 0.0;
        for k in 1..idx.len() - 1 {
            let t = if flip { [idx[0], idx[k + 1], idx[k]] } else { [idx[0], idx[k], idx[k + 1]] };
            self.indices.extend_from_slice(&t);
        }
    }

    /// Smooth skin over a sequence of rings. Vertices are shared, normals are area weighted.
    pub fn loft(&mut self, rings: &[Ring], sides: usize, cap0: bool, cap1: bool) {
        let sides = self.sides(sides);
        // Low LOD keeps every other cross-section (first and last always survive).
        let decimated: Vec<Ring>;
        let rings = if self.lod > 0 && rings.len() >= 5 {
            decimated = rings.iter().enumerate().filter(|(i, _)| i % 2 == 0 || *i == rings.len() - 1).map(|(_, r)| *r).collect();
            &decimated[..]
        } else {
            rings
        };
        let m = self.mark();
        let mut ids: Vec<Vec<u16>> = Vec::with_capacity(rings.len());
        for r in rings {
            let row = (0..sides)
                .map(|k| {
                    // Half-step offset keeps boxy superellipses flat-faced at low side counts.
                    let a = (k as f32 + 0.5) / sides as f32 * TAU;
                    let p = r.point(a);
                    self.vert(p, p - r.c, r.col)
                })
                .collect();
            ids.push(row);
        }
        // One global winding from the signed volume swept by the ring areas. Profiles that fold
        // back on themselves (bores, rims, intakes) then correctly show their inner faces.
        let area = |r: &Ring| r.u.cross(r.v);
        let fwd = rings.windows(2).map(|w| (area(&w[0]) + area(&w[1])).dot(w[1].c - w[0].c)).sum::<f32>() >= 0.0;
        let sign = if fwd { 1.0 } else { -1.0 };
        for w in 0..rings.len() - 1 {
            for k in 0..sides {
                let kn = (k + 1) % sides;
                let (a, b, c, d) = (ids[w][k], ids[w][kn], ids[w + 1][kn], ids[w + 1][k]);
                if fwd {
                    self.tri_idx(a, b, c);
                    self.tri_idx(a, c, d);
                } else {
                    self.tri_idx(a, c, b);
                    self.tri_idx(a, d, c);
                }
            }
        }
        self.smooth_normals(m);
        if cap0 {
            self.disc(&rings[0], sides, -area(&rings[0]) * sign);
        }
        if cap1 {
            let last = &rings[rings.len() - 1];
            self.disc(last, sides, area(last) * sign);
        }
    }

    /// Smooth skin over arbitrary cross-sections with equal point counts. A quad faces
    /// `(next point) x (next row)`, or the opposite side with `flip`.
    pub fn skin(&mut self, rows: &[Vec<Vec3>], closed: bool, flip: bool, col: Rgb) {
        let m = self.mark();
        let n = rows[0].len();
        for row in rows {
            assert_eq!(row.len(), n, "skin rows must have equal point counts");
            for &p in row {
                self.vert(p, Vec3::Y, col);
            }
        }
        let at = |r: usize, k: usize| (m.v + r * n + k % n) as u16;
        for r in 0..rows.len() - 1 {
            for k in 0..if closed { n } else { n - 1 } {
                let (a, b, c, d) = (at(r, k), at(r, k + 1), at(r + 1, k + 1), at(r + 1, k));
                let (b, d) = if flip { (d, b) } else { (b, d) };
                self.tri_idx(a, b, c);
                self.tri_idx(a, c, d);
            }
        }
        self.smooth_normals(m);
    }

    fn disc(&mut self, r: &Ring, sides: usize, out: Vec3) {
        let n = r.u.cross(r.v).normalize_or(out);
        let flip = n.dot(out) < 0.0;
        let n = if flip { -n } else { n };
        let c = self.vert(r.c, n, r.col);
        let ring: Vec<u16> = (0..sides).map(|k| self.vert(r.point((k as f32 + 0.5) / sides as f32 * TAU), n, r.col)).collect();
        for k in 0..sides {
            let (a, b) = (ring[k], ring[(k + 1) % sides]);
            if flip {
                self.tri_idx(c, b, a);
            } else {
                self.tri_idx(c, a, b);
            }
        }
    }

    /// Smooth tube along a polyline with per-point radii and colors (parallel-transport frames).
    pub fn tube_c(&mut self, path: &[(Vec3, f32, Rgb)], sides: usize, caps: bool) {
        let dir = |i: usize| {
            let a = path[i.saturating_sub(1)].0;
            let b = path[(i + 1).min(path.len() - 1)].0;
            (b - a).normalize_or(Vec3::Y)
        };
        let d0 = dir(0);
        let seed = if d0.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
        let mut u = seed.cross(d0).normalize();
        let rings: Vec<Ring> = path
            .iter()
            .enumerate()
            .map(|(i, &(c, r, col))| {
                let d = dir(i);
                u = (u - d * u.dot(d)).normalize_or(u);
                Ring { c, u: u * r, v: d.cross(u) * r, p: 2.0, col }
            })
            .collect();
        self.loft(&rings, sides, caps, caps);
    }

    pub fn tube(&mut self, path: &[Vec3], r0: f32, r1: f32, sides: usize, col: Rgb) {
        let n = (path.len() - 1).max(1) as f32;
        let pts: Vec<_> = path.iter().enumerate().map(|(i, &p)| (p, r0 + (r1 - r0) * i as f32 / n, col)).collect();
        self.tube_c(&pts, sides, true);
    }

    /// Straight capped cylinder / cone frustum.
    pub fn cyl(&mut self, p0: Vec3, p1: Vec3, r0: f32, r1: f32, sides: usize, col: Rgb) {
        self.tube(&[p0, p1], r0, r1, sides, col);
    }

    /// Superellipsoid pillow. `e` = 2 sphere, 3..5 = cushion / armor plate.
    pub fn blob(&mut self, c: Vec3, r: Vec3, e: f32, q: Quat, segs: usize, col: Rgb) {
        let segs = self.sides(segs);
        let rows = (segs / 2).max(3);
        let pw = |x: f32| x.signum() * x.abs().powf(2.0 / e);
        let rings: Vec<Ring> = (0..=rows)
            .map(|k| {
                let t = -PI / 2.0 + PI * k as f32 / rows as f32;
                let (s, co) = t.sin_cos();
                let w = pw(co.max(0.0)).max(1e-3);
                Ring { c: c + q * Vec3::new(0.0, pw(s) * r.y, 0.0), u: q * Vec3::X * r.x * w, v: q * Vec3::Z * r.z * w, p: e, col }
            })
            .collect();
        self.loft(&rings, segs, false, false);
    }

    // ------------------------------------------------------------------ post-processing

    /// Moves every vertex emitted since `m`, then rebuilds smooth normals for them.
    pub fn sculpt(&mut self, m: Mark, f: impl Fn(Vec3, Vec3) -> Vec3) {
        for v in &mut self.verts[m.v..] {
            v.pos = f(v.pos, v.n);
        }
        self.smooth_normals(m);
    }

    /// Recolors every vertex emitted since `m` from (position, normal, color).
    pub fn paint(&mut self, m: Mark, f: impl Fn(Vec3, Vec3, Rgb) -> Rgb) {
        for v in &mut self.verts[m.v..] {
            v.col = f(v.pos, v.n, v.col);
        }
    }

    /// Splits shared vertices so the geometry since `m` gets crisp facets (rubble, cut stone).
    pub fn facet(&mut self, m: Mark) {
        let tris: Vec<u16> = self.indices.split_off(m.i);
        let old: Vec<RawVertex> = self.verts.split_off(m.v);
        for t in tris.chunks_exact(3) {
            let mut v = [0, 1, 2].map(|k| old[t[k] as usize - m.v]);
            let n = (v[1].pos - v[0].pos).cross(v[2].pos - v[0].pos);
            if n.length_squared() < 1e-14 {
                continue;
            }
            for w in &mut v {
                w.n = n.normalize();
                self.indices.push(self.verts.len() as u16);
                self.verts.push(*w);
            }
        }
    }

    fn smooth_normals(&mut self, m: Mark) {
        let mut acc = vec![Vec3::ZERO; self.verts.len() - m.v];
        for t in self.indices[m.i..].chunks_exact(3) {
            let [a, b, c] = [t[0] as usize, t[1] as usize, t[2] as usize];
            let n = (self.verts[b].pos - self.verts[a].pos).cross(self.verts[c].pos - self.verts[a].pos);
            for i in [a, b, c] {
                acc[i - m.v] += n;
            }
        }
        for (v, n) in self.verts[m.v..].iter_mut().zip(acc) {
            v.n = n.normalize_or(v.n);
        }
    }

    /// Bakes ambient occlusion into vertex colors: the mesh is voxelized, then every vertex
    /// marches a fixed hemisphere of rays. Animated parts only occlude themselves.
    fn bake_ao(&mut self, strength: f32, grounded: bool) {
        const N: usize = 64;
        const RAYS: usize = 22;
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for v in &self.verts {
            lo = lo.min(v.pos);
            hi = hi.max(v.pos);
        }
        let ext = (hi - lo).max_element().max(1e-3);
        let cell = ext / (N as f32 - 6.0);
        let org = lo - Vec3::splat(cell * 3.0);
        let mut grid = vec![0u16; N * N * N];
        let at = |p: Vec3| -> Option<usize> {
            let g = (p - org) / cell;
            if g.min_element() < 0.0 || g.max_element() >= N as f32 {
                return None;
            }
            Some(g.x as usize + N * (g.y as usize + N * g.z as usize))
        };
        let is_foliage = |v: &RawVertex| v.mat == crate::types::MAT_FOLIAGE;
        let bit = |v: &RawVertex| if is_foliage(v) { 1u16 } else { 1u16 << (v.part.max(0) as u16 & 15) };
        for t in self.indices.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|k| self.verts[t[k] as usize]);
            let (ab, ac) = (b.pos - a.pos, c.pos - a.pos);
            let steps = ((ab.length().max(ac.length()).max((c.pos - b.pos).length()) / (cell * 0.7)).ceil() as usize).clamp(1, 96);
            for i in 0..=steps {
                for j in 0..=(steps - i) {
                    let p = a.pos + ab * (i as f32 / steps as f32) + ac * (j as f32 / steps as f32);
                    if let Some(k) = at(p) {
                        grid[k] |= bit(&a);
                    }
                }
            }
        }
        let reach = 11;
        for v in &mut self.verts {
            let mask = bit(v);
            let start = v.pos + v.n * cell * 1.9;
            let (mut occ, mut total) = (0.0, 0.0);
            for r in 0..RAYS {
                let y = 1.0 - 2.0 * (r as f32 + 0.5) / RAYS as f32;
                let phi = r as f32 * 2.399_963;
                let s = (1.0 - y * y).sqrt();
                let d = Vec3::new(phi.cos() * s, y, phi.sin() * s);
                let w = d.dot(v.n);
                if w < 0.12 {
                    continue;
                }
                total += w;
                for k in 0..reach {
                    let p = start + d * cell * (k as f32 * 1.35);
                    let ground = grounded && p.y < lo.y;
                    if ground || at(p).is_some_and(|i| grid[i] & mask != 0) {
                        occ += w * (1.0 - k as f32 / reach as f32);
                        break;
                    }
                }
            }
            v.col = mul_rgb(v.col, 1.0 - strength * (occ / f32::max(total, 1e-3)));
        }
    }

    pub fn finish(mut self) -> MeshData {
        self.bake_ao(0.85, false);
        self.finish_raw()
    }

    /// For props standing on terrain: the ground plane also occludes.
    pub fn finish_grounded(mut self) -> MeshData {
        self.bake_ao(0.85, true);
        self.finish_raw()
    }

    pub fn finish_raw(self) -> MeshData {
        let vertices = self
            .verts
            .iter()
            .map(|v| Vertex::pack_full(v.pos.to_array(), v.n.to_array(), v.col, v.part, v.mat))
            .collect();
        MeshData { vertices, indices: self.indices }
    }
}

/// Shorthand constructor used all over the model files.
#[inline]
pub fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Mirrors +X geometry to the -X side.
pub fn mirror_x() -> Mat4 {
    Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_covers_the_unit_range() {
        let v: Vec<f32> = (0..4000).map(|i| hash2(i * 7 - 9000, i % 61 - 30)).collect();
        let mean = v.iter().sum::<f32>() / v.len() as f32;
        assert!((mean - 0.5).abs() < 0.03, "biased hash: mean {mean}");
        assert!(v.iter().any(|&x| x > 0.95) && v.iter().any(|&x| x < 0.05));
        let f = (0..500).map(|i| fbm3(Vec3::new(i as f32 * 0.37 - 80.0, 3.0, i as f32 * 0.11), 4)).sum::<f32>() / 500.0;
        assert!((f - 0.5).abs() < 0.06, "biased fbm: mean {f}");
    }
}
