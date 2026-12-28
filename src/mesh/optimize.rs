//! Offline mesh optimization at start-up: error-driven LOD chains, a welded shadow level and
//! GPU-friendly index and vertex order. Every level indexes the same vertex buffer.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use glam::Vec3;

use super::grid::{CHUNKS, CHUNK_QUADS};
#[cfg(target_arch = "wasm32")]
use super::simplify_web as meshopt;
use crate::types::{MeshData, MeshIndex, Vertex};
use meshopt::{SimplifyOptions, SimplifyVertex, VertexDataAdapter};

/// Detail levels per mesh, the full mesh included.
pub const MAX_LODS: usize = 5;

/// Triangle ratio each level aims for, relative to the previous one.
const LEVEL_RATIO: f32 = 0.45;
/// A level must shrink below this fraction of the previous one to be kept.
const MIN_SHRINK: f32 = 0.8;
/// Coarsest allowed geometric error, as a fraction of the largest mesh dimension.
const MAX_REL_ERROR: f32 = 0.12;
/// Normal weight of the quadric error. Lower values dent ribbed barrels and drop crate planks.
const NORMAL_WEIGHT: f32 = 0.25;
const COLOR_WEIGHT: f32 = 0.05;
/// Noisy organic growth tolerates far more normal deviation than manufactured props, but its baked
/// occlusion must survive: losing it shows as dark patches.
const ORGANIC_NORMAL_WEIGHT: f32 = 0.05;
const ORGANIC_COLOR_WEIGHT: f32 = 0.18;
/// Soldier parts and weapons: a few instances whose silhouette and camouflage carry the figure.
const SMALL_MESH: f32 = 1.0;
const SMALL_NORMAL_WEIGHT: f32 = 2.0;
const SMALL_COLOR_WEIGHT: f32 = 0.3;
/// Terrain colors carry roads and craters, so they weigh more than on props.
const TERRAIN_NORMAL_WEIGHT: f32 = 0.05;
const TERRAIN_COLOR_WEIGHT: f32 = 0.8;
/// Cumulative triangle ratios of the terrain chunk levels.
const TERRAIN_RATIOS: [f32; 2] = [0.40, 0.18];
/// Shadow level error: one shadow texel, less for creatures (thin limbs).
const SHADOW_ERROR: f32 = 0.08;
const CREATURE_SHADOW_ERROR: f32 = 0.05;
/// Clustering cell of the shadow fallback, in multiples of the shadow error.
const SHADOW_CELL_RATIO: f32 = 2.125;
/// Clustering cells (meters) tried when quadric simplification stalls.
const CELLS: [f32; 8] = [0.02, 0.035, 0.05, 0.08, 0.12, 0.18, 0.26, 0.36];
/// Grass levels: keep every n-th blade, with the error that detail loss is worth.
const GRASS_LEVELS: [(usize, f32); 2] = [(2, 0.05), (4, 0.12)];
/// Indices of one double-sided blade.
const BLADE: usize = 6;
/// Meshes with more indices build each level from the previous one in the browser, where they load
/// while a page waits.
const CHAINED_INDICES: usize = 15_000;
/// Levels below this index count are not worth a draw.
const MIN_INDICES: usize = 36;

/// Index range of one detail level and its object-space error in meters.
#[derive(Clone, Debug, Default)]
pub struct Lod {
    pub range: Range<u32>,
    pub error: f32,
}

/// One frustum-culled terrain tile with its own levels and bounds.
#[derive(Clone, Debug, Default)]
pub struct Chunk {
    pub lods: Vec<Lod>,
    pub min: Vec3,
    pub max: Vec3,
}

pub struct OptimizedMesh {
    pub traits: MeshTraits,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u16>,
    /// Level 0 is the full mesh. Errors never decrease along the chain.
    pub lods: Vec<Lod>,
    pub shadow: Lod,
    /// Terrain only; `lods` then holds the full-detail range.
    pub chunks: Vec<Chunk>,
}

/// How the levels of a mesh are built and drawn.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum MeshKind {
    /// Rigid prop.
    #[default]
    Static,
    /// Rigid, but too thin for topology-breaking fallbacks.
    Thin,
    /// Modelled creature LOD: `normal[3]` is the animated part id and parts never merge.
    Creature,
    /// Keeps only level 0 and its full mesh as caster.
    Full,
    Grass,
    /// Built by `grid`: split in chunks with their own bounds and levels, drawn last.
    Terrain,
}

/// What the renderer has to know about a mesh besides its triangles.
#[derive(Copy, Clone, Debug)]
pub struct MeshTraits {
    pub kind: MeshKind,
    /// Noisy organic surface: normals may deviate much more than on manufactured props.
    pub organic: bool,
    pub casts_shadow: bool,
    /// Blended after everything opaque (`MAT_WATER`, `MAT_GLASS`).
    pub water: bool,
    /// Cheaper mesh that casts the shadow of this one.
    pub shadow_mesh: Option<MeshIndex>,
}

impl Default for MeshTraits {
    fn default() -> Self {
        Self { kind: MeshKind::Static, organic: false, casts_shadow: true, water: false, shadow_mesh: None }
    }
}

/// Levels of one mesh, collected as `u32` lists before they are ordered and concatenated.
type Level = (Vec<u32>, f32);

/// Builds the LOD chain of a mesh and reorders indices and vertices for the GPU.
pub fn optimize(mesh: MeshData, traits: MeshTraits) -> OptimizedMesh {
    let kind = traits.kind;
    let base: Vec<u32> = mesh.indices.iter().map(|&i| i as u32).collect();
    let mut ctx = Ctx::new(&mesh.vertices);
    if traits.organic {
        ctx.weights = (ORGANIC_NORMAL_WEIGHT, ORGANIC_COLOR_WEIGHT);
    } else if kind != MeshKind::Creature && ctx.extent(&base) < SMALL_MESH {
        ctx.weights = (SMALL_NORMAL_WEIGHT, SMALL_COLOR_WEIGHT);
    }

    if kind == MeshKind::Terrain {
        return terrain(&ctx, &base, traits);
    }

    let levels = match kind {
        MeshKind::Static | MeshKind::Thin => ctx.chain(&base, kind == MeshKind::Thin),
        MeshKind::Creature => ctx.creature_chain(&base),
        MeshKind::Grass => grass_chain(&base),
        MeshKind::Full | MeshKind::Terrain => vec![(base.clone(), 0.0)],
    };
    let shadow = match kind {
        MeshKind::Static | MeshKind::Thin => ctx.shadow(&base, SHADOW_ERROR),
        MeshKind::Creature => ctx.shadow(&base, CREATURE_SHADOW_ERROR),
        _ => (base.clone(), 0.0),
    };

    let mut all = Vec::new();
    let mut push = |(mut level, error): Level| {
        ctx.reorder(&mut level);
        let start = all.len() as u32;
        all.extend_from_slice(&level);
        Lod { range: start..all.len() as u32, error }
    };
    let lods: Vec<Lod> = levels.into_iter().map(&mut push).collect();
    let shadow = push(shadow);
    let (vertices, indices) = fetch_order(&mesh.vertices, &all);
    OptimizedMesh { traits, vertices, indices, lods, shadow, chunks: Vec::new() }
}

/// Orders vertices by first use (level 0 first), keeping every range valid.
fn fetch_order(vertices: &[Vertex], indices: &[u32]) -> (Vec<Vertex>, Vec<u16>) {
    let mut remap = vec![u32::MAX; vertices.len()];
    let mut out = Vec::with_capacity(vertices.len());
    let indices = indices
        .iter()
        .map(|&i| {
            let slot = &mut remap[i as usize];
            if *slot == u32::MAX {
                *slot = out.len() as u32;
                out.push(vertices[i as usize]);
            }
            *slot as u16
        })
        .collect();
    (out, indices)
}

fn grass_chain(base: &[u32]) -> Vec<Level> {
    let mut levels = vec![(base.to_vec(), 0.0)];
    for (step, error) in GRASS_LEVELS {
        let blades = base.chunks_exact(BLADE).step_by(step).flatten().copied().collect();
        levels.push((blades, error));
    }
    levels
}

fn terrain(ctx: &Ctx, base: &[u32], traits: MeshTraits) -> OptimizedMesh {
    let per_chunk = CHUNK_QUADS * CHUNK_QUADS * 6;
    let mut per_level: Vec<Vec<Level>> = Vec::with_capacity(CHUNKS * CHUNKS);
    for chunk in base.chunks_exact(per_chunk) {
        let mut levels = vec![(chunk.to_vec(), 0.0f32)];
        for ratio in TERRAIN_RATIOS {
            let target = (per_chunk as f32 * ratio) as usize / 3 * 3;
            let options = SimplifyOptions::LockBorder | SimplifyOptions::Sparse | SimplifyOptions::ErrorAbsolute;
            let attributes = (TERRAIN_NORMAL_WEIGHT, TERRAIN_COLOR_WEIGHT);
            let (level, error) = ctx.quadric(chunk, target, f32::MAX, attributes, options);
            let (prev, prev_error) = levels.last().expect("level 0");
            if level.len() as f32 <= prev.len() as f32 * MIN_SHRINK {
                let error = error.max(*prev_error);
                levels.push((level, error));
            }
        }
        per_level.push(levels);
    }

    let mut chunks: Vec<Chunk> = per_level
        .iter()
        .map(|levels| {
            let (min, max) = levels[0].0.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), &i| {
                let p = ctx.pos(i);
                (lo.min(p), hi.max(p))
            });
            Chunk { lods: Vec::with_capacity(levels.len()), min, max }
        })
        .collect();

    // Level by level across chunks, so neighbors at the same level merge into one draw.
    let mut all = Vec::new();
    for l in 0..=TERRAIN_RATIOS.len() {
        for (chunk, levels) in chunks.iter_mut().zip(&per_level) {
            let Some((level, error)) = levels.get(l) else { continue };
            let mut level = level.clone();
            ctx.reorder(&mut level);
            let start = all.len() as u32;
            all.extend_from_slice(&level);
            chunk.lods.push(Lod { range: start..all.len() as u32, error: *error });
        }
    }
    let (vertices, indices) = fetch_order(ctx.vertices, &all);
    let full = Lod { range: 0..base.len() as u32, error: 0.0 };
    OptimizedMesh { traits, vertices, indices, lods: vec![full.clone()], shadow: full, chunks }
}

struct Ctx<'a> {
    vertices: &'a [Vertex],
    /// Normal and perceptual color of every vertex, six floats each.
    attributes: Vec<f32>,
    /// Vertices whose position is shared with another material.
    locks: Vec<SimplifyVertex>,
    /// Normal and color weights of the quadric error.
    weights: (f32, f32),
}

fn position_key(v: &Vertex) -> [u32; 3] {
    v.position.map(f32::to_bits)
}

impl<'a> Ctx<'a> {
    fn new(vertices: &'a [Vertex]) -> Self {
        let mut attributes = Vec::with_capacity(vertices.len() * 6);
        let mut materials: HashMap<[u32; 3], (u8, bool)> = HashMap::with_capacity(vertices.len());
        for v in vertices {
            attributes.extend([0, 1, 2].map(|k| v.normal[k] as f32 / 127.0));
            attributes.extend([0, 1, 2].map(|k| (v.color[k] as f32 / 255.0).powf(1.0 / 2.2)));
            let entry = materials.entry(position_key(v)).or_insert((v.color[3], false));
            entry.1 |= entry.0 != v.color[3];
        }
        let locks = vertices
            .iter()
            .map(|v| if materials[&position_key(v)].1 { SimplifyVertex::Protect } else { SimplifyVertex::None })
            .collect();
        Self { vertices, attributes, locks, weights: (NORMAL_WEIGHT, COLOR_WEIGHT) }
    }

    fn adapter(&self) -> VertexDataAdapter<'_> {
        VertexDataAdapter::new(bytemuck::cast_slice(self.vertices), std::mem::size_of::<Vertex>(), 0)
            .expect("vertex layout")
    }

    fn pos(&self, i: u32) -> Vec3 {
        Vec3::from_array(self.vertices[i as usize].position)
    }

    fn extent(&self, indices: &[u32]) -> f32 {
        let (lo, hi) = indices.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), &i| (lo.min(self.pos(i)), hi.max(self.pos(i))));
        (hi - lo).max_element()
    }

    /// Vertex cache, then overdraw order.
    fn reorder(&self, indices: &mut [u32]) {
        if indices.is_empty() {
            return;
        }
        meshopt::optimize_vertex_cache_in_place(indices, self.vertices.len());
        meshopt::optimize_overdraw_in_place(indices, &self.adapter(), 1.05);
    }

    /// Attribute-aware quadric simplification; returns the absolute error in meters.
    fn quadric(&self, indices: &[u32], target: usize, max_error: f32, weights: (f32, f32), options: SimplifyOptions) -> Level {
        let (n, c) = weights;
        let mut error = 0.0;
        let out = meshopt::simplify_with_attributes_and_locks(
            indices,
            &self.adapter(),
            &self.attributes,
            &[n, n, n, c, c, c],
            6 * std::mem::size_of::<f32>(),
            &self.locks,
            target.min(indices.len()),
            max_error,
            options,
            Some(&mut error),
        );
        (out, error)
    }

    /// The best level of at most `limit` indices, or `None` when nothing reaches it. Quadric errors
    /// include the weighted normal and color deviation.
    fn reduce(&self, base: &[u32], target: usize, limit: usize, thin: bool) -> Option<Level> {
        let max_error = self.extent(base) * MAX_REL_ERROR;
        let options = SimplifyOptions::ErrorAbsolute | SimplifyOptions::Prune | SimplifyOptions::Permissive;
        let quadric = self.quadric(base, target, max_error, self.weights, options);
        let fits = |l: &Level| l.0.len() >= MIN_INDICES && l.0.len() <= limit;
        if fits(&quadric) && quadric.0.len() <= target + target / 4 {
            return Some(quadric);
        }
        // Stalled: compare with vertex clustering. It ignores attributes, so charge it the cell
        // diagonal, the farthest a vertex can move.
        let clustered = (!thin)
            .then(|| {
                CELLS.iter().filter(|&&cell| cell <= max_error).find_map(|&cell| {
                    let out = cluster_indices(self.vertices, base, cell, true);
                    let level = (out, cell * 3f32.sqrt());
                    (level.0.len() <= target + target / 4).then_some(level)
                })
            })
            .flatten()
            .filter(fits);
        match (Some(quadric).filter(fits), clustered) {
            // Prefer the smaller error per removed triangle.
            (Some(q), Some(c)) => Some(if q.1 * q.0.len() as f32 <= c.1 * c.0.len() as f32 { q } else { c }),
            (q, c) => q.or(c),
        }
    }

    fn chain(&self, base: &[u32], thin: bool) -> Vec<Level> {
        let mut levels = vec![(base.to_vec(), 0.0f32)];
        let mut goal = base.len() as f32;
        while levels.len() < MAX_LODS {
            goal *= LEVEL_RATIO;
            let (prev, prev_error) = levels.last().expect("level 0");
            let limit = (prev.len() as f32 * MIN_SHRINK) as usize;
            let target = (goal.min(prev.len() as f32 * LEVEL_RATIO) as usize / 3 * 3).max(MIN_INDICES);
            let (from, spent) = if cfg!(target_arch = "wasm32") && prev.len() > CHAINED_INDICES { (prev.as_slice(), *prev_error) } else { (base, 0.0) };
            let Some((level, error)) = self.reduce(from, target, limit, thin) else { break };
            let error = (error + spent).max(*prev_error);
            levels.push((level, error));
        }
        levels
    }

    /// Like `chain`, but each animated part is simplified on its own.
    fn creature_chain(&self, base: &[u32]) -> Vec<Level> {
        let mut parts: std::collections::BTreeMap<i8, Vec<u32>> = Default::default();
        for t in base.chunks_exact(3) {
            parts.entry(self.vertices[t[0] as usize].normal[3]).or_default().extend_from_slice(t);
        }
        let mut levels = vec![(base.to_vec(), 0.0f32)];
        let mut ratio = 1.0;
        while levels.len() < MAX_LODS {
            ratio *= LEVEL_RATIO;
            let mut level = Vec::new();
            let mut error = levels.last().expect("level 0").1;
            for part in parts.values() {
                let target = ((part.len() as f32 * ratio) as usize / 3 * 3).max(12);
                let options = SimplifyOptions::ErrorAbsolute | SimplifyOptions::Permissive;
                let max_error = self.extent(part) * 0.5;
                let (out, e) = self.quadric(part, target, max_error, self.weights, options);
                error = error.max(e);
                level.extend(out);
            }
            if level.len() as f32 > levels.last().expect("level 0").0.len() as f32 * MIN_SHRINK {
                break;
            }
            levels.push((level, error));
        }
        levels
    }

    /// Positions welded per part, attributes ignored: the caster only needs the silhouette.
    fn shadow(&self, base: &[u32], error: f32) -> Level {
        let mut reps: HashMap<([u32; 3], i8), u32> = HashMap::with_capacity(self.vertices.len());
        let welded: Vec<u32> = base
            .iter()
            .map(|&i| {
                let v = &self.vertices[i as usize];
                let part = if v.color[3] == crate::types::MAT_FOLIAGE { 0 } else { v.normal[3] };
                *reps.entry((position_key(v), part)).or_insert(i)
            })
            .collect();
        let mut reached = 0.0;
        let options = SimplifyOptions::ErrorAbsolute | SimplifyOptions::Prune;
        let simplified = meshopt::simplify(&welded, &self.adapter(), 0, error, options, Some(&mut reached));
        // Many small closed shells stall the simplifier. Clustering still merges those, with a larger
        // error, so it only wins when it saves a quarter of the triangles.
        let clustered = cluster_indices(self.vertices, base, error * SHADOW_CELL_RATIO, false);
        let usable = |l: &[u32]| l.len() >= MIN_INDICES;
        if usable(&clustered) && (!usable(&simplified) || clustered.len() * 4 < simplified.len() * 3) {
            (clustered, error * SHADOW_CELL_RATIO)
        } else if usable(&simplified) {
            (simplified, reached)
        } else {
            (welded, 0.0)
        }
    }
}

/// Snaps vertices to a uniform grid of `cell` meters and drops collapsed or duplicated
/// triangles. Animated parts never merge with each other. With `shading`, vertices only merge
/// when they face the same axis and share a material, which keeps flat faces and color blocks
/// readable.
pub fn cluster_indices(vertices: &[Vertex], indices: &[u32], cell: f32, shading: bool) -> Vec<u32> {
    let mut reps: HashMap<(i32, i32, i32, i8, u16), u32> = HashMap::with_capacity(vertices.len() / 2);
    let mut representative = |i: u32| {
        let v = &vertices[i as usize];
        let p = (Vec3::from_array(v.position) / cell).floor();
        let tag = if shading {
            let n = Vec3::new(v.normal[0] as f32, v.normal[1] as f32, v.normal[2] as f32);
            let a = n.abs();
            let axis = if a.x > a.y && a.x > a.z { 0 } else if a.y > a.z { 1 } else { 2 };
            (v.color[3] as u16) << 3 | (axis as u16) << 1 | (n[axis] < 0.0) as u16
        } else {
            0
        };
        *reps.entry((p.x as i32, p.y as i32, p.z as i32, v.normal[3], tag)).or_insert(i)
    };
    let pos = |i: u32| Vec3::from_array(vertices[i as usize].position);
    let mut seen: HashSet<[u32; 3]> = HashSet::with_capacity(indices.len() / 6);
    let mut out = Vec::new();
    for t in indices.chunks_exact(3) {
        let t = [representative(t[0]), representative(t[1]), representative(t[2])];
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
    use crate::mesh::builder::{v3, MeshBuilder};
    use crate::mesh::grid::grid;

    fn check(m: &OptimizedMesh) {
        for chain in m.chunks.iter().map(|c| &c.lods).chain([&m.lods]) {
            assert!(chain.len() <= MAX_LODS && chain[0].error == 0.0);
            for w in chain.windows(2) {
                assert!(w[1].range.len() < w[0].range.len(), "level does not shrink");
                assert!(w[1].error >= w[0].error, "error decreases");
            }
        }
        assert!(m.indices.iter().all(|&i| (i as usize) < m.vertices.len()));
    }

    #[test]
    fn props_get_a_chain_and_a_shadow_level() {
        let mut b = MeshBuilder::new(crate::types::MAT_PAINT);
        b.rbox(v3(0.0, 1.0, 0.0), v3(2.0, 2.0, 2.0), 0.1, [0.5; 3]);
        b.blob(v3(0.0, 2.5, 0.0), v3(0.8, 0.8, 0.8), 1.0, glam::Quat::IDENTITY, 24, [0.5; 3]);
        let m = optimize(b.finish(), MeshTraits::default());
        check(&m);
        assert!(m.lods.len() > 1 && m.chunks.is_empty() && !m.shadow.range.is_empty());
    }

    #[test]
    fn terrain_is_split_in_chunks() {
        let hills = grid(100.0, 0, |x, z| (x * 0.1).sin() * (z * 0.1).cos(), |_, y, _, _| [0.3, 0.4 + y * 0.1, 0.2]);
        let m = optimize(hills, MeshTraits { kind: MeshKind::Terrain, casts_shadow: false, ..Default::default() });
        check(&m);
        assert_eq!(m.chunks.len(), CHUNKS * CHUNKS);
    }

    /// Largest distance from the vertices of the full mesh to the surface of a level.
    fn deviation(vertices: &[Vertex], full: &[u32], level: &[u32]) -> f32 {
        let pos = |i: u32| Vec3::from_array(vertices[i as usize].position);
        let to_triangle = |p: Vec3, a: Vec3, b: Vec3, c: Vec3| {
            let on_edge = |a: Vec3, b: Vec3| p.distance(a + (b - a) * ((p - a).dot(b - a) / (b - a).length_squared().max(1e-20)).clamp(0.0, 1.0));
            let n = (b - a).cross(c - a).normalize_or_zero();
            let inside = [(a, b), (b, c), (c, a)].iter().all(|&(a, b)| (b - a).cross(p - a).dot(n) >= 0.0);
            if inside && n != Vec3::ZERO { (p - a).dot(n).abs() } else { on_edge(a, b).min(on_edge(b, c)).min(on_edge(c, a)) }
        };
        let used: HashSet<u32> = full.iter().copied().collect();
        used.iter()
            .map(|&i| level.chunks_exact(3).map(|t| to_triangle(pos(i), pos(t[0]), pos(t[1]), pos(t[2]))).fold(f32::MAX, f32::min))
            .fold(0.0, f32::max)
    }

    /// The Rust simplifier of the browser builds stays close to the C++ one.
    #[test]
    fn web_simplifier_keeps_up_with_meshopt() {
        use crate::mesh::simplify_web as web;
        let mut shapes: Vec<(&str, MeshData)> = Vec::new();
        let mut add = |name, make: &dyn Fn(&mut MeshBuilder)| {
            let mut b = MeshBuilder::new(crate::types::MAT_PAINT);
            make(&mut b);
            shapes.push((name, b.finish()));
        };
        add("ball", &|b| b.blob(Vec3::ZERO, Vec3::splat(1.0), 2.0, glam::Quat::IDENTITY, 24, [0.5; 3]));
        add("crate and ball", &|b| {
            b.rbox(v3(0.0, 1.0, 0.0), v3(2.0, 2.0, 2.0), 0.1, [0.5; 3]);
            b.blob(v3(0.0, 2.5, 0.0), v3(0.8, 0.8, 0.8), 1.0, glam::Quat::IDENTITY, 24, [0.5; 3]);
        });
        add("cylinder", &|b| b.cyl(v3(0.0, -2.0, 0.0), v3(0.0, 2.0, 0.0), 1.0, 0.7, 32, [0.5; 3]));
        for (name, m) in &shapes {
            let base: Vec<u32> = m.indices.iter().map(|&i| i as u32).collect();
            let ctx = Ctx::new(&m.vertices);
            let bytes: &[u8] = bytemuck::cast_slice(&m.vertices);
            let adapter = web::VertexDataAdapter::new(bytes, std::mem::size_of::<Vertex>(), 0).unwrap();
            let (n, c) = ctx.weights;
            let max_error = ctx.extent(&base) * MAX_REL_ERROR;
            for ratio in [0.45f32, 0.2, 0.09] {
                let target = (base.len() as f32 * ratio) as usize / 3 * 3;
                let options = SimplifyOptions::ErrorAbsolute | SimplifyOptions::Prune | SimplifyOptions::Permissive;
                let (cpp, cpp_error) = ctx.quadric(&base, target, max_error, ctx.weights, options);
                let mut error = 0.0;
                let options = web::SimplifyOptions::Prune | web::SimplifyOptions::Permissive;
                let out = web::simplify_with_attributes_and_locks(&base, &adapter, &ctx.attributes, &[n, n, n, c, c, c], 24, &[], target, max_error, options, Some(&mut error));
                assert!(out.len() as f32 <= cpp.len() as f32 * 1.2, "{name} at {target}: {} indices, meshopt {}", out.len(), cpp.len());
                assert!(error <= cpp_error * 1.25 + 1e-3, "{name} at {target}: error {error}, meshopt {cpp_error}");
                let (real, cpp_real) = (deviation(&m.vertices, &base, &out), deviation(&m.vertices, &base, &cpp));
                assert!(real <= cpp_real * 1.25 + 1e-3, "{name} at {target}: {real} m off, meshopt {cpp_real}");
            }
        }
    }

    #[test]
    fn web_simplifier_respects_borders_and_materials() {
        use crate::mesh::simplify_web as web;
        const N: u32 = 16;
        let at = |i: u32, j: u32| [i as f32, ((i * j) as f32 * 0.1).sin() * 0.05, j as f32];
        let mut m = MeshData { vertices: Vec::new(), indices: Vec::new() };
        // Two materials that meet along a diagonal staircase.
        for (i, j) in (0..N).flat_map(|i| (0..N).map(move |j| (i, j))) {
            let mat = if i < j { crate::types::MAT_WOOD } else { crate::types::MAT_ROCK };
            let first = m.vertices.len() as u16;
            m.vertices.extend([at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)].map(|p| Vertex::pack_full(p, [0.0, 1.0, 0.0], [0.5; 3], 0, mat)));
            m.indices.extend([0, 1, 2, 0, 2, 3].map(|k| first + k));
        }
        let base: Vec<u32> = m.indices.iter().map(|&i| i as u32).collect();
        let locks: Vec<web::SimplifyVertex> =
            Ctx::new(&m.vertices).locks.iter().map(|l| if matches!(l, &SimplifyVertex::Protect) { web::SimplifyVertex::Protect } else { web::SimplifyVertex::None }).collect();
        let adapter = web::VertexDataAdapter::new(bytemuck::cast_slice(&m.vertices), std::mem::size_of::<Vertex>(), 0).unwrap();
        let options = web::SimplifyOptions::LockBorder | web::SimplifyOptions::Permissive;
        let out = web::simplify_with_attributes_and_locks(&base, &adapter, &[], &[], 0, &locks, 0, 1.0, options, None);
        assert!(!out.is_empty() && out.len() < base.len() / 2, "{} of {}", out.len(), base.len());
        let mut covered = [0.0f32; 2];
        for t in out.chunks_exact(3) {
            let v = [0, 1, 2].map(|k| &m.vertices[t[k] as usize]);
            assert!(v.iter().all(|x| x.color[3] == v[0].color[3]), "a face mixes materials");
            let p = v.map(|x| Vec3::from_array(x.position));
            covered[(v[0].color[3] == crate::types::MAT_ROCK) as usize] += (p[1] - p[0]).cross(p[2] - p[0]).y * 0.5;
        }
        assert!((covered[0] + covered[1] - (N * N) as f32).abs() < 1e-2, "the outline moved: {covered:?}");
        let corners: HashSet<[u32; 3]> = out.iter().map(|&i| position_key(&m.vertices[i as usize])).collect();
        assert!((0..=N).all(|k| corners.contains(&at(0, k).map(f32::to_bits)) && corners.contains(&at(k, N).map(f32::to_bits))));
    }
}
