use glam::Vec2;
use std::collections::HashMap;

/// Fast 2D XZ uniform spatial hash grid for O(1) neighbor insertion and radius queries.
#[derive(Clone, Debug)]
pub struct SpatialGrid {
    inv_cell_size: f32,
    cells: HashMap<(i32, i32), Vec<usize>>,
}

impl SpatialGrid {
    pub fn new(cell_size: f32) -> Self {
        let safe_size = cell_size.max(0.001);
        Self {
            inv_cell_size: 1.0 / safe_size,
            cells: HashMap::new(),
        }
    }

    /// Empties all cells while retaining bucket allocations for zero-churn frame rebuilds.
    pub fn clear(&mut self) {
        for bucket in self.cells.values_mut() {
            bucket.clear();
        }
    }

    #[inline]
    fn cell_coords(&self, pos: Vec2) -> (i32, i32) {
        (
            (pos.x * self.inv_cell_size).floor() as i32,
            (pos.y * self.inv_cell_size).floor() as i32,
        )
    }

    pub fn insert(&mut self, id: usize, pos: Vec2) {
        let key = self.cell_coords(pos);
        self.cells.entry(key).or_default().push(id);
    }

    /// Collects all entity IDs in cells overlapping the circle `(pos, radius)` into `out`.
    /// Clears `out` before appending. Callers should perform exact distance checks if needed.
    pub fn query_radius(&self, pos: Vec2, radius: f32, out: &mut Vec<usize>) {
        out.clear();
        let r = radius.max(0.0);
        let (min_x, min_y) = self.cell_coords(pos - Vec2::splat(r));
        let (max_x, max_y) = self.cell_coords(pos + Vec2::splat(r));

        for cy in min_y..=max_y {
            for cx in min_x..=max_x {
                if let Some(bucket) = self.cells.get(&(cx, cy)) {
                    out.extend_from_slice(bucket);
                }
            }
        }
    }
}
