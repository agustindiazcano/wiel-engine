//! Detail levels of the real meshes.

use std::collections::HashSet;

use super::build_all_meshes;
use toaster_engine::mesh::grid::{CHUNKS, CHUNK_QUADS};
use toaster_engine::mesh::{Lod, OptimizedMesh, MAX_LODS};
use crate::game::ids::MeshId;

fn all_lods(m: &OptimizedMesh) -> impl Iterator<Item = &Lod> {
    m.lods.iter().chain([&m.shadow]).chain(m.chunks.iter().flat_map(|c| &c.lods))
}

fn triangles<'a>(m: &'a OptimizedMesh, lod: &Lod) -> impl Iterator<Item = &'a [u16]> {
    m.indices[lod.range.start as usize..lod.range.end as usize].chunks_exact(3)
}

#[test]
fn lod_chains_are_valid() {
    for (id, m) in build_all_meshes().iter().enumerate() {
        for lod in all_lods(m) {
            assert!(!lod.range.is_empty() && lod.range.len() % 3 == 0, "mesh {id}: bad range");
            assert!(triangles(m, lod).flatten().all(|&i| (i as usize) < m.vertices.len()), "mesh {id}");
        }
        let chains = m.chunks.iter().map(|c| &c.lods).chain([&m.lods]);
        for chain in chains {
            assert!(chain.len() <= MAX_LODS && chain[0].error == 0.0);
            for w in chain.windows(2) {
                assert!(w[1].range.len() < w[0].range.len(), "mesh {id}: level does not shrink");
                assert!(w[1].error >= w[0].error, "mesh {id}: error decreases");
            }
        }
    }
}

#[test]
fn creature_triangles_stay_within_one_part() {
    let meshes = build_all_meshes();
    for id in [MeshId::ZombieLod, MeshId::XenomorphLod, MeshId::ZombieUnified, MeshId::XenomorphUnified, MeshId::Raptor, MeshId::Rex, MeshId::Squid, MeshId::Android, MeshId::Juggernaut, MeshId::Sentinel, MeshId::Walker] {
        let m = &meshes[id as usize];
        for lod in all_lods(m) {
            for t in triangles(m, lod) {
                let part = |k: usize| m.vertices[t[k] as usize].normal[3];
                assert!(part(0) == part(1) && part(0) == part(2), "{id:?} mixes parts");
            }
        }
    }
}

#[test]
fn terrain_chunk_borders_survive_every_level() {
    let meshes = build_all_meshes();
    for id in [MeshId::Terrain, MeshId::TerrainAlien, MeshId::TerrainWaste, MeshId::TerrainRefinery, MeshId::TerrainJungle, MeshId::TerrainIce, MeshId::FortressIsle] {
        let m = &meshes[id as usize];
        assert_eq!(m.chunks.len(), CHUNKS * CHUNKS);
        for chunk in &m.chunks {
            let eps = 1e-3;
            let on_border = |i: &u16| {
                let p = m.vertices[*i as usize].position;
                p[0] < chunk.min.x + eps || p[0] > chunk.max.x - eps || p[2] < chunk.min.z + eps || p[2] > chunk.max.z - eps
            };
            let border = |lod: &Lod| triangles(m, lod).flatten().copied().filter(on_border).collect::<HashSet<u16>>();
            let full = border(&chunk.lods[0]);
            assert_eq!(full.len(), 4 * CHUNK_QUADS);
            assert!(chunk.lods.len() >= 3, "{id:?}: terrain needs coarse levels");
            assert!(chunk.lods.iter().all(|l| border(l) == full), "{id:?} cracks");
        }
    }
}

#[test]
fn heavy_props_reduce() {
    let meshes = build_all_meshes();
    for id in [MeshId::Sandbag, MeshId::Crate, MeshId::RuinWall, MeshId::HouseWall, MeshId::Dropship, MeshId::AlienHiveSpire] {
        let m = &meshes[id as usize];
        let full = m.lods[0].range.len();
        let coarsest = m.lods.last().expect("level 0").range.len();
        assert!(coarsest * 4 < full, "{id:?}: coarsest {} of {}", coarsest / 3, full / 3);
        assert!(m.shadow.range.len() * 2 < full, "{id:?}: shadow {} of {}", m.shadow.range.len() / 3, full / 3);
    }
}

/// `cargo test lod_table -- --nocapture` prints triangles and error (cm) per level.
#[test]
fn lod_table() {
    for (id, m) in build_all_meshes().iter().enumerate() {
        let cell = |l: &Lod| format!("{:6}/{:<5.1}", l.range.len() / 3, l.error * 100.0);
        let levels: Vec<String> = m.lods.iter().map(cell).collect();
        println!("mesh {id:2} shadow {} lods {}", cell(&m.shadow), levels.join(" "));
        if !m.chunks.is_empty() {
            for l in 0..MAX_LODS {
                let found: Vec<&Lod> = m.chunks.iter().filter_map(|c| c.lods.get(l)).collect();
                if found.is_empty() {
                    continue;
                }
                let tris: usize = found.iter().map(|l| l.range.len() / 3).sum();
                let worst = found.iter().map(|l| l.error).fold(0.0, f32::max);
                let mean = found.iter().map(|l| l.error).sum::<f32>() / found.len() as f32;
                println!("    chunk level {l}: {} chunks {tris} tris err mean {:.1} max {:.1} cm", found.len(), mean * 100.0, worst * 100.0);
            }
        }
    }
}
