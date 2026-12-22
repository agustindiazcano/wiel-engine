//! Mesh registry shared by Wiel and Three.js: index 0 = sphere, 1 = cube, 2.. = production engine
//! meshes in `MeshId` order (mesh index = MeshId as usize + 2).
use crate::engine::types::MeshData;

pub const ENGINE_BASE: usize = 2;

pub fn build() -> Vec<MeshData> {
    let mut v = vec![crate::geom::sphere(24, 16), crate::geom::cube()];
    v.extend(crate::engine::mesh::build_all_meshes());
    v
}
