//! Writes one frame (geometry, textures, instances and draw list) to disk so another renderer can
//! draw exactly the same picture. Console command `dumpscene DIR`; used by `bench/realmap`.

use std::fmt::Write as _;
use std::ops::Range;
use std::path::Path;

use super::*;
use crate::textures;

#[derive(Default)]
struct Dump {
    instances: Vec<InstanceRaw>,
    draws: String,
}

impl Dump {
    /// `list`: 0 = main pass, 1 = shadow casters, 2 = every submitted instance at full detail.
    fn draw(&mut self, list: u32, mesh_idx: usize, base_vertex: u32, range: Range<u32>, bucket: &[InstanceRaw]) {
        let first = self.instances.len();
        self.instances.extend_from_slice(bucket);
        let comma = if self.draws.is_empty() { "" } else { "," };
        write!(
            self.draws,
            "{comma}\n[{list},{mesh_idx},{base_vertex},{},{},{first},{}]",
            range.start,
            range.end - range.start,
            bucket.len()
        )
        .unwrap();
    }
}

impl Renderer {
    /// `meshes` are the ones given to `Renderer::new`. Must run after the batches of the frame are
    /// laid out.
    pub(super) fn dump_scene(&mut self, dir: &Path, meshes: &[OptimizedMesh]) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let vertices: Vec<Vertex> = meshes.iter().flat_map(|m| m.vertices.iter().copied()).collect();
        let indices: Vec<u16> = meshes.iter().flat_map(|m| m.indices.iter().copied()).collect();

        let mut out = Dump::default();
        let is_terrain = |i: usize| !self.arena.meshes[i].chunks.is_empty();
        for terrain in [false, true] {
            for b in self.draw_batches.iter().filter(|b| is_terrain(b.mesh_idx) == terrain) {
                let mesh = &self.arena.meshes[b.mesh_idx];
                let bucket = &self.pending_instances[b.mesh_idx][b.lod];
                if terrain {
                    let view = TerrainView { frustum: &self.frustum, eye: self.camera_pos, lod_slope: self.lod_slope, from2: 0.0, to2: f32::MAX };
                    visible_terrain_ranges(mesh, &view, |r| out.draw(0, b.mesh_idx, mesh.base_vertex(), r, bucket));
                } else {
                    out.draw(0, b.mesh_idx, mesh.base_vertex(), mesh.lods[b.lod].range.clone(), bucket);
                }
            }
        }
        for casters in [&self.dynamic_casters, &self.static_casters] {
            for (i, bucket) in casters.iter().enumerate().filter(|(_, b)| !b.is_empty()) {
                let mesh = &self.arena.meshes[i];
                out.draw(1, i, mesh.base_vertex(), mesh.shadow.clone(), bucket);
            }
        }
        let mut all = std::mem::take(&mut self.dump_all);
        all.sort_by_key(|(mesh, _)| *mesh);
        for group in all.chunk_by(|a, b| a.0 == b.0) {
            let mesh = &self.arena.meshes[group[0].0];
            let bucket: Vec<InstanceRaw> = group.iter().map(|(_, i)| *i).collect();
            out.draw(2, group[0].0, mesh.base_vertex(), mesh.lods[0].range.clone(), &bucket);
        }

        std::fs::write(dir.join("vertices.bin"), bytemuck::cast_slice(&vertices))?;
        std::fs::write(dir.join("indices.bin"), bytemuck::cast_slice(&indices))?;
        std::fs::write(dir.join("instances.bin"), bytemuck::cast_slice(&out.instances))?;
        std::fs::write(dir.join("textures.bin"), textures::albedo_roughness_level0())?;
        std::fs::write(dir.join("uniform.bin"), bytemuck::bytes_of(&self.uniform))?;
        std::fs::write(
            dir.join("scene.json"),
            format!(
                "{{\"width\":{},\"height\":{},\"texSize\":{},\"layers\":{},\"clear\":{:?},\n\"drawFields\":[\"list\",\"mesh\",\"baseVertex\",\"firstIndex\",\"indexCount\",\"firstInstance\",\"instanceCount\"],\n\"draws\":[{}\n]}}\n",
                self.size.0, self.size.1, textures::TEX_SIZE, textures::LAYER_COUNT, self.clear_color, out.draws
            ),
        )
    }
}
