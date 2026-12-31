//! Generic glTF 2.0 PBR UV-textured, Fresnel-transmissive glass (`KHR_materials_transmission`),
//! and skinned / keyframe-animated asset renderer for `wiel_engine`.
//!
//! Zero overhead when unused: games that do not register or submit PBR assets pay zero draw calls
//! and zero extra vertex-buffer bandwidth on the engine's existing 20-byte `Vertex` pipeline.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec3, Vec4};
use wgpu::util::DeviceExt;

use crate::shaders::{self, wgsl};

/// Maximum bone / animated-node matrices per submitted PBR asset instance.
pub const MAX_PBR_JOINTS: usize = 64;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// 68-byte vertex supporting UV PBR textures, vertex color multiplier, and 4-bone skinning.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct PbrVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub color: [f32; 4],
    pub joints: [u8; 4],
    pub weights: [f32; 4],
}

const _: () = assert!(std::mem::size_of::<PbrVertex>() == 68);

impl PbrVertex {
    pub const ATTRIBS: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32x3,
        2 => Float32x2,
        3 => Float32x4,
        4 => Uint8x4,
        5 => Float32x4,
    ];

    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Self>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRIBS,
        }
    }
}

/// Decoded RGBA8 image ready for GPU upload.
#[derive(Clone, Debug)]
pub struct PbrTextureData {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Per-primitive PBR material descriptor, including `KHR_materials_transmission` + IOR glass.
#[derive(Clone, Debug)]
pub struct PbrMaterialData {
    pub base_color_factor: [f32; 4],
    pub emissive_factor: [f32; 3],
    pub metallic: f32,
    pub roughness: f32,
    pub transmission: f32,
    pub ior: f32,
    pub transparent: bool,
    pub base_color_tex: Option<PbrTextureData>,
    pub normal_tex: Option<PbrTextureData>,
    pub orm_tex: Option<PbrTextureData>,
}

impl Default for PbrMaterialData {
    fn default() -> Self {
        Self {
            base_color_factor: [1.0, 1.0, 1.0, 1.0],
            emissive_factor: [0.0, 0.0, 0.0],
            metallic: 0.0,
            roughness: 0.55,
            transmission: 0.0,
            ior: 1.5,
            transparent: false,
            base_color_tex: None,
            normal_tex: None,
            orm_tex: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct PbrPrimitiveData {
    pub vertices: Vec<PbrVertex>,
    pub indices: Vec<u32>,
    pub material: PbrMaterialData,
}

#[derive(Clone, Debug)]
pub struct PbrNode {
    pub parent: Option<usize>,
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

#[derive(Clone, Debug)]
pub enum PbrAnimValues {
    Translations(Vec<Vec3>),
    Rotations(Vec<Quat>),
    Scales(Vec<Vec3>),
}

#[derive(Clone, Debug)]
pub struct PbrAnimChannel {
    pub node: usize,
    pub times: Vec<f32>,
    pub values: PbrAnimValues,
}

#[derive(Clone, Debug)]
pub struct PbrAnimationClip {
    pub name: String,
    pub duration: f32,
    pub channels: Vec<PbrAnimChannel>,
}

#[derive(Clone, Debug)]
pub struct PbrSkin {
    pub joints: Vec<usize>,
    pub inverse_bind_matrices: Vec<Mat4>,
}

/// CPU-side parsed generic glTF 2.0 PBR asset (meshes, textures, transmissive glass, skin, animations).
#[derive(Clone, Debug)]
pub struct PbrAssetData {
    pub primitives: Vec<PbrPrimitiveData>,
    pub nodes: Vec<PbrNode>,
    pub skin: Option<PbrSkin>,
    pub animations: Vec<PbrAnimationClip>,
    pub bounds_min: Vec3,
    pub bounds_max: Vec3,
    pub radius: f32,
}

impl PbrAssetData {
    pub fn total_vertices(&self) -> usize {
        self.primitives.iter().map(|p| p.vertices.len()).sum()
    }

    pub fn total_triangles(&self) -> usize {
        self.primitives.iter().map(|p| p.indices.len() / 3).sum()
    }

    pub fn has_textures(&self) -> bool {
        self.primitives.iter().any(|p| p.material.base_color_tex.is_some())
    }

    pub fn has_glass(&self) -> bool {
        self.primitives.iter().any(|p| p.material.transparent)
    }

    /// Evaluate the 64-joint matrix palette for a given animation clip and time (seconds).
    pub fn evaluate_joints(&self, clip_index: usize, anim_time: Option<f32>) -> [Mat4; MAX_PBR_JOINTS] {
        let mut palette = [Mat4::IDENTITY; MAX_PBR_JOINTS];
        if self.nodes.is_empty() {
            return palette;
        }

        let mut trs: Vec<(Vec3, Quat, Vec3)> = self
            .nodes
            .iter()
            .map(|n| (n.translation, n.rotation, n.scale))
            .collect();

        if let (Some(t_raw), Some(clip)) = (anim_time, self.animations.get(clip_index)) {
            let t = if clip.duration > 1e-4 {
                t_raw.rem_euclid(clip.duration)
            } else {
                0.0
            };
            for ch in &clip.channels {
                if ch.node >= trs.len() || ch.times.is_empty() {
                    continue;
                }
                let (i0, i1, alpha) = sample_keyframe_pair(&ch.times, t);
                match &ch.values {
                    PbrAnimValues::Translations(vs) if !vs.is_empty() => {
                        let a = vs[i0.min(vs.len() - 1)];
                        let b = vs[i1.min(vs.len() - 1)];
                        trs[ch.node].0 = a.lerp(b, alpha);
                    }
                    PbrAnimValues::Rotations(vs) if !vs.is_empty() => {
                        let a = vs[i0.min(vs.len() - 1)];
                        let b = vs[i1.min(vs.len() - 1)];
                        trs[ch.node].1 = a.slerp(b, alpha).normalize();
                    }
                    PbrAnimValues::Scales(vs) if !vs.is_empty() => {
                        let a = vs[i0.min(vs.len() - 1)];
                        let b = vs[i1.min(vs.len() - 1)];
                        trs[ch.node].2 = a.lerp(b, alpha);
                    }
                    _ => {}
                }
            }
        }

        // Compute world transform for each node (supports arbitrary parent order via memoization)
        let n_nodes = self.nodes.len();
        let mut world = vec![Mat4::IDENTITY; n_nodes];
        let mut computed = vec![false; n_nodes];
        fn resolve(
            idx: usize,
            nodes: &[PbrNode],
            trs: &[(Vec3, Quat, Vec3)],
            world: &mut [Mat4],
            computed: &mut [bool],
        ) -> Mat4 {
            if computed[idx] {
                return world[idx];
            }
            let (t, r, s) = trs[idx];
            let local = Mat4::from_scale_rotation_translation(s, r, t);
            let m = if let Some(parent) = nodes[idx].parent {
                if parent != idx && parent < nodes.len() {
                    resolve(parent, nodes, trs, world, computed) * local
                } else {
                    local
                }
            } else {
                local
            };
            world[idx] = m;
            computed[idx] = true;
            m
        }
        for i in 0..n_nodes {
            resolve(i, &self.nodes, &trs, &mut world, &mut computed);
        }

        if let Some(skin) = &self.skin {
            for (j, &node_idx) in skin.joints.iter().take(MAX_PBR_JOINTS).enumerate() {
                let ibm = skin.inverse_bind_matrices.get(j).copied().unwrap_or(Mat4::IDENTITY);
                let wm = world.get(node_idx).copied().unwrap_or(Mat4::IDENTITY);
                palette[j] = wm * ibm;
            }
        } else {
            for (i, &wm) in world.iter().take(MAX_PBR_JOINTS).enumerate() {
                palette[i] = wm;
            }
        }
        palette
    }

    /// Parse a binary `.glb` buffer into a full PBR asset with embedded PNG textures,
    /// `KHR_materials_transmission` + IOR glass, skeletal skins, and glTF 2.0 animation clips.
    pub fn from_glb(bytes: &[u8]) -> Result<Self, String> {
        let gltf = gltf::Gltf::from_slice(bytes).map_err(|e| format!("gltf parse: {e}"))?;
        let blob = gltf.blob.as_deref().ok_or("GLB missing binary chunk")?;

        // Build node hierarchy
        let node_count = gltf.nodes().len();
        let mut parents: Vec<Option<usize>> = vec![None; node_count];
        for node in gltf.nodes() {
            for child in node.children() {
                if child.index() < node_count {
                    parents[child.index()] = Some(node.index());
                }
            }
        }

        let mut nodes: Vec<PbrNode> = Vec::with_capacity(node_count);
        for node in gltf.nodes() {
            let (t, r, s) = node.transform().decomposed();
            nodes.push(PbrNode {
                parent: parents[node.index()],
                translation: Vec3::from_array(t),
                rotation: Quat::from_xyzw(r[0], r[1], r[2], r[3]).normalize(),
                scale: Vec3::from_array(s),
            });
        }

        // Decode embedded PNG images once by image index
        let mut decoded_images: Vec<Option<PbrTextureData>> = Vec::with_capacity(gltf.images().len());
        for img in gltf.images() {
            let decoded = match img.source() {
                gltf::image::Source::View { view, .. } => {
                    let start = view.offset();
                    let end = (start + view.length()).min(blob.len());
                    if start < end {
                        decode_png_rgba(&blob[start..end]).ok()
                    } else {
                        None
                    }
                }
                gltf::image::Source::Uri { .. } => None,
            };
            decoded_images.push(decoded);
        }

        // Parse first skin (if any)
        let skin = gltf.skins().next().map(|sk| {
            let joints: Vec<usize> = sk.joints().map(|j| j.index()).collect();
            let reader = sk.reader(|_| Some(blob));
            let ibms: Vec<Mat4> = reader
                .read_inverse_bind_matrices()
                .map(|it| it.map(|m| Mat4::from_cols_array_2d(&m)).collect())
                .unwrap_or_else(|| vec![Mat4::IDENTITY; joints.len()]);
            PbrSkin { joints, inverse_bind_matrices: ibms }
        });

        // Parse all glTF 2.0 animation clips
        let mut animations = Vec::new();
        for anim in gltf.animations() {
            let mut channels = Vec::new();
            let mut duration = 0.0_f32;
            for ch in anim.channels() {
                let target_node = ch.target().node().index();
                let reader = ch.reader(|_| Some(blob));
                let Some(inputs) = reader.read_inputs() else { continue };
                let times: Vec<f32> = inputs.collect();
                if let Some(&last_t) = times.last() {
                    duration = duration.max(last_t);
                }
                let Some(outputs) = reader.read_outputs() else { continue };
                let values = match outputs {
                    gltf::animation::util::ReadOutputs::Translations(it) => {
                        PbrAnimValues::Translations(it.map(Vec3::from_array).collect())
                    }
                    gltf::animation::util::ReadOutputs::Rotations(it) => PbrAnimValues::Rotations(
                        it.into_f32()
                            .map(|q| Quat::from_xyzw(q[0], q[1], q[2], q[3]).normalize())
                            .collect(),
                    ),
                    gltf::animation::util::ReadOutputs::Scales(it) => {
                        PbrAnimValues::Scales(it.map(Vec3::from_array).collect())
                    }
                    gltf::animation::util::ReadOutputs::MorphTargetWeights(_) => continue,
                };
                channels.push(PbrAnimChannel { node: target_node, times, values });
            }
            if !channels.is_empty() {
                animations.push(PbrAnimationClip {
                    name: anim.name().unwrap_or("clip").to_string(),
                    duration,
                    channels,
                });
            }
        }

        // Compute static bind-pose world matrices for bounds calculation (and fallback when node >= MAX_PBR_JOINTS)
        let bind_world = compute_bind_world(&nodes);

        let mut primitives = Vec::new();
        let mut bounds_min = Vec3::splat(f32::INFINITY);
        let mut bounds_max = Vec3::splat(f32::NEG_INFINITY);

        for node in gltf.nodes() {
            let Some(mesh) = node.mesh() else { continue };
            let node_idx = node.index();
            let node_is_skinned = node.skin().is_some() && skin.is_some();
            let bake_static = !node_is_skinned && node_idx >= MAX_PBR_JOINTS;
            let world_m = bind_world.get(node_idx).copied().unwrap_or(Mat4::IDENTITY);
            let normal_m = world_m.inverse().transpose();

            for prim in mesh.primitives() {
                if prim.mode() != gltf::mesh::Mode::Triangles {
                    continue;
                }
                let reader = prim.reader(|_| Some(blob));
                let Some(pos_iter) = reader.read_positions() else { continue };
                let raw_pos: Vec<Vec3> = pos_iter.map(Vec3::from_array).collect();
                if raw_pos.is_empty() {
                    continue;
                }

                let indices: Vec<u32> = reader
                    .read_indices()
                    .map(|it| it.into_u32().collect())
                    .unwrap_or_else(|| (0..raw_pos.len() as u32).collect());
                if indices.len() < 3 {
                    continue;
                }

                let raw_nrm: Vec<Vec3> = reader
                    .read_normals()
                    .map(|it| it.map(|n| Vec3::from_array(n).normalize_or(Vec3::Y)).collect())
                    .unwrap_or_else(|| {
                        let mut acc = vec![Vec3::ZERO; raw_pos.len()];
                        for tri in indices.chunks_exact(3) {
                            let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
                            if a < raw_pos.len() && b < raw_pos.len() && c < raw_pos.len() {
                                let fnrm = (raw_pos[b] - raw_pos[a]).cross(raw_pos[c] - raw_pos[a]);
                                acc[a] += fnrm;
                                acc[b] += fnrm;
                                acc[c] += fnrm;
                            }
                        }
                        acc.into_iter().map(|n| n.normalize_or(Vec3::Y)).collect()
                    });

                let raw_uvs: Vec<[f32; 2]> = reader
                    .read_tex_coords(0)
                    .map(|tc| tc.into_f32().collect())
                    .unwrap_or_else(|| vec![[0.0, 0.0]; raw_pos.len()]);

                let raw_cols: Option<Vec<[f32; 4]>> = reader
                    .read_colors(0)
                    .map(|c| c.into_rgba_f32().collect());

                let raw_joints: Option<Vec<[u16; 4]>> = reader
                    .read_joints(0)
                    .map(|j| j.into_u16().collect());
                let raw_weights: Option<Vec<[f32; 4]>> = reader
                    .read_weights(0)
                    .map(|w| w.into_f32().collect());

                let mat = prim.material();
                let pbr = mat.pbr_metallic_roughness();
                let base_color_factor = pbr.base_color_factor();
                let metallic = pbr.metallic_factor();
                let roughness = pbr.roughness_factor();
                let emissive_factor = mat.emissive_factor();
                let transmission = mat.transmission().map(|t| t.transmission_factor()).unwrap_or(0.0);
                let ior = mat.ior().unwrap_or(1.5);
                let mat_name = mat.name().unwrap_or("").to_ascii_lowercase();
                let transparent = transmission > 0.05
                    || mat.alpha_mode() == gltf::material::AlphaMode::Blend
                    || base_color_factor[3] < 0.92
                    || mat_name.contains("glass")
                    || mat_name.contains("windshield")
                    || mat_name.contains("canopy");

                let base_color_tex = pbr
                    .base_color_texture()
                    .and_then(|info| decoded_images.get(info.texture().source().index()).and_then(Clone::clone));
                let normal_tex = mat
                    .normal_texture()
                    .and_then(|info| decoded_images.get(info.texture().source().index()).and_then(Clone::clone));
                let orm_tex = pbr
                    .metallic_roughness_texture()
                    .and_then(|info| decoded_images.get(info.texture().source().index()).and_then(Clone::clone));

                // If the primitive has a baseColorTexture, avoid double-darkening with baked COLOR_0
                let use_vertex_color = base_color_tex.is_none();

                let mut vertices = Vec::with_capacity(raw_pos.len());
                for i in 0..raw_pos.len() {
                    let wp = world_m.transform_point3(raw_pos[i]);
                    bounds_min = bounds_min.min(wp);
                    bounds_max = bounds_max.max(wp);

                    let (pos, nrm, joints, weights) = if node_is_skinned {
                        let j = raw_joints
                            .as_ref()
                            .and_then(|js| js.get(i).copied())
                            .map(|a| [a[0].min(63) as u8, a[1].min(63) as u8, a[2].min(63) as u8, a[3].min(63) as u8])
                            .unwrap_or([0, 0, 0, 0]);
                        let w = raw_weights
                            .as_ref()
                            .and_then(|ws| ws.get(i).copied())
                            .unwrap_or([1.0, 0.0, 0.0, 0.0]);
                        (raw_pos[i], raw_nrm[i], j, w)
                    } else if bake_static {
                        let wn = (normal_m * Vec4::new(raw_nrm[i].x, raw_nrm[i].y, raw_nrm[i].z, 0.0))
                            .truncate()
                            .normalize_or(Vec3::Y);
                        (wp, wn, [0, 0, 0, 0], [0.0, 0.0, 0.0, 0.0])
                    } else {
                        (raw_pos[i], raw_nrm[i], [node_idx as u8, 0, 0, 0], [1.0, 0.0, 0.0, 0.0])
                    };

                    let col = if use_vertex_color {
                        raw_cols.as_ref().and_then(|cs| cs.get(i).copied()).unwrap_or([1.0; 4])
                    } else {
                        [1.0; 4]
                    };

                    vertices.push(PbrVertex {
                        position: pos.to_array(),
                        normal: nrm.to_array(),
                        uv: raw_uvs.get(i).copied().unwrap_or([0.0, 0.0]),
                        color: col,
                        joints,
                        weights,
                    });
                }

                primitives.push(PbrPrimitiveData {
                    vertices,
                    indices,
                    material: PbrMaterialData {
                        base_color_factor,
                        emissive_factor,
                        metallic,
                        roughness,
                        transmission: if transparent && transmission < 0.05 { 0.78 } else { transmission },
                        ior,
                        transparent,
                        base_color_tex,
                        normal_tex,
                        orm_tex,
                    },
                });
            }
        }

        if primitives.is_empty() {
            return Err("GLB contains no triangle primitives".to_string());
        }

        let radius = bounds_min.length().max(bounds_max.length()).max(0.25);
        Ok(Self {
            primitives,
            nodes,
            skin,
            animations,
            bounds_min,
            bounds_max,
            radius,
        })
    }
}

fn compute_bind_world(nodes: &[PbrNode]) -> Vec<Mat4> {
    let n = nodes.len();
    let mut world = vec![Mat4::IDENTITY; n];
    let mut done = vec![false; n];
    fn go(i: usize, nodes: &[PbrNode], world: &mut [Mat4], done: &mut [bool]) -> Mat4 {
        if done[i] {
            return world[i];
        }
        let local = Mat4::from_scale_rotation_translation(nodes[i].scale, nodes[i].rotation, nodes[i].translation);
        let m = if let Some(p) = nodes[i].parent {
            if p != i && p < nodes.len() {
                go(p, nodes, world, done) * local
            } else {
                local
            }
        } else {
            local
        };
        world[i] = m;
        done[i] = true;
        m
    }
    for i in 0..n {
        go(i, nodes, &mut world, &mut done);
    }
    world
}

fn sample_keyframe_pair(times: &[f32], t: f32) -> (usize, usize, f32) {
    if times.len() <= 1 || t <= times[0] {
        return (0, 0, 0.0);
    }
    let last = times.len() - 1;
    if t >= times[last] {
        return (last, last, 0.0);
    }
    let idx = times.partition_point(|&x| x <= t).saturating_sub(1);
    let next = (idx + 1).min(last);
    let span = (times[next] - times[idx]).max(1e-6);
    (idx, next, ((t - times[idx]) / span).clamp(0.0, 1.0))
}

fn decode_png_rgba(bytes: &[u8]) -> Result<PbrTextureData, String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| format!("png header: {e}"))?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).map_err(|e| format!("png frame: {e}"))?;
    let data = &buf[..info.buffer_size()];
    let px = (info.width * info.height) as usize;
    let rgba = match info.color_type {
        png::ColorType::Rgba => data.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity(px * 4);
            for c in data.chunks_exact(3) {
                out.extend_from_slice(&[c[0], c[1], c[2], 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity(px * 4);
            for c in data.chunks_exact(2) {
                out.extend_from_slice(&[c[0], c[0], c[0], c[1]]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity(px * 4);
            for &g in data {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        png::ColorType::Indexed => return Err("unexpected indexed PNG after EXPAND".to_string()),
    };
    Ok(PbrTextureData { width: info.width, height: info.height, rgba })
}

// ---------------------------------------------------------------------------
// GPU Renderer for generic PBR assets
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct PbrMatUniform {
    base_color: [f32; 4],
    emissive_metallic: [f32; 4],
    rough_trans_ior_flags: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct PbrDrawUniform {
    model: [[f32; 4]; 4],
    tint: [f32; 4],
    joints: [[[f32; 4]; 4]; MAX_PBR_JOINTS],
}

const DRAW_STRIDE: usize = 4352; // sizeof(PbrDrawUniform) = 4176, rounded up to 256-byte alignment (17 * 256)
const _: () = assert!(std::mem::size_of::<PbrDrawUniform>() <= DRAW_STRIDE);
const _: () = assert!(DRAW_STRIDE % 256 == 0);

struct GpuPbrPrimitive {
    vbuf: wgpu::Buffer,
    ibuf: wgpu::Buffer,
    index_count: u32,
    mat_bg: wgpu::BindGroup,
    transparent: bool,
    texture_bytes: u64,
}

struct GpuPbrSlot {
    primitives: Vec<GpuPbrPrimitive>,
    nodes: Vec<PbrNode>,
    skin: Option<PbrSkin>,
    animations: Vec<PbrAnimationClip>,
    bounds_min: Vec3,
    bounds_max: Vec3,
    radius: f32,
}

impl GpuPbrSlot {
    fn evaluate_joints(&self, clip_index: usize, anim_time: Option<f32>) -> [Mat4; MAX_PBR_JOINTS] {
        // Reuse CPU evaluator via lightweight view
        let tmp = PbrAssetData {
            primitives: Vec::new(),
            nodes: self.nodes.clone(),
            skin: self.skin.clone(),
            animations: self.animations.clone(),
            bounds_min: self.bounds_min,
            bounds_max: self.bounds_max,
            radius: self.radius,
        };
        tmp.evaluate_joints(clip_index, anim_time)
    }
}

struct QueuedDraw {
    slot: usize,
    offset: u32,
    uniform: PbrDrawUniform,
}

pub(crate) struct PbrAssetRenderer {
    mat_bgl: wgpu::BindGroupLayout,
    draw_bgl: wgpu::BindGroupLayout,
    opaque_toaster: wgpu::RenderPipeline,
    glass_toaster: wgpu::RenderPipeline,
    opaque_hdr: wgpu::RenderPipeline,
    glass_hdr: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    white_view: wgpu::TextureView,
    flat_normal_view: wgpu::TextureView,
    orm_default_view: wgpu::TextureView,
    slots: Vec<Option<GpuPbrSlot>>,
    draw_buf: wgpu::Buffer,
    draw_bg: wgpu::BindGroup,
    draw_capacity: usize,
    queued: Vec<QueuedDraw>,
    staging: Vec<u8>,
}

impl PbrAssetRenderer {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene_bgl: &wgpu::BindGroupLayout,
        color_format: wgpu::TextureFormat,
        hdr_format: wgpu::TextureFormat,
        shader_dir: Option<&str>,
    ) -> Self {
        let mat_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("pbr_asset_mat_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        let draw_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("pbr_asset_draw_bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<PbrDrawUniform>() as u64),
                },
                count: None,
            }],
        });

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pbr_asset_pipeline_layout"),
            bind_group_layouts: &[scene_bgl, &mat_bgl, &draw_bgl],
            push_constant_ranges: &[],
        });

        let shader = shaders::module(device, "pbr_asset_shader", wgsl!(in shader_dir; "common.wgsl", "pbr_asset.wgsl"));

        let opaque_toaster = create_pbr_pipeline(device, &layout, &shader, color_format, false);
        let glass_toaster = create_pbr_pipeline(device, &layout, &shader, color_format, true);
        let opaque_hdr = create_pbr_pipeline(device, &layout, &shader, hdr_format, false);
        let glass_hdr = create_pbr_pipeline(device, &layout, &shader, hdr_format, true);

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("pbr_asset_sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let white_view = upload_rgba_tex(device, queue, "pbr_white_1x1", 1, 1, &[255, 255, 255, 255], true);
        let flat_normal_view = upload_rgba_tex(device, queue, "pbr_normal_1x1", 1, 1, &[128, 128, 255, 255], false);
        let orm_default_view = upload_rgba_tex(device, queue, "pbr_orm_1x1", 1, 1, &[255, 255, 255, 255], false);

        let draw_capacity = 16usize;
        let (draw_buf, draw_bg) = create_draw_buffer(device, &draw_bgl, draw_capacity);

        Self {
            mat_bgl,
            draw_bgl,
            opaque_toaster,
            glass_toaster,
            opaque_hdr,
            glass_hdr,
            sampler,
            white_view,
            flat_normal_view,
            orm_default_view,
            slots: Vec::new(),
            draw_buf,
            draw_bg,
            draw_capacity,
            queued: Vec::new(),
            staging: Vec::new(),
        }
    }

    /// Bytes of the meshes and textures of every slot.
    pub fn bytes(&self) -> u64 {
        let primitives = self.slots.iter().flatten().flat_map(|s| &s.primitives);
        primitives.map(|p| p.vbuf.size() + p.ibuf.size() + p.texture_bytes).sum::<u64>() + self.draw_buf.size()
    }

    pub fn set_slot(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, slot: usize, asset: Option<&PbrAssetData>) {
        if slot >= self.slots.len() {
            self.slots.resize_with(slot + 1, || None);
        }
        let Some(data) = asset else {
            self.slots[slot] = None;
            return;
        };

        let mut gpu_prims = Vec::with_capacity(data.primitives.len());
        for (pi, prim) in data.primitives.iter().enumerate() {
            if prim.vertices.is_empty() || prim.indices.is_empty() {
                continue;
            }
            let vbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("pbr_asset_vb"),
                contents: bytemuck::cast_slice(&prim.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
            let ibuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("pbr_asset_ib"),
                contents: bytemuck::cast_slice(&prim.indices),
                usage: wgpu::BufferUsages::INDEX,
            });

            let m = &prim.material;
            let mut flags = 0u32;
            let base_view_owned = m.base_color_tex.as_ref().map(|t| {
                flags |= 1;
                upload_rgba_tex(device, queue, &format!("pbr_base_{slot}_{pi}"), t.width, t.height, &t.rgba, true)
            });
            let normal_view_owned = m.normal_tex.as_ref().map(|t| {
                flags |= 2;
                // Height map packed in normal texture alpha channel enables Steep POM + self-shadowing.
                if t.rgba.chunks_exact(4).step_by(7).any(|px| px[3] < 245) {
                    flags |= 16;
                }
                upload_rgba_tex(device, queue, &format!("pbr_nrm_{slot}_{pi}"), t.width, t.height, &t.rgba, false)
            });
            let orm_view_owned = m.orm_tex.as_ref().map(|t| {
                flags |= 4;
                upload_rgba_tex(device, queue, &format!("pbr_orm_{slot}_{pi}"), t.width, t.height, &t.rgba, false)
            });
            if m.transparent {
                flags |= 8;
            }

            let mat_u = PbrMatUniform {
                base_color: m.base_color_factor,
                emissive_metallic: [m.emissive_factor[0], m.emissive_factor[1], m.emissive_factor[2], m.metallic],
                rough_trans_ior_flags: [m.roughness, m.transmission, m.ior, flags as f32],
            };
            let mat_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("pbr_mat_u"),
                contents: bytemuck::bytes_of(&mat_u),
                usage: wgpu::BufferUsages::UNIFORM,
            });

            let mat_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("pbr_mat_bg"),
                layout: &self.mat_bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(base_view_owned.as_ref().unwrap_or(&self.white_view)),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(normal_view_owned.as_ref().unwrap_or(&self.flat_normal_view)),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(orm_view_owned.as_ref().unwrap_or(&self.orm_default_view)),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: mat_buf.as_entire_binding(),
                    },
                ],
            });

            gpu_prims.push(GpuPbrPrimitive {
                vbuf,
                ibuf,
                index_count: prim.indices.len() as u32,
                mat_bg,
                transparent: m.transparent,
                texture_bytes: [&m.base_color_tex, &m.normal_tex, &m.orm_tex].into_iter().flatten().map(|t| t.rgba.len() as u64).sum(),
            });
        }

        self.slots[slot] = Some(GpuPbrSlot {
            primitives: gpu_prims,
            nodes: data.nodes.clone(),
            skin: data.skin.clone(),
            animations: data.animations.clone(),
            bounds_min: data.bounds_min,
            bounds_max: data.bounds_max,
            radius: data.radius,
        });
    }

    pub fn clear(&mut self) {
        self.queued.clear();
    }

    pub fn submit(&mut self, slot: usize, model: Mat4, tint: [f32; 4], anim_time: Option<f32>, clip_index: usize) {
        let Some(Some(gpu_slot)) = self.slots.get(slot) else {
            return;
        };
        let mats = gpu_slot.evaluate_joints(clip_index, anim_time);
        let mut joints_raw = [[[0.0_f32; 4]; 4]; MAX_PBR_JOINTS];
        for (i, m) in mats.iter().enumerate() {
            joints_raw[i] = m.to_cols_array_2d();
        }
        let offset = (self.queued.len() * DRAW_STRIDE) as u32;
        self.queued.push(QueuedDraw {
            slot,
            offset,
            uniform: PbrDrawUniform {
                model: model.to_cols_array_2d(),
                tint,
                joints: joints_raw,
            },
        });
    }

    pub fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if self.queued.is_empty() {
            return;
        }
        if self.queued.len() > self.draw_capacity {
            self.draw_capacity = self.queued.len().next_power_of_two();
            let (buf, bg) = create_draw_buffer(device, &self.draw_bgl, self.draw_capacity);
            self.draw_buf = buf;
            self.draw_bg = bg;
        }
        let needed = self.queued.len() * DRAW_STRIDE;
        self.staging.clear();
        self.staging.resize(needed, 0);
        for item in &self.queued {
            let bytes = bytemuck::bytes_of(&item.uniform);
            let off = item.offset as usize;
            self.staging[off..off + bytes.len()].copy_from_slice(bytes);
        }
        queue.write_buffer(&self.draw_buf, 0, crate::uploads::payload(crate::uploads::Kind::Buffer, &self.staging));
    }

    pub fn draw_opaque<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, is_hdr: bool) -> (u32, u32) {
        self.draw_filtered(pass, is_hdr, false)
    }

    pub fn draw_glass<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, is_hdr: bool) -> (u32, u32) {
        self.draw_filtered(pass, is_hdr, true)
    }

    fn draw_filtered<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, is_hdr: bool, glass: bool) -> (u32, u32) {
        if self.queued.is_empty() {
            return (0, 0);
        }
        let pipe = match (is_hdr, glass) {
            (false, false) => &self.opaque_toaster,
            (false, true) => &self.glass_toaster,
            (true, false) => &self.opaque_hdr,
            (true, true) => &self.glass_hdr,
        };
        let mut bound_pipe = false;
        let mut calls = 0u32;
        let mut tris = 0u32;

        for item in &self.queued {
            let Some(Some(slot)) = self.slots.get(item.slot) else { continue };
            for prim in &slot.primitives {
                if prim.transparent != glass {
                    continue;
                }
                if !bound_pipe {
                    pass.set_pipeline(pipe);
                    bound_pipe = true;
                }
                pass.set_bind_group(1, &prim.mat_bg, &[]);
                pass.set_bind_group(2, &self.draw_bg, &[item.offset]);
                pass.set_vertex_buffer(0, prim.vbuf.slice(..));
                pass.set_index_buffer(prim.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..prim.index_count, 0, 0..1);
                calls += 1;
                tris += prim.index_count / 3;
            }
        }
        (calls, tris)
    }
}

fn create_draw_buffer(device: &wgpu::Device, bgl: &wgpu::BindGroupLayout, cap: usize) -> (wgpu::Buffer, wgpu::BindGroup) {
    let buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("pbr_asset_draw_buf"),
        size: (cap * DRAW_STRIDE) as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("pbr_asset_draw_bg"),
        layout: bgl,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &buf,
                offset: 0,
                size: wgpu::BufferSize::new(std::mem::size_of::<PbrDrawUniform>() as u64),
            }),
        }],
    });
    (buf, bg)
}

fn upload_rgba_tex(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    width: u32,
    height: u32,
    rgba: &[u8],
    srgb: bool,
) -> wgpu::TextureView {
    let w = width.max(1);
    let h = height.max(1);
    let format = if srgb {
        wgpu::TextureFormat::Rgba8UnormSrgb
    } else {
        wgpu::TextureFormat::Rgba8Unorm
    };
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        crate::uploads::payload(crate::uploads::Kind::Texture, rgba),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(w * 4),
            rows_per_image: Some(h),
        },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    tex.create_view(&wgpu::TextureViewDescriptor::default())
}

fn create_pbr_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    color_format: wgpu::TextureFormat,
    glass: bool,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(if glass { "pbr_asset_glass" } else { "pbr_asset_opaque" }),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_pbr"),
            buffers: &[PbrVertex::desc()],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(if glass { "fs_pbr_glass" } else { "fs_pbr_opaque" }),
            targets: &[Some(wgpu::ColorTargetState {
                format: color_format,
                blend: if glass { Some(wgpu::BlendState::ALPHA_BLENDING) } else { None },
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: if glass { None } else { Some(wgpu::Face::Back) },
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: !glass,
            depth_compare: wgpu::CompareFunction::LessEqual,
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pbr_asset_wgsl_is_valid() {
        let src = wgsl!("common.wgsl", "pbr_asset.wgsl");
        shaders::validate(&src).expect("pbr_asset.wgsl must pass naga validation");
    }

    #[test]
    fn animation_and_skin_palette_evaluate_smoothly() {
        let asset = PbrAssetData {
            primitives: Vec::new(),
            nodes: vec![
                PbrNode {
                    parent: None,
                    translation: Vec3::ZERO,
                    rotation: Quat::IDENTITY,
                    scale: Vec3::ONE,
                },
                PbrNode {
                    parent: Some(0),
                    translation: Vec3::new(0.0, 1.0, 0.0),
                    rotation: Quat::IDENTITY,
                    scale: Vec3::ONE,
                },
            ],
            skin: Some(PbrSkin {
                joints: vec![0, 1],
                inverse_bind_matrices: vec![
                    Mat4::IDENTITY,
                    Mat4::from_translation(Vec3::new(0.0, -1.0, 0.0)),
                ],
            }),
            animations: vec![PbrAnimationClip {
                name: "spin".to_string(),
                duration: 2.0,
                channels: vec![PbrAnimChannel {
                    node: 1,
                    times: vec![0.0, 1.0, 2.0],
                    values: PbrAnimValues::Translations(vec![
                        Vec3::new(0.0, 1.0, 0.0),
                        Vec3::new(2.0, 1.0, 0.0),
                        Vec3::new(0.0, 1.0, 0.0),
                    ]),
                }],
            }],
            bounds_min: Vec3::ZERO,
            bounds_max: Vec3::ONE,
            radius: 1.0,
        };

        let at_half = asset.evaluate_joints(0, Some(0.5));
        let p = at_half[1].transform_point3(Vec3::new(0.0, 1.0, 0.0));
        assert!((p.x - 1.0).abs() < 1e-4 && (p.y - 1.0).abs() < 1e-4, "got {p:?}");
    }
}
