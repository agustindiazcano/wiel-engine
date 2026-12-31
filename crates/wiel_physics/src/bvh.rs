//! 4-wide leaf-inline static AABB BVH (`Bvh4`) for fast single-ray and parallel batch raycasts
//! (line-of-sight, senses, cover, ballistics).
//!
//! - Zero heap allocations per query (fixed stack traversal).
//! - Leaf AABBs live directly inside their parent `Node4` bounds (zero leaf indirection).
//! - Bit-for-bit deterministic across 1 thread and N threads.

/// An axis-aligned static collider box tagged with a caller-defined `u32` ID.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct BvhBox {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub id: u32,
}

/// A ray segment `[0, max_t]` along unit (or arbitrary non-zero) direction `dir`.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Ray {
    pub origin: [f32; 3],
    pub dir: [f32; 3],
    pub max_t: f32,
}

/// Nearest hit returned by [`Bvh4::trace`].
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct RayHit {
    pub t: f32,
    pub id: u32,
}

/// 4-wide SOA node (112 bytes).
/// `child[k] == 0`: empty slot (bounds `[+inf, -inf]`).
/// `child[k] > 0`: internal node index in `Bvh4::nodes`.
/// `child[k] < 0`: inline leaf primitive with `id = (-child[k] - 1) as u32`.
#[repr(C, align(16))]
#[derive(Copy, Clone, Debug)]
struct Node4 {
    min_x: [f32; 4],
    min_y: [f32; 4],
    min_z: [f32; 4],
    max_x: [f32; 4],
    max_y: [f32; 4],
    max_z: [f32; 4],
    child: [i32; 4],
}

impl Node4 {
    const EMPTY: Self = Self {
        min_x: [f32::INFINITY; 4],
        min_y: [f32::INFINITY; 4],
        min_z: [f32::INFINITY; 4],
        max_x: [f32::NEG_INFINITY; 4],
        max_y: [f32::NEG_INFINITY; 4],
        max_z: [f32::NEG_INFINITY; 4],
        child: [0; 4],
    };
}

#[derive(Copy, Clone)]
struct Bounds {
    min: [f32; 3],
    max: [f32; 3],
}

impl Bounds {
    const EMPTY: Self = Self {
        min: [f32::INFINITY; 3],
        max: [f32::NEG_INFINITY; 3],
    };

    #[inline]
    fn grow_box(&mut self, min: [f32; 3], max: [f32; 3]) {
        for a in 0..3 {
            if min[a] < self.min[a] { self.min[a] = min[a]; }
            if max[a] > self.max[a] { self.max[a] = max[a]; }
        }
    }

    #[inline]
    fn grow_point(&mut self, p: [f32; 3]) {
        for a in 0..3 {
            if p[a] < self.min[a] { self.min[a] = p[a]; }
            if p[a] > self.max[a] { self.max[a] = p[a]; }
        }
    }

    #[inline]
    fn area(&self) -> f32 {
        let dx = (self.max[0] - self.min[0]).max(0.0);
        let dy = (self.max[1] - self.min[1]).max(0.0);
        let dz = (self.max[2] - self.min[2]).max(0.0);
        2.0 * (dx * dy + dy * dz + dz * dx)
    }
}

struct BinNode {
    bounds: Bounds,
    /// `None` for leaf (`prim_id` valid); `Some((left, right))` for internal node.
    children: Option<(usize, usize)>,
    prim_id: u32,
}

#[derive(Copy, Clone)]
struct Prim {
    min: [f32; 3],
    max: [f32; 3],
    centroid: [f32; 3],
    id: u32,
}

/// 4-wide static AABB BVH.
#[derive(Clone, Debug, Default)]
pub struct Bvh4 {
    nodes: Vec<Node4>,
    prim_count: usize,
}

impl Bvh4 {
    /// Builds a 4-wide SAH BVH from static AABBs.
    pub fn build(boxes: &[BvhBox]) -> Self {
        if boxes.is_empty() {
            return Self::default();
        }
        if boxes.len() <= 4 {
            let mut root = Node4::EMPTY;
            for (k, b) in boxes.iter().enumerate() {
                debug_assert!(b.id < i32::MAX as u32);
                root.min_x[k] = b.min[0];
                root.min_y[k] = b.min[1];
                root.min_z[k] = b.min[2];
                root.max_x[k] = b.max[0];
                root.max_y[k] = b.max[1];
                root.max_z[k] = b.max[2];
                root.child[k] = -(b.id as i32) - 1;
            }
            return Self { nodes: vec![root], prim_count: boxes.len() };
        }

        let mut prims: Vec<Prim> = boxes
            .iter()
            .map(|b| {
                debug_assert!(b.id < i32::MAX as u32);
                Prim {
                    min: b.min,
                    max: b.max,
                    centroid: [
                        0.5 * (b.min[0] + b.max[0]),
                        0.5 * (b.min[1] + b.max[1]),
                        0.5 * (b.min[2] + b.max[2]),
                    ],
                    id: b.id,
                }
            })
            .collect();

        let mut bin_nodes = Vec::with_capacity(boxes.len() * 2);
        let root_bin = build_binary(&mut prims, &mut bin_nodes);

        let mut nodes = Vec::with_capacity(boxes.len() / 2 + 1);
        collapse_to_bvh4(root_bin, &bin_nodes, &mut nodes);
        Self { nodes, prim_count: boxes.len() }
    }

    /// Number of primitives indexed by this BVH.
    #[inline]
    pub fn len(&self) -> usize {
        self.prim_count
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.prim_count == 0
    }

    /// Number of 4-wide internal nodes.
    #[inline]
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// Traces a single ray `[0, max_t]` and returns the closest hit `(t, id)` if any.
    #[inline]
    pub fn trace(&self, origin: [f32; 3], dir: [f32; 3], max_t: f32) -> Option<RayHit> {
        if self.nodes.is_empty() || max_t <= 0.0 {
            return None;
        }
        let inv = [safe_inv(dir[0]), safe_inv(dir[1]), safe_inv(dir[2])];
        let ox = origin[0];
        let oy = origin[1];
        let oz = origin[2];
        let ix = inv[0];
        let iy = inv[1];
        let iz = inv[2];

        let mut best_t = max_t;
        let mut best_id = u32::MAX;
        let mut stack = [(0u32, 0.0f32); 64];
        let mut sp = 1usize;
        stack[0] = (0, 0.0);

        while sp > 0 {
            sp -= 1;
            let (node_idx, entry_t) = stack[sp];
            if entry_t > best_t {
                continue;
            }
            let n = &self.nodes[node_idx as usize];

            // 4-wide slab test (auto-vectorizes to SSE/AVX vminps/vmaxps).
            let mut t_enter = [0.0f32; 4];
            let mut hit_mask = [false; 4];
            for k in 0..4 {
                let tx0 = (n.min_x[k] - ox) * ix;
                let tx1 = (n.max_x[k] - ox) * ix;
                let ty0 = (n.min_y[k] - oy) * iy;
                let ty1 = (n.max_y[k] - oy) * iy;
                let tz0 = (n.min_z[k] - oz) * iz;
                let tz1 = (n.max_z[k] - oz) * iz;

                let tmin = tx0.min(tx1).max(ty0.min(ty1)).max(tz0.min(tz1)).max(0.0);
                let tmax = tx0.max(tx1).min(ty0.max(ty1)).min(tz0.max(tz1)).min(best_t);
                t_enter[k] = tmin;
                hit_mask[k] = tmin <= tmax && n.child[k] != 0;
            }

            let mut push_nodes = [(0u32, 0.0f32); 4];
            let mut push_len = 0usize;
            for k in 0..4 {
                if !hit_mask[k] {
                    continue;
                }
                let c = n.child[k];
                let t = t_enter[k];
                if c < 0 {
                    let id = (-c - 1) as u32;
                    if t < best_t || (t == best_t && id < best_id) {
                        best_t = t;
                        best_id = id;
                    }
                } else {
                    push_nodes[push_len] = (c as u32, t);
                    push_len += 1;
                }
            }

            // Sort descending by entry distance so the closest child is popped first.
            for i in 1..push_len {
                let key = push_nodes[i];
                let mut j = i;
                while j > 0 && push_nodes[j - 1].1 < key.1 {
                    push_nodes[j] = push_nodes[j - 1];
                    j -= 1;
                }
                push_nodes[j] = key;
            }
            for item in push_nodes.iter().take(push_len) {
                if item.1 <= best_t && sp < stack.len() {
                    stack[sp] = *item;
                    sp += 1;
                }
            }
        }

        (best_id != u32::MAX).then_some(RayHit { t: best_t, id: best_id })
    }

    /// Returns `true` as soon as any box intersects the ray within `[0, max_t]`.
    /// Faster than [`Bvh4::trace`] for line-of-sight and shadow/cover checks.
    #[inline]
    pub fn any_hit(&self, origin: [f32; 3], dir: [f32; 3], max_t: f32) -> bool {
        if self.nodes.is_empty() || max_t <= 0.0 {
            return false;
        }
        let inv = [safe_inv(dir[0]), safe_inv(dir[1]), safe_inv(dir[2])];
        let ox = origin[0];
        let oy = origin[1];
        let oz = origin[2];
        let ix = inv[0];
        let iy = inv[1];
        let iz = inv[2];

        let mut stack = [0u32; 64];
        let mut sp = 1usize;
        stack[0] = 0;

        while sp > 0 {
            sp -= 1;
            let n = &self.nodes[stack[sp] as usize];
            for k in 0..4 {
                let c = n.child[k];
                if c == 0 {
                    continue;
                }
                let tx0 = (n.min_x[k] - ox) * ix;
                let tx1 = (n.max_x[k] - ox) * ix;
                let ty0 = (n.min_y[k] - oy) * iy;
                let ty1 = (n.max_y[k] - oy) * iy;
                let tz0 = (n.min_z[k] - oz) * iz;
                let tz1 = (n.max_z[k] - oz) * iz;

                let tmin = tx0.min(tx1).max(ty0.min(ty1)).max(tz0.min(tz1)).max(0.0);
                let tmax = tx0.max(tx1).min(ty0.max(ty1)).min(tz0.max(tz1)).min(max_t);
                if tmin <= tmax {
                    if c < 0 {
                        return true;
                    }
                    if sp < stack.len() {
                        stack[sp] = c as u32;
                        sp += 1;
                    }
                }
            }
        }
        false
    }

    /// Traces a batch of rays in parallel across up to `threads` workers (zero-alloc, deterministic).
    pub fn trace_batch_parallel(&self, rays: &[Ray], out: &mut [Option<RayHit>], threads: usize) {
        let count = rays.len().min(out.len());
        if count == 0 {
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if threads > 1 && count >= 256 {
            struct Ctx {
                bvh: *const Bvh4,
                rays: *const Ray,
                out: *mut Option<RayHit>,
            }
            unsafe impl Sync for Ctx {}
            fn run(ctx: *const (), from: usize, to: usize) {
                unsafe {
                    let c = &*(ctx as *const Ctx);
                    let bvh = &*c.bvh;
                    for i in from..to {
                        let r = *c.rays.add(i);
                        *c.out.add(i) = bvh.trace(r.origin, r.dir, r.max_t);
                    }
                }
            }
            let ctx = Ctx { bvh: self, rays: rays.as_ptr(), out: out.as_mut_ptr() };
            crate::pool::run_parallel(threads, count, 1, &ctx, run);
            return;
        }
        for i in 0..count {
            let r = rays[i];
            out[i] = self.trace(r.origin, r.dir, r.max_t);
        }
    }

    /// Tests a batch of line-of-sight rays in parallel across up to `threads` workers.
    pub fn any_hit_batch_parallel(&self, rays: &[Ray], out: &mut [bool], threads: usize) {
        let count = rays.len().min(out.len());
        if count == 0 {
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if threads > 1 && count >= 256 {
            struct Ctx {
                bvh: *const Bvh4,
                rays: *const Ray,
                out: *mut bool,
            }
            unsafe impl Sync for Ctx {}
            fn run(ctx: *const (), from: usize, to: usize) {
                unsafe {
                    let c = &*(ctx as *const Ctx);
                    let bvh = &*c.bvh;
                    for i in from..to {
                        let r = *c.rays.add(i);
                        *c.out.add(i) = bvh.any_hit(r.origin, r.dir, r.max_t);
                    }
                }
            }
            let ctx = Ctx { bvh: self, rays: rays.as_ptr(), out: out.as_mut_ptr() };
            crate::pool::run_parallel(threads, count, 1, &ctx, run);
            return;
        }
        for i in 0..count {
            let r = rays[i];
            out[i] = self.any_hit(r.origin, r.dir, r.max_t);
        }
    }
}

#[inline]
fn safe_inv(d: f32) -> f32 {
    if d.abs() > 1e-12 {
        1.0 / d
    } else if d.is_sign_negative() {
        -1e12
    } else {
        1e12
    }
}

fn build_binary(prims: &mut [Prim], nodes: &mut Vec<BinNode>) -> usize {
    let mut bounds = Bounds::EMPTY;
    let mut cent_bounds = Bounds::EMPTY;
    for p in prims.iter() {
        bounds.grow_box(p.min, p.max);
        cent_bounds.grow_point(p.centroid);
    }

    if prims.len() == 1 {
        let idx = nodes.len();
        nodes.push(BinNode { bounds, children: None, prim_id: prims[0].id });
        return idx;
    }

    // Choose split axis & position via 8-bin SAH across all 3 axes.
    const BINS: usize = 8;
    let mut best_cost = f32::INFINITY;
    let mut best_axis = 0usize;
    let mut best_split = 0.0f32;

    for axis in 0..3 {
        let lo = cent_bounds.min[axis];
        let hi = cent_bounds.max[axis];
        let extent = hi - lo;
        if extent <= 1e-5 {
            continue;
        }
        let scale = (BINS as f32) / extent;
        let mut bin_bounds = [Bounds::EMPTY; BINS];
        let mut bin_count = [0u32; BINS];
        for p in prims.iter() {
            let b = (((p.centroid[axis] - lo) * scale) as usize).min(BINS - 1);
            bin_count[b] += 1;
            bin_bounds[b].grow_box(p.min, p.max);
        }
        let mut left_area = [0.0f32; BINS - 1];
        let mut left_count = [0u32; BINS - 1];
        let mut cur_b = Bounds::EMPTY;
        let mut cur_c = 0u32;
        for i in 0..(BINS - 1) {
            cur_c += bin_count[i];
            if bin_count[i] > 0 {
                cur_b.grow_box(bin_bounds[i].min, bin_bounds[i].max);
            }
            left_count[i] = cur_c;
            left_area[i] = if cur_c > 0 { cur_b.area() } else { 0.0 };
        }
        cur_b = Bounds::EMPTY;
        cur_c = 0;
        for i in (1..BINS).rev() {
            cur_c += bin_count[i];
            if bin_count[i] > 0 {
                cur_b.grow_box(bin_bounds[i].min, bin_bounds[i].max);
            }
            let lc = left_count[i - 1];
            if lc > 0 && cur_c > 0 {
                let cost = left_area[i - 1] * (lc as f32) + cur_b.area() * (cur_c as f32);
                if cost < best_cost {
                    best_cost = cost;
                    best_axis = axis;
                    best_split = lo + (i as f32) * (extent / (BINS as f32));
                }
            }
        }
    }

    let mid = if best_cost.is_finite() {
        let mut i = 0usize;
        let mut j = prims.len();
        while i < j {
            if prims[i].centroid[best_axis] < best_split {
                i += 1;
            } else {
                j -= 1;
                prims.swap(i, j);
            }
        }
        if i == 0 || i == prims.len() {
            prims.len() / 2
        } else {
            i
        }
    } else {
        prims.len() / 2
    };

    let idx = nodes.len();
    nodes.push(BinNode { bounds, children: None, prim_id: 0 });
    let (left_slice, right_slice) = prims.split_at_mut(mid);
    let left = build_binary(left_slice, nodes);
    let right = build_binary(right_slice, nodes);
    nodes[idx].children = Some((left, right));
    idx
}

fn collapse_to_bvh4(bin_idx: usize, bin_nodes: &[BinNode], out: &mut Vec<Node4>) -> usize {
    let my_idx = out.len();
    out.push(Node4::EMPTY);

    let mut slots = [0usize; 4];
    let mut len;
    if let Some((l, r)) = bin_nodes[bin_idx].children {
        slots[0] = l;
        slots[1] = r;
        len = 2;
    } else {
        slots[0] = bin_idx;
        len = 1;
    }

    // Greedily expand the largest-surface-area internal child until we have up to 4 children.
    while len < 4 {
        let mut best_slot = None;
        let mut best_area = -1.0f32;
        for s in 0..len {
            let bn = &bin_nodes[slots[s]];
            if bn.children.is_some() {
                let area = bn.bounds.area();
                if area > best_area {
                    best_area = area;
                    best_slot = Some(s);
                }
            }
        }
        let Some(s) = best_slot else { break; };
        let (l, r) = bin_nodes[slots[s]].children.unwrap();
        slots[s] = l;
        slots[len] = r;
        len += 1;
    }

    let mut node = Node4::EMPTY;
    for k in 0..len {
        let bn = &bin_nodes[slots[k]];
        node.min_x[k] = bn.bounds.min[0];
        node.min_y[k] = bn.bounds.min[1];
        node.min_z[k] = bn.bounds.min[2];
        node.max_x[k] = bn.bounds.max[0];
        node.max_y[k] = bn.bounds.max[1];
        node.max_z[k] = bn.bounds.max[2];
        if bn.children.is_some() {
            let child_idx = collapse_to_bvh4(slots[k], bin_nodes, out);
            node.child[k] = child_idx as i32;
        } else {
            node.child[k] = -(bn.prim_id as i32) - 1;
        }
    }
    out[my_idx] = node;
    my_idx
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brute_trace(boxes: &[BvhBox], r: Ray) -> Option<RayHit> {
        let inv = [safe_inv(r.dir[0]), safe_inv(r.dir[1]), safe_inv(r.dir[2])];
        let mut best_t = r.max_t;
        let mut best_id = u32::MAX;
        for b in boxes {
            let tx0 = (b.min[0] - r.origin[0]) * inv[0];
            let tx1 = (b.max[0] - r.origin[0]) * inv[0];
            let ty0 = (b.min[1] - r.origin[1]) * inv[1];
            let ty1 = (b.max[1] - r.origin[1]) * inv[1];
            let tz0 = (b.min[2] - r.origin[2]) * inv[2];
            let tz1 = (b.max[2] - r.origin[2]) * inv[2];
            let tmin = tx0.min(tx1).max(ty0.min(ty1)).max(tz0.min(tz1)).max(0.0);
            let tmax = tx0.max(tx1).min(ty0.max(ty1)).min(tz0.max(tz1)).min(best_t);
            if tmin <= tmax && (tmin < best_t || (tmin == best_t && b.id < best_id)) {
                best_t = tmin;
                best_id = b.id;
            }
        }
        (best_id != u32::MAX).then_some(RayHit { t: best_t, id: best_id })
    }

    fn city_boxes(count: usize) -> Vec<BvhBox> {
        let mut s = 0x5EED_CAFE_u64;
        let mut next = || -> f32 {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((s >> 40) as f32) / ((1u32 << 24) as f32)
        };
        (0..count)
            .map(|i| {
                let cx = (next() - 0.5) * 400.0;
                let cz = (next() - 0.5) * 400.0;
                let hx = 1.5 + next() * 6.0;
                let hz = 1.5 + next() * 6.0;
                let h = 2.0 + next() * 22.0;
                BvhBox {
                    min: [cx - hx, 0.0, cz - hz],
                    max: [cx + hx, h, cz + hz],
                    id: i as u32,
                }
            })
            .collect()
    }

    fn sample_rays(count: usize) -> Vec<Ray> {
        let mut s = 0xBADC_0FFE_u64;
        let mut next = || -> f32 {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((s >> 40) as f32) / ((1u32 << 24) as f32)
        };
        (0..count)
            .map(|i| {
                let ox = (next() - 0.5) * 380.0;
                let oy = 0.5 + next() * 8.0;
                let oz = (next() - 0.5) * 380.0;
                let (dx, dy, dz) = if i % 17 == 0 {
                    // Exact axis-aligned ray edge case
                    (1.0, 0.0, 0.0)
                } else {
                    let a = next() * std::f32::consts::TAU;
                    let el = (next() - 0.5) * 0.3;
                    let c = el.cos();
                    (a.cos() * c, el.sin(), a.sin() * c)
                };
                Ray { origin: [ox, oy, oz], dir: [dx, dy, dz], max_t: 75.0 }
            })
            .collect()
    }

    #[test]
    fn bvh4_matches_brute_force_and_parallel_parity() {
        let boxes = city_boxes(500);
        let rays = sample_rays(2000);
        let bvh = Bvh4::build(&boxes);
        assert_eq!(bvh.len(), 500);

        let mut hits_1t = vec![None; rays.len()];
        let mut hits_4t = vec![None; rays.len()];
        let mut any_1t = vec![false; rays.len()];
        let mut any_4t = vec![false; rays.len()];

        bvh.trace_batch_parallel(&rays, &mut hits_1t, 1);
        bvh.trace_batch_parallel(&rays, &mut hits_4t, 4);
        bvh.any_hit_batch_parallel(&rays, &mut any_1t, 1);
        bvh.any_hit_batch_parallel(&rays, &mut any_4t, 4);

        assert_eq!(hits_1t, hits_4t, "1T and 4T trace_batch_parallel must match bit-for-bit");
        assert_eq!(any_1t, any_4t, "1T and 4T any_hit_batch_parallel must match bit-for-bit");

        for (i, &r) in rays.iter().enumerate() {
            let expected = brute_trace(&boxes, r);
            assert_eq!(hits_1t[i], expected, "ray {i} mismatch");
            assert_eq!(any_1t[i], expected.is_some(), "any_hit {i} mismatch");
        }
    }

    #[test]
    #[ignore]
    fn bvh4_bench() {
        use std::time::Instant;
        let boxes = city_boxes(2000);
        let rays = sample_rays(10_000);

        let t_build = Instant::now();
        let bvh = Bvh4::build(&boxes);
        let build_ms = t_build.elapsed().as_secs_f64() * 1000.0;

        let mut out = vec![None; rays.len()];
        let mut any_out = vec![false; rays.len()];
        // Warmup
        bvh.trace_batch_parallel(&rays, &mut out, 4);

        let t_brute = Instant::now();
        let mut brute_hits = 0usize;
        for &r in &rays {
            if brute_trace(&boxes, r).is_some() {
                brute_hits += 1;
            }
        }
        let brute_ms = t_brute.elapsed().as_secs_f64() * 1000.0;

        let iters = 20;
        let t_1t = Instant::now();
        for _ in 0..iters {
            bvh.trace_batch_parallel(&rays, &mut out, 1);
        }
        let trace_1t_ms = t_1t.elapsed().as_secs_f64() * 1000.0 / iters as f64;

        let threads = crate::default_threads();
        let t_mt = Instant::now();
        for _ in 0..iters {
            bvh.trace_batch_parallel(&rays, &mut out, threads);
        }
        let trace_mt_ms = t_mt.elapsed().as_secs_f64() * 1000.0 / iters as f64;

        let t_any = Instant::now();
        for _ in 0..iters {
            bvh.any_hit_batch_parallel(&rays, &mut any_out, threads);
        }
        let any_mt_ms = t_any.elapsed().as_secs_f64() * 1000.0 / iters as f64;

        let bvh_hits = out.iter().filter(|h| h.is_some()).count();
        assert_eq!(bvh_hits, brute_hits);
        println!(
            "bvh4_bench (2000 boxes, 10000 rays, {} nodes): build {:.3} ms | brute {:.2} ms | bvh4 1T {:.3} ms ({:.1}x) | bvh4 {}T {:.3} ms ({:.1}x) | any_hit {}T {:.3} ms | hits {}",
            bvh.node_count(),
            build_ms,
            brute_ms,
            trace_1t_ms,
            brute_ms / trace_1t_ms,
            threads,
            trace_mt_ms,
            brute_ms / trace_mt_ms,
            threads,
            any_mt_ms,
            bvh_hits
        );
    }
}
