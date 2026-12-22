//! Automatic index-only LODs: vertex clustering over the original vertex buffer, so a reduced
//! mesh costs a few KB of indices and no extra vertices.

use std::collections::{HashMap, HashSet};

use glam::Vec3;

use crate::engine::types::MeshData;

/// Snaps vertices to a uniform grid of `cell` meters and drops collapsed or duplicated
/// triangles. Animated parts never merge with each other. With `shading`, vertices only merge when they face the same axis and share a
/// material, which keeps flat faces and color blocks readable for the distant main pass.
pub fn cluster_indices(m: &MeshData, cell: f32, shading: bool) -> Vec<u16> {
    let mut reps: HashMap<(i32, i32, i32, i8, u16), u16> = HashMap::with_capacity(m.vertices.len() / 2);
    let remap: Vec<u16> = m
        .vertices
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let p = (Vec3::from_array(v.position) / cell).floor();
            let tag = if shading {
                let n = Vec3::new(v.normal[0] as f32, v.normal[1] as f32, v.normal[2] as f32);
                let a = n.abs();
                let axis = if a.x > a.y && a.x > a.z { 0 } else if a.y > a.z { 1 } else { 2 };
                (v.color[3] as u16) << 3 | (axis as u16) << 1 | (n[axis] < 0.0) as u16
            } else {
                0
            };
            *reps.entry((p.x as i32, p.y as i32, p.z as i32, v.normal[3], tag)).or_insert(i as u16)
        })
        .collect();
    let pos = |i: u16| Vec3::from_array(m.vertices[i as usize].position);
    let mut seen: HashSet<[u16; 3]> = HashSet::with_capacity(m.indices.len() / 6);
    let mut out = Vec::new();
    for t in m.indices.chunks_exact(3) {
        let t = [remap[t[0] as usize], remap[t[1] as usize], remap[t[2] as usize]];
        // Coincident representatives (split normals) also collapse the triangle.
        if (pos(t[1]) - pos(t[0])).cross(pos(t[2]) - pos(t[0])).length_squared() < 1e-12 {
            continue;
        }
        // Rotate the smallest index first: same winding, canonical key.
        let k = (0..3).min_by_key(|&k| t[k]).unwrap_or(0);
        let t = [t[k], t[(k + 1) % 3], t[(k + 2) % 3]];
        if seen.insert(t) {
            out.extend_from_slice(&t);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::mesh::build_all_meshes;
    use crate::engine::types::MeshId;

    #[test]
    fn clustering_reduces_heavy_props() {
        let meshes = build_all_meshes();
        for id in [MeshId::Sandbag, MeshId::Crate, MeshId::RuinWall, MeshId::Dropship, MeshId::AlienHiveSpire] {
            let m = &meshes[id as usize];
            let shadow = cluster_indices(m, 0.17, false);
            assert!(!shadow.is_empty() && shadow.len() * 5 < m.indices.len() * 3, "{id:?}: {} of {}", shadow.len(), m.indices.len());
            assert!(shadow.iter().all(|&i| (i as usize) < m.vertices.len()));
        }
    }
}
