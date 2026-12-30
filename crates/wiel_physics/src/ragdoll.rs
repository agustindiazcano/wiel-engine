//! 8-wide SoA ragdoll batch layout and step parameters shared between Rust and
//! `csrc/phys/phys_ragdoll.h`.

use glam::Vec3;

pub const LIMBS: usize = 13;
pub const LINKS: usize = 34;
/// Points on a side of the ground patch each ragdoll carries, how many go in a meter, and the
/// boxes it can touch in a step. Must match `WK_PATCH`, `WK_PER_METER`, and `WK_NEAR` in
/// `csrc/wiel_kernels.h`.
pub const PATCH: usize = 13;
pub const PER_METER: f32 = 2.0;
pub const NEAR: usize = 8;
/// A sentinel box position that no body touches.
pub const NOWHERE: Vec3 = Vec3::splat(1e5);

/// Eight 13-point ragdoll bodies in SoA layout. Mirrors `WkRagdoll8` in `csrc/wiel_kernels.h`.
#[repr(C)]
#[derive(Clone)]
pub struct Batch {
    pub pos: [[[f32; 8]; 3]; LIMBS],
    pub vel: [[[f32; 8]; 3]; LIMBS],
    pub least: [[f32; 8]; LINKS],
    pub most: [[f32; 8]; LINKS],
    pub awake: [f32; 8],
    pub speed: [f32; 8],
    pub size: [f32; 8],
    pub corner: [[f32; 8]; 2],
    pub ground: [[f32; 8]; PATCH * PATCH],
    pub lo: [[[f32; 8]; 3]; NEAR],
    pub hi: [[[f32; 8]; 3]; NEAR],
    pub boxes: u32,
}

impl Batch {
    pub const EMPTY: Self = Self {
        pos: [[[0.0; 8]; 3]; LIMBS],
        vel: [[[0.0; 8]; 3]; LIMBS],
        least: [[0.0; 8]; LINKS],
        most: [[f32::MAX; 8]; LINKS],
        awake: [0.0; 8],
        speed: [0.0; 8],
        size: [1.0; 8],
        corner: [[0.0; 8]; 2],
        ground: [[0.0; 8]; PATCH * PATCH],
        lo: [[[NOWHERE.x; 8]; 3]; NEAR],
        hi: [[[NOWHERE.x; 8]; 3]; NEAR],
        boxes: 0,
    };

    /// Whether the number of boxes is within the limit that the C17 kernel walks.
    pub fn fits(&self) -> bool {
        self.boxes as usize <= NEAR
    }

    /// Ground height of lane `k` at `(x, z)` and its slopes along `x` and `z`.
    pub fn ground_at(&self, k: usize, x: f32, z: f32) -> (f32, f32, f32) {
        let cell = |v: f32| {
            let v = (v * PER_METER).clamp(0.0, (PATCH - 1) as f32);
            let i = (v as usize).min(PATCH - 2);
            (i, v - i as f32)
        };
        let ((i, s), (j, t)) = (cell(x - self.corner[0][k]), cell(z - self.corner[1][k]));
        let at = |i: usize, j: usize| self.ground[j * PATCH + i][k];
        let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1));
        let both = a - b + d - c;
        (
            a + (b - a) * s + (c - a) * t + both * s * t,
            (b - a + both * t) * PER_METER,
            (c - a + both * s) * PER_METER,
        )
    }

    pub fn box_of(&self, n: usize, k: usize) -> (Vec3, Vec3) {
        let at = |b: &[[f32; 8]; 3]| Vec3::new(b[0][k], b[1][k], b[2][k]);
        (at(&self.lo[n]), at(&self.hi[n]))
    }

    pub fn set_box(&mut self, n: usize, k: usize, (lo, hi): (Vec3, Vec3)) {
        for a in 0..3 {
            (self.lo[n][a][k], self.hi[n][a][k]) = (lo[a], hi[a]);
        }
    }
}

/// Extract lane `k` from a `LIMBS`-length SoA position/velocity array.
pub fn take(of: &[[[f32; 8]; 3]; LIMBS], k: usize) -> [Vec3; LIMBS] {
    std::array::from_fn(|i| Vec3::new(of[i][0][k], of[i][1][k], of[i][2][k]))
}

/// Write lane `k` into a `LIMBS`-length SoA position/velocity array.
pub fn put(of: &mut [[[f32; 8]; 3]; LIMBS], k: usize, v: &[Vec3; LIMBS]) {
    for (to, v) in of.iter_mut().zip(v) {
        (to[0][k], to[1][k], to[2][k]) = (v.x, v.y, v.z);
    }
}

/// Step parameters for `wk_ragdoll_step`. Mirrors `WkRagdollStep` in `csrc/wiel_kernels.h`.
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct Motion {
    pub dt: f32,
    pub substeps: u32,
    pub gravity: f32,
    pub friction: f32,
    pub air_drag: f32,
    pub half: f32,
    pub max_speed: f32,
}
