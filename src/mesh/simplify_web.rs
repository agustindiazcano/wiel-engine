//! Stand-in for `meshopt`, which is C++, in browser builds. Nothing is simplified or reordered
//! here: `optimize` then builds the detail levels with its own vertex clustering.

use std::ops::BitOr;

#[derive(Copy, Clone)]
pub struct SimplifyOptions;

#[allow(non_upper_case_globals)]
impl SimplifyOptions {
    pub const ErrorAbsolute: Self = Self;
    pub const LockBorder: Self = Self;
    pub const Permissive: Self = Self;
    pub const Prune: Self = Self;
    pub const Sparse: Self = Self;
}

impl BitOr for SimplifyOptions {
    type Output = Self;

    fn bitor(self, _: Self) -> Self {
        self
    }
}

#[derive(Copy, Clone)]
pub enum SimplifyVertex {
    None,
    Protect,
}

pub struct VertexDataAdapter<'a>(std::marker::PhantomData<&'a [u8]>);

impl<'a> VertexDataAdapter<'a> {
    pub fn new(_: &'a [u8], _: usize, _: usize) -> Result<Self, ()> {
        Ok(Self(std::marker::PhantomData))
    }
}

pub fn optimize_vertex_cache_in_place(_: &mut [u32], _: usize) {}

pub fn optimize_overdraw_in_place(_: &mut [u32], _: &VertexDataAdapter<'_>, _: f32) {}

#[allow(clippy::too_many_arguments)]
pub fn simplify_with_attributes_and_locks(
    indices: &[u32],
    _: &VertexDataAdapter<'_>,
    _: &[f32],
    _: &[f32],
    _: usize,
    _: &[SimplifyVertex],
    _: usize,
    _: f32,
    _: SimplifyOptions,
    error: Option<&mut f32>,
) -> Vec<u32> {
    simplify(indices, &VertexDataAdapter(std::marker::PhantomData), 0, 0.0, SimplifyOptions, error)
}

pub fn simplify(indices: &[u32], _: &VertexDataAdapter<'_>, _: usize, _: f32, _: SimplifyOptions, error: Option<&mut f32>) -> Vec<u32> {
    if let Some(e) = error {
        *e = 0.0;
    }
    indices.to_vec()
}
