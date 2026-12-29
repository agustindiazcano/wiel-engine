//! glTF import.
//!
//! A node called `<name>` or `<name>.part<N>` provides the mesh `<name>`, where `N` is the GPU
//! animation bone. Vertices are read in mesh space: node transforms only assemble the figure for
//! external viewers. Material names map to `MAT_*` layers up to the first dot.

use crate::types::*;

fn material_id(name: &str) -> Option<u8> {
    Some(match name.split('.').next()? {
        "stone" => MAT_STONE,
        "wood" => MAT_WOOD,
        "cloth" => MAT_CLOTH,
        "plain" => MAT_PLAIN,
        "paint" => MAT_PAINT,
        "concrete" => MAT_CONCRETE,
        "resin" => MAT_RESIN,
        "skin" => MAT_SKIN,
        "gunmetal" => MAT_GUNMETAL,
        "rock" => MAT_ROCK,
        "camo" => MAT_CAMO,
        "chitin" => MAT_CHITIN,
        "snow" => MAT_SNOW,
        "ice" => MAT_ICE,
        _ => return None,
    })
}

/// Appends every node of a `.glb` that `slot` knows by name to that position of `out`.
pub fn load_glb(bytes: &[u8], slot: impl Fn(&str) -> Option<usize>, out: &mut [Option<MeshData>]) -> Result<(), String> {
    let glb = ::gltf::Gltf::from_slice(bytes).map_err(|e| e.to_string())?;
    let blob = glb.blob.as_deref().ok_or("missing binary chunk")?;
    for node in glb.nodes() {
        let (Some(name), Some(mesh)) = (node.name(), node.mesh()) else { continue };
        let (base, part) = match name.split_once(".part") {
            Some((base, n)) => (base, n.parse::<i8>().map_err(|_| format!("{name}: bad part id"))?),
            None => (name, 0),
        };
        // Other names are viewer-only duplicates.
        let Some(id) = slot(base) else { continue };
        let data = out[id].get_or_insert_with(|| MeshData { vertices: Vec::new(), indices: Vec::new() });
        for prim in mesh.primitives() {
            let mat = prim.material().name().and_then(material_id).ok_or_else(|| format!("{name}: unknown material"))?;
            let reader = prim.reader(|_| Some(blob));
            let positions = reader.read_positions().ok_or_else(|| format!("{name}: no positions"))?;
            let normals = reader.read_normals().ok_or_else(|| format!("{name}: no normals"))?;
            let colors = reader.read_colors(0).ok_or_else(|| format!("{name}: no colors"))?.into_rgb_f32();
            let indices = reader.read_indices().ok_or_else(|| format!("{name}: no indices"))?.into_u32();
            let first = data.vertices.len();
            data.vertices.extend(positions.zip(normals).zip(colors).map(|((p, n), c)| Vertex::pack_full(p, n, c, part, mat)));
            if data.vertices.len() > u16::MAX as usize {
                return Err(format!("{name}: exceeds u16 indices"));
            }
            data.indices.extend(indices.map(|i| (first + i as usize) as u16));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_input_is_rejected() {
        assert!(load_glb(b"not a glb", |_| Some(0), &mut [None]).is_err());
        assert!(load_glb(b"glTF\x02\0\0\0\xff\0\0\0", |_| Some(0), &mut [None]).is_err());
        assert_eq!(material_id("paint.drum"), Some(MAT_PAINT));
        assert_eq!(material_id("velvet"), None);
    }
}
