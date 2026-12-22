//! Textured, skinned characters converted from Microsoft Rocketbox by `tools/characters`.
//!
//! `.chr` (little endian): `WCH1`, vertex and index counts, three LOD ranges
//! `(first index, index count, leading arm indices)`, shoulder and neck offsets from the hips,
//! 13 inverse bind matrices, 28-byte vertices, u16 indices.
//! `.tex`: two BC1 sRGB color layers (2048, or 1024 for civilians), then two BC3 layers of half
//! the size (normal xy in A and G, roughness in R). Every layer stores its mips down to 4x4.
//!
//! Needs BC texture support. Without it `Characters::new` returns `None` and soldiers fall back
//! to the procedural models.

use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;

use crate::wgsl;

pub const BONES: usize = 13;
const LODS: usize = 3;
const VERTEX_SIZE: usize = 28;
const HEADER: usize = 12 + LODS * 12 + 24 + BONES * 64;
const LAYERS: u32 = 2;
const MODELS: usize = 5;
/// Dynamic uniform stride: 13 matrices and a tint, rounded up to the 256-byte alignment.
const STRIDE: usize = 1024;
const INITIAL_CAPACITY: usize = 16;

/// Index of each engine bone in the palette. `*Hinge` shares the forearm axis but keeps the
/// elbow orientation, so the wrist twist is spread along the forearm.
#[repr(usize)]
#[derive(Copy, Clone)]
pub enum Bone {
    Body,
    Head,
    Hips,
    UpperArmR,
    HingeR,
    ForearmR,
    UpperArmL,
    HingeL,
    ForearmL,
    ThighL,
    ShinL,
    ThighR,
    ShinR,
}

#[repr(usize)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CharacterId {
    Officer,
    Marine,
    ScientistM,
    ScientistF,
    Worker,
}

const FILES: [(&[u8], &[u8]); MODELS] = [
    (include_bytes!("../../assets/characters/officer.chr"), include_bytes!("../../assets/characters/officer.tex")),
    (include_bytes!("../../assets/characters/marine.chr"), include_bytes!("../../assets/characters/marine.tex")),
    (include_bytes!("../../assets/characters/scientist_m.chr"), include_bytes!("../../assets/characters/scientist_m.tex")),
    (include_bytes!("../../assets/characters/scientist_f.chr"), include_bytes!("../../assets/characters/scientist_f.tex")),
    (include_bytes!("../../assets/characters/worker.chr"), include_bytes!("../../assets/characters/worker.tex")),
];

/// Joint offsets from the hip center, which differ from the procedural soldier.
#[derive(Copy, Clone, Debug)]
pub struct Frame {
    pub shoulder: Vec3,
    pub neck: Vec3,
}

#[derive(Copy, Clone, Debug)]
struct Lod {
    first: u32,
    count: u32,
    arms: u32,
}

struct Parsed<'a> {
    frame: Frame,
    inverse_bind: [Mat4; BONES],
    lods: [Lod; LODS],
    vertices: &'a [u8],
    indices: &'a [u8],
}

fn parse(data: &[u8]) -> Option<Parsed<'_>> {
    if data.get(..4)? != b"WCH1" || data.len() < HEADER {
        return None;
    }
    let word = |i: usize| u32::from_le_bytes(data[4 + i * 4..8 + i * 4].try_into().unwrap());
    let float = |i: usize| f32::from_bits(word(i));
    let (vertices, indices) = (word(0) as usize * VERTEX_SIZE, word(1) as usize * 2);
    if data.len() != HEADER + vertices + indices {
        return None;
    }
    let vec = |i: usize| Vec3::new(float(i), float(i + 1), float(i + 2));
    let at = 2 + LODS * 3;
    Some(Parsed {
        frame: Frame { shoulder: vec(at), neck: vec(at + 3) },
        inverse_bind: std::array::from_fn(|b| Mat4::from_cols_array(&std::array::from_fn(|k| float(at + 6 + b * 16 + k)))),
        lods: std::array::from_fn(|l| Lod { first: word(2 + l * 3), count: word(3 + l * 3), arms: word(4 + l * 3) }),
        vertices: &data[HEADER..HEADER + vertices],
        indices: &data[HEADER + vertices..],
    })
}

struct Model {
    frame: Frame,
    inverse_bind: [Mat4; BONES],
    lods: [Lod; LODS],
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    color: wgpu::TextureView,
    detail: wgpu::TextureView,
}

struct Draw {
    id: CharacterId,
    /// `None` when only the shadow is needed.
    range: Option<std::ops::Range<u32>>,
    shadow: bool,
}

pub struct Characters {
    models: [Model; MODELS],
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniforms: wgpu::Buffer,
    capacity: usize,
    groups: [wgpu::BindGroup; MODELS],
    shadow: wgpu::RenderPipeline,
    toaster: wgpu::RenderPipeline,
    photoreal: wgpu::RenderPipeline,
    staging: Vec<u8>,
    draws: Vec<Draw>,
}

/// Formats and scene layouts the pipelines must match.
pub struct Targets<'a> {
    pub shadow_bgl: &'a wgpu::BindGroupLayout,
    pub scene_bgl: &'a wgpu::BindGroupLayout,
    pub depth: wgpu::TextureFormat,
    pub shadow_depth: wgpu::TextureFormat,
    pub surface: wgpu::TextureFormat,
    pub hdr: wgpu::TextureFormat,
}

fn mip_count(size: u32) -> u32 {
    size.ilog2() - 1
}

/// Bytes of one layer with its mips down to 4x4.
fn layer_bytes(size: u32, block: usize) -> usize {
    (0..mip_count(size)).map(|m| ((size >> m) as usize / 4).pow(2) * block).sum()
}

/// Bytes of a `.tex` file with color layers of `size`.
fn tex_bytes(size: u32) -> usize {
    (layer_bytes(size, 8) + layer_bytes(size / 2, 16)) * LAYERS as usize
}

fn color_size(tex: &[u8]) -> u32 {
    if tex.len() == tex_bytes(1024) { 1024 } else { 2048 }
}

impl Characters {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, t: &Targets) -> Option<Self> {
        if !device.features().contains(wgpu::Features::TEXTURE_COMPRESSION_BC) {
            return None;
        }
        let texture = |size: u32, format: wgpu::TextureFormat, data: &[u8]| {
            device
                .create_texture_with_data(
                    queue,
                    &wgpu::TextureDescriptor {
                        label: Some("character_texture"),
                        size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: LAYERS },
                        mip_level_count: mip_count(size),
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING,
                        view_formats: &[],
                    },
                    wgpu::util::TextureDataOrder::LayerMajor,
                    data,
                )
                .create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() })
        };
        let models = FILES.map(|(mesh, tex)| {
            let p = parse(mesh).expect("embedded character is valid");
            let size = color_size(tex);
            let (color, detail) = tex.split_at(layer_bytes(size, 8) * LAYERS as usize);
            let buffer = |contents, usage| device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("character_mesh"), contents, usage });
            Model {
                frame: p.frame,
                inverse_bind: p.inverse_bind,
                lods: p.lods,
                vertices: buffer(p.vertices, wgpu::BufferUsages::VERTEX),
                indices: buffer(p.indices, wgpu::BufferUsages::INDEX),
                color: texture(size, wgpu::TextureFormat::Bc1RgbaUnormSrgb, color),
                detail: texture(size / 2, wgpu::TextureFormat::Bc3RgbaUnorm, detail),
            }
        });

        let texture_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2Array,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("character_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: true, min_binding_size: None },
                    count: None,
                },
                texture_entry(1),
                texture_entry(2),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("character_sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            anisotropy_clamp: 4,
            ..Default::default()
        });

        let module = |label, src| crate::engine::shaders::module(device, label, src);
        let toaster_module = module("character:toaster", wgsl!("common.wgsl", "character_vs.wgsl", "fs_toaster.wgsl", "fs_character_toaster.wgsl"));
        let photoreal_module = module("character:photoreal", wgsl!("common.wgsl", "character_vs.wgsl", "fs_photoreal.wgsl", "fs_character_photoreal.wgsl"));
        let pipeline = |module: &wgpu::ShaderModule, scene: &wgpu::BindGroupLayout, color: Option<wgpu::TextureFormat>| {
            let shadow = color.is_none();
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("character_layout"),
                bind_group_layouts: &[scene, &layout],
                push_constant_ranges: &[],
            });
            let targets = [color.map(wgpu::ColorTargetState::from)];
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("character_pipeline"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some(if shadow { "vs_character_shadow" } else { "vs_character" }),
                    buffers: &[wgpu::VertexBufferLayout {
                        array_stride: VERTEX_SIZE as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 3 => Unorm16x2, 4 => Uint8x4, 5 => Unorm8x4],
                    }],
                    compilation_options: Default::default(),
                },
                fragment: color.map(|_| wgpu::FragmentState { module, entry_point: Some("fs_character"), targets: &targets, compilation_options: Default::default() }),
                primitive: wgpu::PrimitiveState { cull_mode: (!shadow).then_some(wgpu::Face::Back), ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: if shadow { t.shadow_depth } else { t.depth },
                    depth_write_enabled: true,
                    depth_compare: if shadow { wgpu::CompareFunction::LessEqual } else { wgpu::CompareFunction::Less },
                    stencil: Default::default(),
                    bias: if shadow { wgpu::DepthBiasState { constant: 2, slope_scale: 1.0, clamp: 0.0 } } else { Default::default() },
                }),
                multisample: Default::default(),
                multiview: None,
                cache: None,
            })
        };
        let shadow = pipeline(&toaster_module, t.shadow_bgl, None);
        let toaster = pipeline(&toaster_module, t.scene_bgl, Some(t.surface));
        let photoreal = pipeline(&photoreal_module, t.scene_bgl, Some(t.hdr));

        let uniforms = uniform_buffer(device, INITIAL_CAPACITY);
        let groups = bind_groups(device, &layout, &models, &sampler, &uniforms);
        let staging = Vec::with_capacity(INITIAL_CAPACITY * STRIDE);
        Some(Self { models, layout, sampler, uniforms, capacity: INITIAL_CAPACITY, groups, shadow, toaster, photoreal, staging, draws: Vec::with_capacity(INITIAL_CAPACITY) })
    }

    pub fn frame(&self, id: CharacterId) -> Frame {
        self.models[id as usize].frame
    }

    pub fn bind_pose(&self, id: CharacterId) -> [Mat4; BONES] {
        self.models[id as usize].inverse_bind.map(|m| m.inverse())
    }

    pub fn clear(&mut self) {
        self.staging.clear();
        self.draws.clear();
    }

    /// `bones` are the posed matrices in `Bone` order. `lod` is `None` outside the frustum.
    pub fn push(&mut self, id: CharacterId, bones: &[Mat4; BONES], tint: [f32; 4], lod: Option<usize>, shadow: bool, arms_only: bool) {
        let model = &self.models[id as usize];
        for (bone, inverse) in bones.iter().zip(&model.inverse_bind) {
            self.staging.extend_from_slice(bytemuck::bytes_of(&(*bone * *inverse).to_cols_array()));
        }
        self.staging.extend_from_slice(bytemuck::bytes_of(&tint));
        self.draws.push(Draw {
            id,
            range: lod.map(|l| {
                let l = model.lods[l];
                l.first..l.first + if arms_only { l.arms } else { l.count }
            }),
            shadow,
        });
        self.staging.resize(self.draws.len() * STRIDE, 0);
    }

    pub fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if self.draws.is_empty() {
            return;
        }
        if self.draws.len() > self.capacity {
            self.capacity = self.draws.len().next_power_of_two();
            self.uniforms = uniform_buffer(device, self.capacity);
            self.groups = bind_groups(device, &self.layout, &self.models, &self.sampler, &self.uniforms);
        }
        queue.write_buffer(&self.uniforms, 0, &self.staging);
    }

    /// Instances submitted for the main pass.
    pub fn visible(&self) -> u32 {
        self.draws.iter().filter(|d| d.range.is_some()).count() as u32
    }

    /// Returns (draw calls, triangles).
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, photoreal: bool) -> (u32, u32) {
        let pipeline = if photoreal { &self.photoreal } else { &self.toaster };
        self.draw_ranges(pass, pipeline, |d| d.range.clone())
    }

    pub fn draw_shadow(&self, pass: &mut wgpu::RenderPass<'_>) -> (u32, u32) {
        self.draw_ranges(pass, &self.shadow, |d| {
            let l = self.models[d.id as usize].lods[LODS - 1];
            d.shadow.then_some(l.first..l.first + l.count)
        })
    }

    fn draw_ranges(&self, pass: &mut wgpu::RenderPass<'_>, pipeline: &wgpu::RenderPipeline, range: impl Fn(&Draw) -> Option<std::ops::Range<u32>>) -> (u32, u32) {
        let (mut calls, mut triangles) = (0, 0);
        for (slot, d) in self.draws.iter().enumerate() {
            let Some(r) = range(d) else { continue };
            if calls == 0 {
                pass.set_pipeline(pipeline);
            }
            let model = &self.models[d.id as usize];
            pass.set_bind_group(1, &self.groups[d.id as usize], &[(slot * STRIDE) as u32]);
            pass.set_vertex_buffer(0, model.vertices.slice(..));
            pass.set_index_buffer(model.indices.slice(..), wgpu::IndexFormat::Uint16);
            calls += 1;
            triangles += r.len() as u32 / 3;
            pass.draw_indexed(r, 0, 0..1);
        }
        (calls, triangles)
    }
}

fn uniform_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("character_uniforms"),
        size: (capacity * STRIDE) as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn bind_groups(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, models: &[Model; MODELS], sampler: &wgpu::Sampler, uniforms: &wgpu::Buffer) -> [wgpu::BindGroup; MODELS] {
    std::array::from_fn(|i| {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("character_bind_group"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: uniforms, offset: 0, size: std::num::NonZeroU64::new((BONES * 64 + 16) as u64) }),
                },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&models[i].color) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&models[i].detail) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::mesh::soldier::{BOOT, FOREARM, PALM, SHIN, THIGH, UPPER_ARM};

    #[test]
    fn embedded_characters_are_complete() {
        for (mesh, tex) in FILES {
            let p = parse(mesh).unwrap();
            assert_eq!(tex.len(), tex_bytes(color_size(tex)));
            let verts = p.vertices.len() / VERTEX_SIZE;
            assert!(p.indices.chunks_exact(2).all(|i| (u16::from_le_bytes([i[0], i[1]]) as usize) < verts));
            assert_eq!(p.lods.iter().map(|l| l.count as usize).sum::<usize>(), p.indices.len() / 2);
            assert!(p.lods.iter().all(|l| l.arms > 0 && l.arms < l.count));
            assert!(p.lods[0].count / 3 <= 30_000);
            for v in p.vertices.chunks_exact(VERTEX_SIZE) {
                assert!(v[20..24].iter().all(|&b| (b as usize) < BONES));
                assert_eq!(v[24..28].iter().map(|&w| w as u32).sum::<u32>(), 255);
            }
        }
        assert!(parse(b"nope").is_none());
    }

    /// The bind pose stands on the ground, and its joints match the skeleton that poses it.
    #[test]
    fn bind_pose_matches_the_shared_skeleton() {
        for (mesh, _) in FILES {
            let p = parse(mesh).unwrap();
            let joint = |b: Bone| p.inverse_bind[b as usize].inverse().transform_point3(Vec3::ZERO);
            let hips = Vec3::Y * (THIGH + SHIN + BOOT);
            assert!(joint(Bone::Body).distance(hips) < 1e-4);
            assert!(joint(Bone::UpperArmL).distance(hips + p.frame.shoulder) < 1e-4);
            assert!((joint(Bone::ForearmL).distance(joint(Bone::UpperArmL)) - UPPER_ARM).abs() < 1e-4);
            assert!((joint(Bone::ShinR).distance(joint(Bone::ThighR)) - THIGH).abs() < 1e-4);
            let position = |v: &[u8]| Vec3::from_array(std::array::from_fn(|k| f32::from_le_bytes(v[k * 4..k * 4 + 4].try_into().unwrap())));
            let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
            for v in p.vertices.chunks_exact(VERTEX_SIZE).map(position) {
                (lo, hi) = (lo.min(v), hi.max(v));
            }
            assert!(lo.y.abs() < 0.03, "soles at {}", lo.y);
            // Closed hands end a little past the palm contact.
            let palm = p.frame.shoulder.x + UPPER_ARM + FOREARM + PALM;
            assert!(hi.x > palm && hi.x < palm + 0.11 && (hi.x + lo.x).abs() < 0.08, "{lo} {hi}");
        }
    }
}
