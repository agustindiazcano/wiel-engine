//! Geometry arena: every mesh shares one vertex buffer and one `u16` index buffer, so a pass
//! binds them once and each draw only selects an index range and a base vertex.

use std::ops::Range;

use glam::Vec3;
use wgpu::util::DeviceExt;

use crate::mesh::{Chunk, Lod, MeshTraits, OptimizedMesh};
use crate::types::Vertex;

/// One mesh inside the arena. All index ranges are absolute.
pub struct GpuMesh {
    pub(crate) surfaces: Vec<Vec<[Vec3; 3]>>,
    pub traits: MeshTraits,
    /// Level 0 is the full mesh. Errors never decrease along the chain.
    pub lods: Vec<Lod>,
    pub shadow: Range<u32>,
    /// Terrain tiles, empty for every other mesh.
    pub chunks: Vec<Chunk>,
    /// Terrain tiles drawn only at full detail, because their vertices changed (`shape_chunk`).
    whole: Vec<bool>,
    /// Bounding radius around the box center, in object space.
    pub radius: f32,
    base_vertex: u32,
    /// Vertices of the mesh.
    count: u32,
    /// Lowest and highest corner of the box, in object space.
    pub(crate) bounds: [Vec3; 2],
    /// Meters that the wind may move it (`apply_wind` in vs_static.wgsl).
    pub(crate) sway: f32,
}

// Cache a few large, rigid triangles from each actual draw range at upload time.
// Never infer coverage from a collider, a different LOD or a shadow proxy.
fn surfaces(mesh: &OptimizedMesh) -> Vec<Vec<[Vec3; 3]>> {
    use crate::mesh::MeshKind;
    if mesh.traits.water || !matches!(mesh.traits.kind, MeshKind::Static | MeshKind::Thin | MeshKind::Full) {
        return Vec::new();
    }
    mesh.lods.iter().map(|lod| {
        let mut best = Vec::new();
        let mut scores = [0.0; 8];
        for t in mesh.indices[lod.range.start as usize..lod.range.end as usize].chunks_exact(3) {
            let vertices = [0, 1, 2].map(|i| &mesh.vertices[t[i] as usize]);
            if vertices.iter().any(|v| v.normal[3] != 0 || matches!(v.color[3], crate::types::MAT_WATER | crate::types::MAT_GLASS)) {
                continue;
            }
            let tri = vertices.map(|v| Vec3::from_array(v.position));
            let [a, b, c] = tri;
            let score = (b - a).cross(c - a).length_squared();
            if score < 1.0 || score <= scores[7] { continue; }
            let slot = scores.partition_point(|&s| s >= score);
            scores.copy_within(slot..7, slot + 1);
            scores[slot] = score;
            if best.len() == 8 { best.pop(); }
            best.insert(slot, tri);
        }
        best
    }).collect()
}

impl GpuMesh {
    pub fn base_vertex(&self) -> u32 {
        self.base_vertex
    }

    /// Whether terrain tile `k` leaves out its simpler levels.
    pub fn is_whole(&self, k: usize) -> bool {
        self.whole.get(k).is_some_and(|w| *w)
    }

    /// New box of terrain tile `k`, and whether it leaves out its simpler levels: they skip vertices, and with them
    /// what was written there.
    pub(crate) fn shape_chunk(&mut self, k: usize, min: Vec3, max: Vec3, whole: bool) {
        let Some(c) = self.chunks.get_mut(k) else { return };
        (c.min, c.max) = (min, max);
        self.whole[k] = whole;
        self.bounds = [self.bounds[0].min(min), self.bounds[1].max(max)];
        self.radius = (self.bounds[1] - self.bounds[0]).length() * 0.5;
    }
}

pub struct GeometryArena {
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    pub meshes: Vec<GpuMesh>,
    /// Old GL adapters cannot offset indices: the vertex buffer is re-sliced per draw instead.
    has_base_vertex: bool,
}

impl GeometryArena {
    pub fn new(device: &wgpu::Device, meshes: &[OptimizedMesh], has_base_vertex: bool) -> Self {
        let mut vertices: Vec<Vertex> = Vec::with_capacity(meshes.iter().map(|m| m.vertices.len()).sum());
        let mut indices: Vec<u16> = Vec::with_capacity(meshes.iter().map(|m| m.indices.len()).sum::<usize>() + 1);
        let meshes = meshes
            .iter()
            .map(|m| {
                let base_vertex = vertices.len() as u32;
                let first = indices.len() as u32;
                vertices.extend_from_slice(&m.vertices);
                indices.extend_from_slice(&m.indices);
                let absolute = |lod: &Lod| Lod { range: lod.range.start + first..lod.range.end + first, error: lod.error };
                let (lo, hi) = m.vertices.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), v| {
                    let p = Vec3::from_array(v.position);
                    (lo.min(p), hi.max(p))
                });
                GpuMesh {
                    surfaces: surfaces(m),
                    traits: m.traits,
                    radius: (hi - lo).length() * 0.5,
                    lods: m.lods.iter().map(absolute).collect(),
                    shadow: absolute(&m.shadow).range,
                    chunks: m
                        .chunks
                        .iter()
                        .map(|c| Chunk { lods: c.lods.iter().map(absolute).collect(), ..*c })
                        .collect(),
                    whole: vec![false; m.chunks.len()],
                    count: m.vertices.len() as u32,
                    base_vertex,
                    bounds: [lo, hi],
                    sway: if m.vertices.iter().any(|v| v.normal[3] > 0) { 0.19 } else { 0.0 },
                }
            })
            .collect();
        // Empty buffers cannot be bound, and a scene may start without meshes.
        if vertices.is_empty() {
            vertices.push(bytemuck::Zeroable::zeroed());
            indices.push(0);
        }
        // Buffer sizes must be multiples of 4 bytes.
        if indices.len() % 2 == 1 {
            indices.push(0);
        }
        let buffer = |label, contents: &[u8], usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage })
        };
        Self {
            vertex_buffer: buffer("geometry_vertices", bytemuck::cast_slice(&vertices), wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST),
            index_buffer: buffer("geometry_indices", bytemuck::cast_slice(&indices), wgpu::BufferUsages::INDEX),
            meshes,
            has_base_vertex,
        }
    }

    /// Writes vertices over those of `mesh`, from its vertex `first` on. Whatever does not fit is left out.
    pub fn write_vertices(&self, queue: &wgpu::Queue, mesh: usize, first: u32, vertices: &[Vertex]) {
        let Some(m) = self.meshes.get(mesh) else { return };
        let fits = (m.count.saturating_sub(first) as usize).min(vertices.len());
        if fits > 0 {
            let at = (m.base_vertex + first) as u64 * std::mem::size_of::<Vertex>() as u64;
            queue.write_buffer(&self.vertex_buffer, at, crate::uploads::payload(crate::uploads::Kind::Buffer, bytemuck::cast_slice(&vertices[..fits])));
        }
    }

    /// Bytes of both buffers.
    pub fn bytes(&self) -> u64 {
        self.vertex_buffer.size() + self.index_buffer.size()
    }

    pub fn has_base_vertex(&self) -> bool {
        self.has_base_vertex
    }

    /// Binds vertex slot 0 and the index buffer for a whole pass.
    pub fn bind(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint16);
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, mesh: &GpuMesh, indices: Range<u32>, instances: Range<u32>) {
        if self.has_base_vertex {
            pass.draw_indexed(indices, mesh.base_vertex as i32, instances);
        } else {
            let offset = mesh.base_vertex as u64 * std::mem::size_of::<Vertex>() as u64;
            pass.set_vertex_buffer(0, self.vertex_buffer.slice(offset..));
            pass.draw_indexed(indices, 0, instances);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chunk_that_changes_is_drawn_whole_and_the_box_of_the_mesh_holds_it() {
        let chunk = || Chunk { min: Vec3::ZERO, max: Vec3::ONE, lods: Vec::new() };
        let mut mesh = GpuMesh {
            surfaces: Vec::new(),
            traits: Default::default(),
            lods: Vec::new(),
            shadow: 0..0,
            chunks: vec![chunk(), chunk()],
            whole: vec![false; 2],
            radius: 0.0,
            base_vertex: 0,
            count: 0,
            bounds: [Vec3::ZERO, Vec3::ONE],
            sway: 0.0,
        };
        let low = Vec3::new(0.0, -3.0, 0.0);
        mesh.shape_chunk(1, low, Vec3::ONE, true);
        assert!(mesh.is_whole(1) && !mesh.is_whole(0));
        assert_eq!(mesh.chunks[1].min, low);
        assert_eq!(mesh.bounds, [low, Vec3::ONE]);
        assert!(mesh.radius >= (Vec3::ONE - low).length() * 0.5);
        mesh.shape_chunk(1, Vec3::ZERO, Vec3::ONE, false);
        assert!(!mesh.is_whole(1));
        // One that does not exist changes nothing
        mesh.shape_chunk(9, low, low, true);
        assert!(!mesh.is_whole(9));
    }
}
