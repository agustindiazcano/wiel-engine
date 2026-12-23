//! Terrain grid, laid out in chunks that are culled and simplified on their own.

use glam::Vec3;

use super::builder::Rgb;
use crate::engine::types::{MeshData, Vertex};

/// Chunk rows per side and grid quads per chunk side.
pub const CHUNKS: usize = 10;
pub const CHUNK_QUADS: usize = 16;

/// 160 x 160 quads over `size` meters, for a mesh of `MeshKind::Terrain`. Indices are grouped by
/// chunk (row-major). Vertex colors carry the macro ground variation; the tiled material carries
/// everything below 3 m. `color` receives the position and the normal.
pub fn grid(size: f32, mat: u8, height: fn(f32, f32) -> f32, color: impl Fn(f32, f32, f32, Vec3) -> Rgb) -> MeshData {
    let n = CHUNKS * CHUNK_QUADS;
    let step = size / n as f32;
    let eps = 0.5_f32;
    let mut vertices = Vec::with_capacity((n + 1) * (n + 1));
    for gz in 0..=n {
        let z = -size * 0.5 + gz as f32 * step;
        for gx in 0..=n {
            let x = -size * 0.5 + gx as f32 * step;
            let y = height(x, z);
            let normal = Vec3::new(
                height(x - eps, z) - height(x + eps, z),
                2.0 * eps,
                height(x, z - eps) - height(x, z + eps),
            )
            .normalize();
            vertices.push(Vertex::pack_full([x, y, z], normal.to_array(), color(x, y, z, normal), 0, mat));
        }
    }
    let mut indices = Vec::with_capacity(n * n * 6);
    let stride = (n + 1) as u16;
    let q = CHUNK_QUADS as u16;
    for chunk in 0..(CHUNKS * CHUNKS) as u16 {
        let (cx, cz) = (chunk % CHUNKS as u16 * q, chunk / CHUNKS as u16 * q);
        for k in 0..q * q {
            let i00 = (cz + k / q) * stride + cx + k % q;
            let (i10, i01, i11) = (i00 + 1, i00 + stride, i00 + stride + 1);
            indices.extend_from_slice(&[i00, i01, i11, i00, i11, i10]);
        }
    }
    MeshData { vertices, indices }
}
