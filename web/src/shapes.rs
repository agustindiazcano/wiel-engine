//! Meshes made from the calls of a page: basic shapes, raw arrays, terrain and `.glb` files.

use std::collections::HashMap;

use wiel_engine::glam::{Mat3, Mat4, Quat, Vec3};
use wiel_engine::mesh::builder::{mul_rgb, srgb, v3, MeshBuilder, Rgb};
use wiel_engine::mesh::grid::grid;
use wiel_engine::mesh::{optimize, MeshKind, MeshTraits, OptimizedMesh};
use wiel_engine::types::*;

/// Largest number of vertices that one mesh can index.
const MAX_VERTS: usize = u16::MAX as usize - 3;

pub fn material(name: &str) -> Result<u8, String> {
    Ok(match name {
        "plain" => MAT_PLAIN,
        "terrain" => MAT_TERRAIN,
        "stone" => MAT_STONE,
        "wood" => MAT_WOOD,
        "cloth" => MAT_CLOTH,
        "paint" => MAT_PAINT,
        "concrete" => MAT_CONCRETE,
        "foliage" => MAT_FOLIAGE,
        "skin" => MAT_SKIN,
        "metal" => MAT_GUNMETAL,
        "bark" => MAT_BARK,
        "rock" => MAT_ROCK,
        "camo" => MAT_CAMO,
        "snow" => MAT_SNOW,
        "ice" => MAT_ICE,
        "glow" => MAT_GLOW,
        "water" => MAT_WATER,
        "seabed" => MAT_SEABED,
        _ => return Err(format!("unknown material \"{name}\"")),
    })
}

fn done(data: MeshData, mat: u8) -> OptimizedMesh {
    let water = mat == MAT_WATER;
    let kind = if water || mat == MAT_SEABED { MeshKind::Full } else { MeshKind::Static };
    // Lamps would only shade what they light.
    let casts_shadow = !matches!(mat, MAT_WATER | MAT_SEABED | MAT_GLOW);
    optimize(data, MeshTraits { kind, casts_shadow, water, ..Default::default() })
}

pub fn cuboid(size: Vec3, bevel: f32, mat: u8, col: [f32; 3]) -> OptimizedMesh {
    let mut b = MeshBuilder::new(mat);
    let col = srgb(col[0], col[1], col[2]);
    if bevel > 0.0 {
        b.rbox(Vec3::ZERO, size, bevel.min(size.min_element() * 0.49), col);
    } else {
        b.bx(Vec3::ZERO, size, col);
    }
    done(b.finish_raw(), mat)
}

pub fn sphere(radius: f32, segments: usize, mat: u8, col: [f32; 3]) -> OptimizedMesh {
    let mut b = MeshBuilder::new(mat);
    b.blob(Vec3::ZERO, Vec3::splat(radius), 2.0, Quat::IDENTITY, segments.clamp(6, 96), srgb(col[0], col[1], col[2]));
    done(b.finish_raw(), mat)
}

/// Cylinder or cone around Y, centered at the origin.
pub fn cylinder(bottom: f32, top: f32, height: f32, sides: usize, mat: u8, col: [f32; 3]) -> OptimizedMesh {
    let mut b = MeshBuilder::new(mat);
    let h = Vec3::Y * height * 0.5;
    b.cyl(-h, h, bottom, top.max(1e-3), sides.clamp(3, 128), srgb(col[0], col[1], col[2]));
    done(b.finish_raw(), mat)
}

/// Square on the ground, split so that lighting and fog stay smooth.
pub fn plane(size: f32, mat: u8, col: [f32; 3]) -> OptimizedMesh {
    const N: usize = 24;
    let mut b = MeshBuilder::new(mat);
    let step = size / N as f32;
    let col = srgb(col[0], col[1], col[2]);
    let at = |i: usize, j: usize| v3(i as f32 * step - size * 0.5, 0.0, j as f32 * step - size * 0.5);
    for i in 0..N {
        for j in 0..N {
            b.quad([at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)], col, Vec3::Y);
        }
    }
    let water = mat == MAT_WATER;
    optimize(b.finish_raw(), MeshTraits { kind: MeshKind::Full, casts_shadow: false, water, ..Default::default() })
}

/// `heights` has `side * side` samples, row by row along +X and then +Z.
pub fn terrain(size: f32, side: usize, heights: &[f32], mat: u8, col: [f32; 3]) -> Result<OptimizedMesh, String> {
    if side < 2 || heights.len() != side * side {
        return Err(format!("terrain needs side * side heights, got {} for side {side}", heights.len()));
    }
    let sample = |x: f32, z: f32| {
        let to = |v: f32| ((v / size + 0.5) * (side - 1) as f32).clamp(0.0, (side - 1) as f32);
        let (u, w) = (to(x), to(z));
        let (i, j) = ((u as usize).min(side - 2), (w as usize).min(side - 2));
        let (a, b) = (u - i as f32, w - j as f32);
        let h = |i: usize, j: usize| heights[j * side + i];
        let (p, q) = (h(i, j) * (1.0 - a) + h(i + 1, j) * a, h(i, j + 1) * (1.0 - a) + h(i + 1, j + 1) * a);
        p * (1.0 - b) + q * b
    };
    let base = srgb(col[0], col[1], col[2]);
    let data = grid(size, mat, sample, |_, _, _, n| mul_rgb(base, 0.72 + 0.28 * n.y));
    Ok(optimize(data, MeshTraits { kind: MeshKind::Terrain, casts_shadow: false, ..Default::default() }))
}

/// Triangles on their way to one or more meshes: 16-bit indices bound the size of each.
pub struct Soup {
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub colors: Vec<Rgb>,
    pub indices: Vec<u32>,
}

impl Soup {
    /// Area-weighted normals for sources that bring none.
    pub fn compute_normals(&mut self) {
        self.normals = vec![Vec3::ZERO; self.positions.len()];
        for t in self.indices.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| self.positions[i as usize]);
            let n = (b - a).cross(c - a);
            t.iter().for_each(|&i| self.normals[i as usize] += n);
        }
        self.normals.iter_mut().for_each(|n| *n = n.normalize_or(Vec3::Y));
    }

    pub fn build(&self, mat: u8) -> Vec<OptimizedMesh> {
        let mut out = Vec::new();
        let mut remap: HashMap<u32, u16> = HashMap::new();
        let mut part = MeshData { vertices: Vec::new(), indices: Vec::new() };
        for t in self.indices.chunks_exact(3) {
            if part.vertices.len() + 3 > MAX_VERTS {
                out.push(done(std::mem::replace(&mut part, MeshData { vertices: Vec::new(), indices: Vec::new() }), mat));
                remap.clear();
            }
            for &i in t {
                let k = i as usize;
                let slot = *remap.entry(i).or_insert_with(|| {
                    part.vertices.push(Vertex::pack_full(self.positions[k].to_array(), self.normals[k].to_array(), self.colors[k], 0, mat));
                    (part.vertices.len() - 1) as u16
                });
                part.indices.push(slot);
            }
        }
        if !part.indices.is_empty() {
            out.push(done(part, mat));
        }
        out
    }
}

/// Every mesh of the default scene, in world space, with vertex colors and base color factors.
/// Images are not read yet.
pub fn glb(bytes: &[u8], mat: u8) -> Result<Vec<OptimizedMesh>, String> {
    let file = gltf::Gltf::from_slice(bytes).map_err(|e| e.to_string())?;
    let blob = file.blob.as_deref().ok_or("only binary .glb files with embedded data are supported")?;
    let mut soup = Soup { positions: Vec::new(), normals: Vec::new(), colors: Vec::new(), indices: Vec::new() };
    let scene = file.default_scene().or_else(|| file.scenes().next()).ok_or("the file has no scene")?;
    let mut stack: Vec<(gltf::Node<'_>, Mat4)> = scene.nodes().map(|n| (n, Mat4::IDENTITY)).collect();
    while let Some((node, parent)) = stack.pop() {
        let world = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        stack.extend(node.children().map(|c| (c, world)));
        let Some(mesh) = node.mesh() else { continue };
        let turn = Mat3::from_mat4(world).inverse().transpose();
        let mirrored = world.determinant() < 0.0;
        for prim in mesh.primitives().filter(|p| p.mode() == gltf::mesh::Mode::Triangles) {
            let reader = prim.reader(|b| (b.index() == 0).then_some(blob));
            let Some(positions) = reader.read_positions() else { continue };
            let first = soup.positions.len();
            soup.positions.extend(positions.map(|p| world.transform_point3(Vec3::from(p))));
            let count = soup.positions.len() - first;
            let start = soup.indices.len();
            match reader.read_indices() {
                Some(i) => soup.indices.extend(i.into_u32().map(|i| i + first as u32)),
                None => soup.indices.extend(first as u32..(first + count / 3 * 3) as u32),
            }
            if soup.indices[start..].iter().any(|&i| i as usize >= first + count) {
                return Err("index out of range".into());
            }
            if mirrored {
                soup.indices[start..].chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
            }
            match reader.read_normals() {
                Some(n) => soup.normals.extend(n.map(|n| (turn * Vec3::from(n)).normalize_or(Vec3::Y))),
                None => {
                    let mut own = Soup {
                        positions: soup.positions[first..].to_vec(),
                        normals: Vec::new(),
                        colors: Vec::new(),
                        indices: soup.indices[start..].iter().map(|i| i - first as u32).collect(),
                    };
                    own.compute_normals();
                    soup.normals.extend(own.normals);
                }
            }
            let [r, g, b, _] = prim.material().pbr_metallic_roughness().base_color_factor();
            match reader.read_colors(0) {
                Some(c) => soup.colors.extend(c.into_rgb_f32().map(|c| [c[0] * r, c[1] * g, c[2] * b])),
                None => soup.colors.extend(std::iter::repeat_n([r, g, b], count)),
            }
            // Accessors of different lengths would leave the arrays out of step.
            soup.normals.resize(first + count, Vec3::Y);
            soup.colors.resize(first + count, [1.0; 3]);
        }
    }
    if soup.indices.is_empty() {
        return Err("the file has no triangles".into());
    }
    Ok(soup.build(mat))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_have_the_size_they_were_asked_for() {
        let bounds = |m: &OptimizedMesh| m.vertices.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), v| (lo.min(v.position.into()), hi.max(v.position.into())));
        let (lo, hi) = bounds(&cuboid(Vec3::new(2.0, 1.0, 3.0), 0.05, MAT_WOOD, [0.5; 3]));
        assert!((hi - lo).abs_diff_eq(Vec3::new(2.0, 1.0, 3.0), 1e-3), "{lo} {hi}");
        let (lo, hi) = bounds(&sphere(1.5, 24, MAT_PLAIN, [0.5; 3]));
        assert!((hi - lo).abs_diff_eq(Vec3::splat(3.0), 0.05), "{lo} {hi}");
        let (lo, hi) = bounds(&cylinder(1.0, 0.0, 4.0, 24, MAT_PLAIN, [0.5; 3]));
        assert!((lo.y + 2.0).abs() < 1e-3 && (hi.y - 2.0).abs() < 1e-3);
    }

    #[test]
    fn terrain_follows_its_heights() {
        let side = 33;
        let heights: Vec<f32> = (0..side * side).map(|k| (k % side) as f32 * 0.5).collect();
        let m = terrain(64.0, side, &heights, MAT_TERRAIN, [0.4; 3]).unwrap();
        for v in &m.vertices {
            let want = (v.position[0] / 64.0 + 0.5) * 32.0 * 0.5;
            assert!((v.position[1] - want).abs() < 1e-2, "{:?}", v.position);
        }
        assert!(terrain(10.0, 4, &[0.0; 3], MAT_TERRAIN, [0.4; 3]).is_err());
    }

    #[test]
    fn large_geometry_is_split_without_losing_triangles() {
        let n = 90_000u32;
        let mut s = Soup {
            positions: (0..n).map(|i| Vec3::new((i % 300) as f32, (i % 7) as f32, (i / 300) as f32)).collect(),
            normals: vec![],
            colors: vec![[0.5; 3]; n as usize],
            indices: (0..n).collect(),
        };
        s.compute_normals();
        let parts = s.build(MAT_PLAIN);
        assert!(parts.len() > 1);
        assert_eq!(parts.iter().map(|m| m.lods[0].range.len()).sum::<usize>(), n as usize);
    }

    #[test]
    fn bad_input_is_an_error() {
        assert!(glb(b"not a glb", MAT_PLAIN).is_err());
        assert!(material("cheese").is_err());
    }
}
