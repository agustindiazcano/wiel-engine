//! Optional exact compaction of prepared rigid environment geometry.
//!
//! This is deliberately a post-optimization pass: the LOD and shadow
//! index streams are already selected, so no triangle or error changes.
use std::collections::HashMap;
use std::mem::size_of;

use super::{MeshKind, OptimizedMesh};
use crate::types::Vertex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompactError {
    UnsupportedMesh,
    TooManyVertices,
    IndexOutOfBounds,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExactCompaction {
    pub vertices_before: usize,
    pub vertices_after: usize,
    pub vertex_bytes_saved: usize,
}

/// Collapse bit-identical packed vertices in a rigid environment prop. This
/// is opt-in for callers preparing static scene assets; it is not called by
/// `optimize` or the renderer. Keep the first instance of each vertex in the
/// existing fetch order and preserve every index stream's triangle order,
/// length, range and error. Normals, color, material, and the fourth normal
/// byte are all part of the key; there is no fuzzy position weld.
/// Unreferenced vertices are retained unless they duplicate another vertex,
/// so the source bounding box is unchanged.
///
/// Invalid indices or unsupported geometry are rejected before mutation.
pub fn compact_exact_static_vertices(mesh: &mut OptimizedMesh) -> Result<ExactCompaction, CompactError> {
    if mesh.traits.kind != MeshKind::Static || mesh.traits.water {
        return Err(CompactError::UnsupportedMesh);
    }
    let n = mesh.vertices.len();
    if n > u16::MAX as usize + 1 {
        return Err(CompactError::TooManyVertices);
    }
    if mesh.indices.iter().any(|&i| i as usize >= n) {
        return Err(CompactError::IndexOutOfBounds);
    }

    // Vertex is a padding-free POD with twenty bytes. Hashing all five
    // words preserves exact bit identity (including signed zero).
    let mut lookup = HashMap::<[u32; 5], u16>::with_capacity(n);
    let mut vertices = Vec::<Vertex>::with_capacity(n);
    let mut remap = Vec::<u16>::with_capacity(n);
    for v in &mesh.vertices {
        let key: [u32; 5] = bytemuck::cast(*v);
        let i = *lookup.entry(key).or_insert_with(|| {
            let id = vertices.len() as u16; // checked source count <= 65536
            vertices.push(*v);
            id
        });
        remap.push(i);
    }
    let count = vertices.len();
    if count != n {
        for i in &mut mesh.indices {
            *i = remap[*i as usize];
        }
        vertices.shrink_to_fit();
        mesh.vertices = vertices;
    }
    Ok(ExactCompaction {
        vertices_before: n,
        vertices_after: count,
        vertex_bytes_saved: (n - count) * size_of::<Vertex>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{Lod, MeshTraits};
    use crate::types::{MAT_STONE, MAT_WOOD};

    fn make(vertices: Vec<Vertex>, indices: Vec<u16>) -> OptimizedMesh {
        let end = indices.len() as u32;
        OptimizedMesh {
            traits: MeshTraits::default(),
            vertices,
            indices,
            lods: vec![Lod { range: 0..end/2, error: 0.0 }],
            shadow: Lod { range: end/2..end, error: 0.08 },
            chunks: Vec::new(),
        }
    }

    fn v(x: f32) -> Vertex {
        Vertex::pack_full([x, 0.0, 0.0], [0.0, 1.0, 0.0], [0.28, 0.26, 0.23], 0, MAT_STONE)
    }

    fn expanded(m: &OptimizedMesh) -> Vec<[u32; 5]> {
        m.indices.iter().map(|i| bytemuck::cast(m.vertices[*i as usize])).collect()
    }

    #[test]
    fn exact_attributes_only_and_preserve_streams() {
        let a = v(0.0);
        let mut b = a;
        b.color[3] = MAT_WOOD;
        let mut c = a;
        c.normal[2] = 1;
        let mut d = a;
        d.normal[3] = 1;
        let mut e = a;
        e.color[1] += 1;
        let mut f = a;
        f.position[0] = -0.0;
        let mut m = make(vec![a,b,c,d,e,f,a,c,e,v(100.)], vec![0,6,1,2,7,3,3,4,8,8,5,0]);
        let before = expanded(&m);
        let lod = m.lods[0].range.clone();
        let shadow = m.shadow.range.clone();
        let stats = compact_exact_static_vertices(&mut m).unwrap();
        assert_eq!(stats, ExactCompaction { vertices_before: 10, vertices_after: 7, vertex_bytes_saved: 60 });
        assert_eq!(before, expanded(&m));
        assert_eq!(m.lods[0].range, lod);
        assert_eq!(m.shadow.range, shadow);
        assert_eq!(m.shadow.error, 0.08);
        assert!(m.vertices.iter().any(|x| x.position[0] == 100.));
        assert_eq!(compact_exact_static_vertices(&mut m).unwrap().vertex_bytes_saved, 0);
    }

    #[test]
    fn max_u16_range_and_failure_leave_inputs_intact() {
        let mut m = make((0..=65535).map(|x| v(x as f32)).collect(), vec![0,1,65535,65535,1,2]);
        let before = expanded(&m);
        assert_eq!(compact_exact_static_vertices(&mut m).unwrap().vertices_after,65536);
        assert_eq!(before,expanded(&m));
        m.indices[0] = 65535;
        m.vertices.pop();
        let ind = m.indices.clone();
        let raw:Vec<[u32;5]> = m.vertices.iter().map(|v|bytemuck::cast(*v)).collect();
        assert_eq!(compact_exact_static_vertices(&mut m), Err(CompactError::IndexOutOfBounds));
        assert_eq!(m.indices,ind);
        assert_eq!(raw,m.vertices.iter().map(|v|bytemuck::cast(*v)).collect::<Vec<[u32;5]>>());

        m.traits.water = true;
        assert_eq!(compact_exact_static_vertices(&mut m), Err(CompactError::UnsupportedMesh));
    }

    #[test]
    fn empty_and_above_capacity() {
        let mut m = make(vec![],vec![]);
        assert_eq!(compact_exact_static_vertices(&mut m).unwrap().vertices_after,0);
        let mut over = make(vec![v(0.0);65537],vec![0,0,0]);
        assert_eq!(compact_exact_static_vertices(&mut over), Err(CompactError::TooManyVertices));
        assert_eq!(over.vertices.len(),65537);
    }
}
