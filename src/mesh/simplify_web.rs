//! Stand-in for `meshopt`, which is C++, in browser builds: the same calls, in Rust. Simplifies by
//! collapsing edges onto existing vertices in order of quadric error (Garland and Heckbert), with
//! normals and colors as linear functions over each triangle (Hoppe). Weights and limits follow
//! those of `meshopt`, so both builds get similar levels. Nothing is reordered.

// Desktop builds only compile this for the tests, which do not use every call.
#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use std::collections::HashMap;
use std::ops::BitOr;

use glam::Vec3;

#[derive(Copy, Clone, PartialEq, Eq)]
pub struct SimplifyOptions(u8);

#[allow(non_upper_case_globals)]
impl SimplifyOptions {
    /// Errors are always absolute here, and only the vertices in use are visited.
    pub const ErrorAbsolute: Self = Self(0);
    pub const Sparse: Self = Self(0);
    /// Vertices on open edges stay.
    pub const LockBorder: Self = Self(1);
    /// Hard edges may disappear, at the cost of their attribute error.
    pub const Permissive: Self = Self(2);
    /// Loose pieces may disappear once they are smaller than the error.
    pub const Prune: Self = Self(4);

    fn has(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }
}

impl BitOr for SimplifyOptions {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum SimplifyVertex {
    None,
    /// On the line between two materials: it only moves along that line.
    Protect,
}

pub struct VertexDataAdapter<'a> {
    data: &'a [u8],
    stride: usize,
    offset: usize,
}

impl<'a> VertexDataAdapter<'a> {
    pub fn new(data: &'a [u8], stride: usize, offset: usize) -> Result<Self, ()> {
        (stride >= offset + 12 && data.len() % stride == 0).then_some(Self { data, stride, offset }).ok_or(())
    }

    fn pos(&self, i: u32) -> Vec3 {
        let at = i as usize * self.stride + self.offset;
        Vec3::from_array(bytemuck::pod_read_unaligned(&self.data[at..at + 12]))
    }
}

pub fn optimize_vertex_cache_in_place(_: &mut [u32], _: usize) {}

pub fn optimize_overdraw_in_place(_: &mut [u32], _: &VertexDataAdapter<'_>, _: f32) {}

pub fn simplify(indices: &[u32], vertices: &VertexDataAdapter<'_>, target: usize, max_error: f32, options: SimplifyOptions, error: Option<&mut f32>) -> Vec<u32> {
    simplify_with_attributes_and_locks(indices, vertices, &[], &[], 0, &[], target, max_error, options, error)
}

/// `attributes` are tightly packed, one group of `weights.len()` floats per vertex. `target` counts
/// indices. The error is in the units of the mesh and includes the weighted attribute deviation.
#[allow(clippy::too_many_arguments)]
pub fn simplify_with_attributes_and_locks(
    indices: &[u32],
    vertices: &VertexDataAdapter<'_>,
    attributes: &[f32],
    weights: &[f32],
    _stride: usize,
    locks: &[SimplifyVertex],
    target: usize,
    max_error: f32,
    options: SimplifyOptions,
    error: Option<&mut f32>,
) -> Vec<u32> {
    let mut work = Work::new(indices, vertices, attributes, weights, locks, options);
    let limit = max_error / work.extent;
    let reached = work.run(target / 3, limit * limit);
    if let Some(e) = error {
        *e = reached.sqrt() * work.extent;
    }
    work.tris.iter().filter(|t| t[0] != DEAD).flatten().map(|&v| work.source[v as usize]).collect()
}

const DEAD: u32 = u32::MAX;
/// Weight of the walls raised on open edges and on hard edges, relative to the faces.
const BORDER_WEIGHT: f32 = 10.0;
const SEAM_WEIGHT: f32 = 0.5;
/// Smallest cosine allowed between a face before and after a collapse.
const MIN_TURN: f32 = 0.25;
/// Positions closer than this fraction of the mesh are the same point.
const WELD: f32 = 1e-6;

/// Sum of weighted squared distances to planes: `p A p + 2 b p + c`.
#[derive(Copy, Clone, Default)]
struct Quadric {
    diagonal: Vec3,
    /// xy, yz, zx.
    cross: Vec3,
    b: Vec3,
    c: f32,
    weight: f32,
}

impl Quadric {
    /// `weight` times the square of `g p + d`.
    fn plane(g: Vec3, d: f32, weight: f32) -> Self {
        let w = g * weight;
        Self { diagonal: w * g, cross: Vec3::new(w.x * g.y, w.y * g.z, w.z * g.x), b: w * d, c: weight * d * d, weight }
    }

    fn add(&mut self, o: &Self) {
        self.diagonal += o.diagonal;
        self.cross += o.cross;
        self.b += o.b;
        self.c += o.c;
        self.weight += o.weight;
    }

    fn sum_at(&self, p: Vec3) -> f32 {
        (self.diagonal * p).dot(p) + 2.0 * (self.cross.dot(Vec3::new(p.x * p.y, p.y * p.z, p.z * p.x)) + self.b.dot(p)) + self.c
    }

    fn mean(&self, sum: f32) -> f32 {
        if self.weight > 0.0 { sum.abs() / self.weight } else { 0.0 }
    }
}

struct Collapse {
    error: f32,
    from: u32,
    to: u32,
}

/// The mesh with only the vertices it uses, scaled to one unit. Vertices that share a position are
/// corners of one point: collapses move points, and every corner lands on a corner of the target.
struct Work {
    extent: f32,
    options: SimplifyOptions,
    /// Vertex of the caller, by local vertex.
    source: Vec<u32>,
    protect: Vec<bool>,
    /// Point of each vertex.
    point: Vec<u32>,
    pos: Vec<Vec3>,
    /// Attributes of each vertex, already weighted.
    attributes: Vec<f32>,
    width: usize,
    tris: Vec<[u32; 3]>,
    /// By point.
    faces: Vec<Quadric>,
    border: Vec<bool>,
    fixed: Vec<bool>,
    /// Only one vertex and faces all around: most of a mesh, and it can skip most checks.
    plain: Vec<bool>,
    /// By vertex, with `width` gradients each.
    slopes: Vec<Quadric>,
    gradients: Vec<(Vec3, f32)>,
    /// Triangles around each point: `around[first[p]..first[p + 1]]`.
    first: Vec<u32>,
    around: Vec<u32>,
}

impl Work {
    fn new(indices: &[u32], vertices: &VertexDataAdapter<'_>, attributes: &[f32], weights: &[f32], locks: &[SimplifyVertex], options: SimplifyOptions) -> Self {
        let mut local = vec![DEAD; vertices.data.len() / vertices.stride];
        let mut source = Vec::new();
        let mut tris: Vec<[u32; 3]> = Vec::with_capacity(indices.len() / 3);
        for t in indices.chunks_exact(3) {
            tris.push([t[0], t[1], t[2]].map(|i| {
                let slot = &mut local[i as usize];
                if *slot == DEAD {
                    *slot = source.len() as u32;
                    source.push(i);
                }
                *slot
            }));
        }
        let (lo, hi) = source.iter().map(|&i| vertices.pos(i)).fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)));
        let extent = if source.is_empty() { 1.0 } else { (hi - lo).max_element().max(1e-20) };

        let mut points: HashMap<[i32; 3], u32> = HashMap::with_capacity(source.len());
        let (mut point, mut pos, mut protect) = (Vec::with_capacity(source.len()), Vec::new(), Vec::new());
        for &i in &source {
            let p = (vertices.pos(i) - lo) / extent;
            let id = *points.entry((p / WELD).round().to_array().map(|v| v as i32)).or_insert(pos.len() as u32);
            if id as usize == pos.len() {
                pos.push(p);
                protect.push(false);
            }
            protect[id as usize] |= locks.get(i as usize) == Some(&SimplifyVertex::Protect);
            point.push(id);
        }
        tris.retain(|t| {
            let [a, b, c] = t.map(|v| point[v as usize]);
            a != b && b != c && c != a
        });
        let width = weights.len();
        let weighted = source.iter().flat_map(|&i| (0..width).map(move |k| attributes[i as usize * width + k] * weights[k])).collect();
        let mut work = Self {
            extent,
            options,
            faces: vec![Quadric::default(); pos.len()],
            border: vec![false; pos.len()],
            fixed: vec![false; pos.len()],
            plain: Vec::new(),
            slopes: vec![Quadric::default(); if width > 0 { source.len() } else { 0 }],
            gradients: vec![(Vec3::ZERO, 0.0); source.len() * width],
            source,
            protect,
            point,
            pos,
            attributes: weighted,
            width,
            tris,
            first: Vec::new(),
            around: Vec::new(),
        };
        work.measure_faces();
        work.classify_edges();
        let mut vertices = vec![0u32; work.pos.len()];
        work.point.iter().for_each(|&p| vertices[p as usize] += 1);
        work.plain = (0..vertices.len()).map(|p| vertices[p] == 1 && !work.border[p] && !work.fixed[p]).collect();
        work
    }

    fn at(&self, v: u32) -> Vec3 {
        self.pos[self.point[v as usize] as usize]
    }

    fn measure_faces(&mut self) {
        for t in 0..self.tris.len() {
            let tri = self.tris[t];
            let [a, b, c] = tri.map(|v| self.at(v));
            let (u, v) = (b - a, c - a);
            let n = u.cross(v);
            let area = n.length();
            if area == 0.0 {
                continue;
            }
            // The root keeps small faces relevant, which preserves silhouettes.
            let weight = area.sqrt();
            let n = n / area;
            let q = Quadric::plane(n, -n.dot(a), weight);
            tri.iter().for_each(|&v| self.faces[self.point[v as usize] as usize].add(&q));

            // Each attribute as `g p + d` over the face. By area, a deviation of 1 along a distance
            // counts like moving that distance.
            let weight = area * 0.5;
            let (d00, d01, d11) = (u.dot(u), u.dot(v), v.dot(v));
            let r = 1.0 / (area * area);
            let (gu, gv) = ((u * d11 - v * d01) * r, (v * d00 - u * d01) * r);
            let mut slope = Quadric { weight, ..Default::default() };
            for k in 0..self.width {
                let [x, y, z] = tri.map(|v| self.attributes[v as usize * self.width + k]);
                let g = gu * (y - x) + gv * (z - x);
                let d = x - g.dot(a);
                slope.add(&Quadric { weight: 0.0, ..Quadric::plane(g, d, weight) });
                for v in tri {
                    let sum = &mut self.gradients[v as usize * self.width + k];
                    sum.0 += g * weight;
                    sum.1 += d * weight;
                }
            }
            if self.width > 0 {
                tri.iter().for_each(|&v| self.slopes[v as usize].add(&slope));
            }
        }
    }

    /// Finds open, hard and tangled edges.
    fn classify_edges(&mut self) {
        // (from, to) as points, the vertices at both ends and the triangle.
        let mut edges: Vec<(u64, u32, u32, u32)> = Vec::with_capacity(self.tris.len() * 3);
        for (t, tri) in self.tris.iter().enumerate() {
            for k in 0..3 {
                let (a, b) = (tri[k], tri[(k + 1) % 3]);
                edges.push(((self.point[a as usize] as u64) << 32 | self.point[b as usize] as u64, a, b, t as u32));
            }
        }
        edges.sort_unstable();
        for (i, &(key, a, b, t)) in edges.iter().enumerate() {
            let (from, to) = ((key >> 32) as usize, (key & 0xffff_ffff) as usize);
            if i > 0 && edges[i - 1].0 == key {
                self.fixed[from] = true;
                self.fixed[to] = true;
                continue;
            }
            let back = key.rotate_left(32);
            let other = edges.partition_point(|e| e.0 < back);
            let twin = edges.get(other).filter(|e| e.0 == back);
            let weight = match twin {
                None => {
                    self.border[from] = true;
                    self.border[to] = true;
                    BORDER_WEIGHT
                }
                Some(e) if (e.1, e.2) != (b, a) => SEAM_WEIGHT,
                Some(_) => continue,
            };
            let tri = self.tris[t as usize].map(|v| self.at(v));
            let along = self.pos[to] - self.pos[from];
            let wall = along.cross((tri[1] - tri[0]).cross(tri[2] - tri[0])).normalize_or_zero();
            let mut q = Quadric::plane(wall, -wall.dot(self.pos[from]), along.length() * weight);
            // The face again, so that sliding along the edge also respects its slope.
            let n = (tri[1] - tri[0]).cross(tri[2] - tri[0]);
            let area = n.length().max(1e-30);
            q.add(&Quadric { weight: 0.0, ..Quadric::plane(n / area, -(n / area).dot(tri[0]), area.sqrt() * weight) });
            self.faces[from].add(&q);
            self.faces[to].add(&q);
        }
        if self.options.has(SimplifyOptions::LockBorder) {
            self.fixed.iter_mut().zip(&self.border).for_each(|(f, &b)| *f |= b);
        }
    }

    fn index_triangles(&mut self) {
        self.tris.retain(|t| t[0] != DEAD);
        self.first.clear();
        self.first.resize(self.pos.len() + 1, 0);
        for v in self.tris.iter().flatten() {
            self.first[self.point[*v as usize] as usize + 1] += 1;
        }
        for i in 1..self.first.len() {
            self.first[i] += self.first[i - 1];
        }
        let mut next = self.first.clone();
        self.around.resize(self.tris.len() * 3, 0);
        for (t, v) in self.tris.iter().enumerate().flat_map(|(t, tri)| tri.iter().map(move |v| (t, v))) {
            let slot = &mut next[self.point[*v as usize] as usize];
            self.around[*slot as usize] = t as u32;
            *slot += 1;
        }
    }

    /// Living triangles around a point.
    fn ring(&self, p: u32) -> impl Iterator<Item = (u32, [u32; 3])> + '_ {
        let range = self.first[p as usize] as usize..self.first[p as usize + 1] as usize;
        self.around[range].iter().map(|&t| (t, self.tris[t as usize])).filter(|(_, t)| t[0] != DEAD)
    }

    fn corner(&self, tri: &[u32; 3], p: u32) -> Option<u32> {
        tri.iter().copied().find(|&v| self.point[v as usize] == p)
    }

    /// Where each vertex of `from` goes when it collapses onto `to`, or `false` if it cannot.
    fn landing(&self, from: u32, to: u32, moves: &mut Vec<(u32, u32)>) -> bool {
        moves.clear();
        if self.fixed[from as usize] {
            return false;
        }
        let mut shared = 0;
        for (_, tri) in self.ring(from) {
            if let (Some(a), Some(b)) = (self.corner(&tri, from), self.corner(&tri, to)) {
                shared += 1;
                if !moves.iter().any(|m| m.0 == a) {
                    moves.push((a, b));
                }
            }
        }
        // Open edges only slide along themselves.
        if shared == 0 || (self.border[from as usize] && shared != 1) {
            return false;
        }
        let strict = !self.options.has(SimplifyOptions::Permissive) || self.protect[from as usize] || self.protect[to as usize];
        for (_, tri) in self.ring(from) {
            let Some(a) = self.corner(&tri, from) else { continue };
            if moves.iter().any(|m| m.0 == a) {
                continue;
            }
            if strict {
                return false;
            }
            // Across a hard edge: the most similar corner.
            let gap = |b: u32| -> f32 { self.of(a).iter().zip(self.of(b)).map(|(x, y)| (x - y) * (x - y)).sum() };
            let best = self.ring(to).filter_map(|(_, t)| self.corner(&t, to)).min_by(|&x, &y| gap(x).total_cmp(&gap(y)));
            let Some(best) = best else { return false };
            moves.push((a, best));
        }
        true
    }

    fn of(&self, v: u32) -> &[f32] {
        &self.attributes[v as usize * self.width..][..self.width]
    }

    fn cost(&self, from: u32, to: u32, moves: &[(u32, u32)]) -> f32 {
        let p = self.pos[to as usize];
        let faces = &self.faces[from as usize];
        let mut error = faces.mean(faces.sum_at(p));
        if self.width > 0 {
            for &(a, b) in moves {
                let slope = &self.slopes[a as usize];
                let mut sum = slope.sum_at(p);
                let gradients = &self.gradients[a as usize * self.width..][..self.width];
                for (value, (g, d)) in self.of(b).iter().zip(gradients) {
                    sum += value * (value * slope.weight - 2.0 * (g.dot(p) + d));
                }
                // Not averaged: the area in the weights already makes it a squared distance.
                error += sum.abs();
            }
        }
        error
    }

    /// Whether the collapse keeps the surface whole and no face turns over.
    fn is_clean(&self, from: u32, to: u32, near: &mut Vec<u32>) -> bool {
        near.clear();
        let mut shared = 0;
        let target = self.pos[to as usize];
        for (_, tri) in self.ring(from) {
            let ids = tri.map(|v| self.point[v as usize]);
            near.extend(ids.iter().filter(|&&p| p != from && p != to));
            if ids.contains(&to) {
                shared += 1;
                continue;
            }
            let old = ids.map(|p| self.pos[p as usize]);
            let new = ids.map(|p| if p == from { target } else { self.pos[p as usize] });
            let normal = |t: [Vec3; 3]| (t[1] - t[0]).cross(t[2] - t[0]);
            let (a, b) = (normal(old), normal(new));
            if a.dot(b) <= MIN_TURN * a.length() * b.length() {
                return false;
            }
        }
        // Neighbors of both ends that no shared face explains would fold the surface on itself.
        near.sort_unstable();
        near.dedup();
        let mut common = 0;
        for (_, tri) in self.ring(to) {
            for v in tri {
                if let Ok(i) = near.binary_search(&self.point[v as usize]) {
                    near.remove(i);
                    common += 1;
                }
            }
        }
        common == shared
    }

    /// Returns the largest squared error of what was done.
    fn run(&mut self, target: usize, limit: f32) -> f32 {
        let mut reached = 0.0f32;
        let (mut moves, mut near, mut list) = (Vec::new(), Vec::new(), Vec::<Collapse>::new());
        let mut touched = vec![false; self.pos.len()];
        loop {
            self.index_triangles();
            if self.tris.len() <= target {
                break;
            }
            list.clear();
            for tri in &self.tris {
                for k in 0..3 {
                    let (a, b) = (tri[k], tri[(k + 1) % 3]);
                    let (from, to) = (self.point[a as usize], self.point[b as usize]);
                    // The neighbor face brings the same edge again, except on open edges.
                    if from > to && !(self.border[from as usize] && self.border[to as usize]) {
                        continue;
                    }
                    let mut best = Collapse { error: f32::MAX, from, to };
                    if self.plain[from as usize] && self.plain[to as usize] {
                        let (go, back) = (self.cost(from, to, &[(a, b)]), self.cost(to, from, &[(b, a)]));
                        best = if back < go { Collapse { error: back, from: to, to: from } } else { Collapse { error: go, from, to } };
                        if best.error <= limit {
                            list.push(best);
                        }
                        continue;
                    }
                    for (from, to) in [(from, to), (to, from)] {
                        if self.landing(from, to, &mut moves) {
                            let error = self.cost(from, to, &moves);
                            if error < best.error {
                                best = Collapse { error, from, to };
                            }
                        }
                    }
                    if best.error <= limit {
                        list.push(best);
                    }
                }
            }
            list.sort_unstable_by(|a, b| a.error.total_cmp(&b.error).then((a.from, a.to).cmp(&(b.from, b.to))));
            // Costs go stale as neighbors collapse, so each round stops near the error it needs.
            let excess = self.tris.len() - target;
            // Most collapses remove two faces.
            let mut goal = excess / 2;
            touched.fill(false);
            let mut removed = 0;
            for c in &list {
                let ceiling = list.get(goal).map_or(f32::MAX, |c| c.error * 1.5);
                if removed >= excess || (c.error > ceiling && c.error > reached && removed > excess / 6) {
                    break;
                }
                let (from, to) = (c.from as usize, c.to as usize);
                if touched[from] || touched[to] {
                    continue;
                }
                if !self.is_clean(c.from, c.to, &mut near) || !self.landing(c.from, c.to, &mut moves) {
                    goal += 1;
                    continue;
                }
                touched[from] = true;
                touched[to] = true;
                reached = reached.max(c.error);
                removed += self.collapse(c.from, c.to, &moves);
            }
            if removed == 0 {
                break;
            }
        }
        if self.options.has(SimplifyOptions::Prune) && self.tris.len() > target {
            reached = reached.max(self.prune(target, limit));
        }
        reached
    }

    fn collapse(&mut self, from: u32, to: u32, moves: &[(u32, u32)]) -> usize {
        let mut removed = 0;
        for i in self.first[from as usize]..self.first[from as usize + 1] {
            let t = self.around[i as usize] as usize;
            let tri = self.tris[t];
            if tri[0] == DEAD {
                continue;
            }
            if self.corner(&tri, to).is_some() {
                self.tris[t][0] = DEAD;
                removed += 1;
                continue;
            }
            self.tris[t] = tri.map(|v| moves.iter().find(|m| m.0 == v).map_or(v, |m| m.1));
        }
        let q = self.faces[from as usize];
        self.faces[to as usize].add(&q);
        if self.width > 0 {
            for &(a, b) in moves {
                let slope = self.slopes[a as usize];
                self.slopes[b as usize].add(&slope);
                for k in 0..self.width {
                    let (g, d) = self.gradients[a as usize * self.width + k];
                    let sum = &mut self.gradients[b as usize * self.width + k];
                    sum.0 += g;
                    sum.1 += d;
                }
            }
        }
        removed
    }

    /// Drops loose pieces, the smallest first. The largest one always stays.
    fn prune(&mut self, target: usize, limit: f32) -> f32 {
        let mut parent: Vec<u32> = (0..self.pos.len() as u32).collect();
        fn root(parent: &mut [u32], mut p: u32) -> u32 {
            while parent[p as usize] != p {
                parent[p as usize] = parent[parent[p as usize] as usize];
                p = parent[p as usize];
            }
            p
        }
        for tri in &self.tris {
            let [a, b, c] = tri.map(|v| root(&mut parent, self.point[v as usize]));
            parent[b as usize] = a;
            let c = root(&mut parent, c);
            parent[c as usize] = a;
        }
        let owner: Vec<u32> = self.tris.iter().map(|t| root(&mut parent, self.point[t[0] as usize])).collect();
        let mut pieces: HashMap<u32, (Vec3, Vec3, usize)> = HashMap::new();
        for (tri, &o) in self.tris.iter().zip(&owner) {
            let piece = pieces.entry(o).or_insert((Vec3::MAX, Vec3::MIN, 0));
            tri.iter().map(|&v| self.at(v)).for_each(|p| (piece.0, piece.1) = (piece.0.min(p), piece.1.max(p)));
            piece.2 += 1;
        }
        let mut order: Vec<(f32, u32, usize)> = pieces.iter().map(|(&o, p)| ((p.1 - p.0).length_squared() * 0.25, o, p.2)).collect();
        order.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        order.pop();
        let (mut left, mut reached) = (self.tris.len(), 0.0);
        let mut gone = std::collections::HashSet::new();
        for (error, o, count) in order {
            if left <= target || error > limit {
                break;
            }
            gone.insert(o);
            left -= count;
            reached = error;
        }
        let mut owners = owner.iter();
        self.tris.retain(|_| owners.next().is_some_and(|o| !gone.contains(o)));
        reached
    }
}
