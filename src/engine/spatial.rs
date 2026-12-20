use glam::Vec2;

/// Fixed grid dimension (64x64 = 4,096 cells).
/// Offset table is 4,097 * 4 B = 16.4 KB, fitting comfortably inside L1 data cache.
pub const GRID_DIM: usize = 64;
pub const NUM_CELLS: usize = GRID_DIM * GRID_DIM;
const GRID_SHIFT: usize = 6;
const GRID_MASK: usize = GRID_DIM - 1;

const _: () = assert!(
    GRID_DIM == (1 << GRID_SHIFT) && NUM_CELLS <= (u16::MAX as usize + 1),
    "GRID_DIM must match GRID_SHIFT and fit cell index in u16"
);

/// Flat CSR (Compressed Sparse Row) counting-sort 2D XZ spatial grid.
/// Zero hashing, zero pointer chasing, zero heap allocations per frame once warmed up.
#[derive(Clone, Debug)]
pub struct SpatialGrid {
    inv_cell_size: f32,
    half_extent: f32,
    offsets: [u32; NUM_CELLS + 1],
    counts: [u32; NUM_CELLS],
    pending: Vec<(u16, u32)>,
    sorted_ids: Vec<u32>,
    dirty: bool,
}

impl SpatialGrid {
    pub fn new(cell_size: f32) -> Self {
        let safe_size = cell_size.max(0.001);
        let half_extent = (GRID_DIM as f32 * safe_size) * 0.5;
        Self {
            inv_cell_size: 1.0 / safe_size,
            half_extent,
            offsets: [0; NUM_CELLS + 1],
            counts: [0; NUM_CELLS],
            pending: Vec::with_capacity(512),
            sorted_ids: Vec::with_capacity(512),
            dirty: true,
        }
    }

    /// Empties pending entries while retaining buffer capacities for zero-churn rebuilds.
    #[inline]
    pub fn clear(&mut self) {
        self.pending.clear();
        self.dirty = true;
    }

    #[inline]
    fn cell_coords(&self, pos: Vec2) -> (usize, usize) {
        let max_coord = (GRID_DIM - 1) as isize;
        let cx = ((pos.x + self.half_extent) * self.inv_cell_size)
            .floor() as isize;
        let cy = ((pos.y + self.half_extent) * self.inv_cell_size)
            .floor() as isize;
        (
            cx.clamp(0, max_coord) as usize,
            cy.clamp(0, max_coord) as usize,
        )
    }

    #[inline]
    fn cell_bounds(&self, a: Vec2, b: Vec2) -> ((usize, usize), (usize, usize)) {
        let min_p = a.min(b);
        let max_p = a.max(b);
        (self.cell_coords(min_p), self.cell_coords(max_p))
    }

    /// Queues an entity at a single point position. Call `finalize()` before querying for CSR speed.
    #[inline]
    pub fn insert(&mut self, id: usize, pos: Vec2) {
        let (cx, cy) = self.cell_coords(pos);
        let cell_idx = (cy << GRID_SHIFT) | cx;
        self.pending.push((cell_idx as u16, id as u32));
        self.dirty = true;
    }

    /// Queues an entity into every cell overlapped by `[min_xz, max_xz]`.
    /// Ideal for static obstacle AABBs. Call `finalize()` after inserting all items.
    #[inline]
    pub fn insert_aabb(&mut self, id: usize, min_xz: Vec2, max_xz: Vec2) {
        let ((min_cx, min_cy), (max_cx, max_cy)) = self.cell_bounds(min_xz, max_xz);
        let id_u32 = id as u32;
        for cy in min_cy..=max_cy {
            let row = cy << GRID_SHIFT;
            for cx in min_cx..=max_cx {
                self.pending.push(((row | cx) as u16, id_u32));
            }
        }
        self.dirty = true;
    }

    /// Builds the contiguous CSR layout via linear O(N) counting sort.
    /// Performs zero heap allocations once `sorted_ids` capacity matches entity count.
    pub fn finalize(&mut self) {
        self.counts.fill(0);

        for &(cell, _) in &self.pending {
            self.counts[cell as usize] += 1;
        }

        let mut sum = 0u32;
        for i in 0..NUM_CELLS {
            self.offsets[i] = sum;
            sum += self.counts[i];
        }
        self.offsets[NUM_CELLS] = sum;

        let total = self.pending.len();
        self.sorted_ids.resize(total, 0);

        // Reuse `counts` as per-cell write cursors to avoid an extra 16 KB buffer.
        self.counts.copy_from_slice(&self.offsets[..NUM_CELLS]);
        for &(cell, id) in &self.pending {
            let c = cell as usize;
            let dst = self.counts[c] as usize;
            self.sorted_ids[dst] = id;
            self.counts[c] += 1;
        }

        self.dirty = false;
    }

    /// Zero-allocation callback iteration over all candidate IDs overlapping `[min_xz, max_xz]`.
    /// Note: multi-cell entities (inserted via `insert_aabb`) may be visited more than once.
    #[inline]
    pub fn for_each_in_aabb(&self, min_xz: Vec2, max_xz: Vec2, mut f: impl FnMut(usize)) {
        let ((min_cx, min_cy), (max_cx, max_cy)) = self.cell_bounds(min_xz, max_xz);

        if !self.dirty {
            for cy in min_cy..=max_cy {
                let row = cy << GRID_SHIFT;
                let start = self.offsets[row + min_cx] as usize;
                let end = self.offsets[row + max_cx + 1] as usize;
                for &id in &self.sorted_ids[start..end] {
                    f(id as usize);
                }
            }
        } else {
            // Safe fallback if a caller queries before calling `finalize()`.
            for &(cell, id) in &self.pending {
                let c = cell as usize;
                let cx = c & GRID_MASK;
                let cy = c >> GRID_SHIFT;
                if cx >= min_cx && cx <= max_cx && cy >= min_cy && cy <= max_cy {
                    f(id as usize);
                }
            }
        }
    }

    /// Zero-allocation callback iteration over all candidate IDs overlapping circle `(pos, radius)`.
    #[inline]
    pub fn for_each_in_radius(&self, pos: Vec2, radius: f32, f: impl FnMut(usize)) {
        let r = Vec2::splat(radius.max(0.0));
        self.for_each_in_aabb(pos - r, pos + r, f);
    }

    #[inline]
    fn query_aabb_into(&self, min_xz: Vec2, max_xz: Vec2, out: &mut Vec<usize>) {
        out.clear();
        let ((min_cx, min_cy), (max_cx, max_cy)) = self.cell_bounds(min_xz, max_xz);

        if !self.dirty {
            for cy in min_cy..=max_cy {
                let row = cy << GRID_SHIFT;
                let start = self.offsets[row + min_cx] as usize;
                let end = self.offsets[row + max_cx + 1] as usize;
                let slice = &self.sorted_ids[start..end];
                out.reserve(slice.len());
                for &id in slice {
                    out.push(id as usize);
                }
            }
        } else {
            for &(cell, id) in &self.pending {
                let c = cell as usize;
                let cx = c & GRID_MASK;
                let cy = c >> GRID_SHIFT;
                if cx >= min_cx && cx <= max_cx && cy >= min_cy && cy <= max_cy {
                    out.push(id as usize);
                }
            }
        }
    }

    /// Collects all entity IDs in cells overlapping the circle `(pos, radius)` into `out`.
    /// Clears `out` before appending. Callers should perform exact distance checks if needed.
    #[inline]
    pub fn query_radius(&self, pos: Vec2, radius: f32, out: &mut Vec<usize>) {
        let r = Vec2::splat(radius.max(0.0));
        self.query_aabb_into(pos - r, pos + r, out);
    }

    /// Collects all entity IDs in cells overlapped by the bounding box of segment `a..b` into `out`.
    /// Clears `out` before appending.
    #[inline]
    pub fn query_segment(&self, a: Vec2, b: Vec2, out: &mut Vec<usize>) {
        self.query_aabb_into(a, b, out);
    }
}
