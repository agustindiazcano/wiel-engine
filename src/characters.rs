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

use crate::renderer::Shading;
use crate::shaders::wgsl;

pub const BONES: usize = 13;
const LODS: usize = 3;
const VERTEX_SIZE: usize = 28;
const HEADER: usize = 12 + LODS * 12 + 24 + BONES * 64;
const LAYERS: u32 = 2;
/// Dynamic uniform stride: 13 matrices, tint, and 13 previous-frame matrices, rounded up to 256-byte alignment.
const STRIDE: usize = 1792;
const MAX_TRIANGLES: u32 = 30_000;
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

/// One converted character: its `.chr` and `.tex` files.
#[derive(Copy, Clone)]
pub struct CharacterFiles {
    pub mesh: &'static [u8],
    pub textures: &'static [u8],
}

/// Joint offsets from the hip center, which differ from the procedural soldier.
#[derive(Copy, Clone, Debug)]
pub struct Frame {
    pub shoulder: Vec3,
    pub neck: Vec3,
}

#[derive(Copy, Clone, Debug)]
pub struct Lod {
    first: u32,
    count: u32,
    arms: u32,
}

/// Contents of a `.chr` file.
pub struct CharacterMesh<'a> {
    pub frame: Frame,
    /// In `Bone` order.
    pub inverse_bind: [Mat4; BONES],
    lods: [Lod; LODS],
    vertices: &'a [u8],
    indices: &'a [u8],
}

impl CharacterMesh<'_> {
    pub fn positions(&self) -> impl Iterator<Item = Vec3> + '_ {
        let float = |b: &[u8]| f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        self.vertices.chunks_exact(VERTEX_SIZE).map(move |v| Vec3::new(float(v), float(&v[4..]), float(&v[8..])))
    }
}

impl CharacterFiles {
    /// `None` when the mesh file is malformed.
    pub fn parse(&self) -> Option<CharacterMesh<'static>> {
        parse(self.mesh)
    }

    /// Color textures passed through `map` (sRGB, 0 to 1), followed by the untouched detail layers.
    /// It edits the two colors of every BC1 block, so it needs no decoder and loses nothing else.
    pub fn recolored(&self, map: impl Fn([f32; 3]) -> [f32; 3]) -> Vec<u8> {
        let mut out = self.textures.to_vec();
        let color = layer_bytes(color_size(self.textures), 8) * LAYERS as usize;
        let convert = |c: u16| {
            let rgb = [(c >> 11) as f32 / 31.0, (c >> 5 & 63) as f32 / 63.0, (c & 31) as f32 / 31.0];
            let [r, g, b] = map(rgb).map(|v| v.clamp(0.0, 1.0));
            ((r * 31.0).round() as u16) << 11 | ((g * 63.0).round() as u16) << 5 | (b * 31.0).round() as u16
        };
        for block in out[..color].chunks_exact_mut(8) {
            let (a, b) = (u16::from_le_bytes([block[0], block[1]]), u16::from_le_bytes([block[2], block[3]]));
            let mut bits = u32::from_le_bytes([block[4], block[5], block[6], block[7]]);
            let (mut p, mut q) = (convert(a), convert(b));
            // The order of the two colors selects how the block is decoded, so it must not change.
            if (a > b) != (p > q) && p != q {
                std::mem::swap(&mut p, &mut q);
                bits ^= if a > b { 0x5555_5555 } else { !(bits >> 1) & 0x5555_5555 };
            } else if a > b && p == q {
                bits = 0;
            }
            block[..2].copy_from_slice(&p.to_le_bytes());
            block[2..4].copy_from_slice(&q.to_le_bytes());
            block[4..].copy_from_slice(&bits.to_le_bytes());
        }
        out
    }

    /// Checks sizes, index ranges and skin weights, which the GPU would not report.
    pub fn validate(&self) -> Result<(), &'static str> {
        let check = |ok: bool, error| if ok { Ok(()) } else { Err(error) };
        let p = self.parse().ok_or("malformed .chr")?;
        check(self.textures.len() == tex_bytes(color_size(self.textures)), "unexpected .tex size")?;
        let verts = p.vertices.len() / VERTEX_SIZE;
        check(p.indices.chunks_exact(2).all(|i| (u16::from_le_bytes([i[0], i[1]]) as usize) < verts), "index out of range")?;
        check(p.lods.iter().map(|l| l.count as usize).sum::<usize>() == p.indices.len() / 2, "levels do not cover the indices")?;
        check(p.lods.iter().all(|l| l.arms > 0 && l.arms < l.count), "bad arm range")?;
        check(p.lods[0].count / 3 <= MAX_TRIANGLES, "too many triangles")?;
        check(
            p.vertices.chunks_exact(VERTEX_SIZE).all(|v| {
                v[20..24].iter().all(|&b| (b as usize) < BONES) && v[24..28].iter().map(|&w| w as u32).sum::<u32>() == 255
            }),
            "bad skin weights",
        )
    }
}

fn parse(data: &[u8]) -> Option<CharacterMesh<'_>> {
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
    Some(CharacterMesh {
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
    texture_bytes: u64,
}

struct Draw {
    id: usize,
    /// `None` when only the shadow is needed.
    range: Option<std::ops::Range<u32>>,
    shadow: bool,
    /// Far enough for the cheap shader.
    cheap: bool,
    /// Has previous-frame bones for the velocity pass.
    moving: bool,
}

pub struct Characters {
    models: Vec<Model>,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniforms: wgpu::Buffer,
    capacity: usize,
    groups: Vec<wgpu::BindGroup>,
    shadow: wgpu::RenderPipeline,
    toaster: wgpu::RenderPipeline,
    photoreal: wgpu::RenderPipeline,
    /// Full, cheap, depth-only, and per-object velocity, for the advanced renderer.
    advanced: Option<[wgpu::RenderPipeline; 4]>,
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
    /// Bytes of the textures, the meshes and the bones.
    pub fn bytes(&self) -> u64 {
        self.models.iter().map(|m| m.texture_bytes + m.vertices.size() + m.indices.size()).sum::<u64>() + self.uniforms.size()
    }

    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, files: &[CharacterFiles], shader_dir: Option<&str>, t: &Targets) -> Option<Self> {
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
        let models: Vec<Model> = files.iter().map(|f| {
            let tex = f.textures;
            let p = f.parse().expect("character file is valid");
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
                texture_bytes: tex.len() as u64,
            }
        }).collect();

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

        let module = |label, src| crate::shaders::module(device, label, src);
        let toaster_module = module("character:toaster", wgsl!(in shader_dir; "common.wgsl", "character_vs.wgsl", "fs_toaster.wgsl", "fs_character_toaster.wgsl"));
        let photoreal_module = module("character:photoreal", wgsl!(in shader_dir; "common.wgsl", "character_vs.wgsl", "fs_photoreal.wgsl", "fs_character_photoreal.wgsl"));
        let pipeline = |module: &wgpu::ShaderModule, scene: &wgpu::BindGroupLayout, color, stage| create_pipeline(device, module, [scene, &layout], color, stage, Shading::Plain, if stage == Stage::Shadow { t.shadow_depth } else { t.depth });
        let shadow = pipeline(&toaster_module, t.shadow_bgl, None, Stage::Shadow);
        let toaster = pipeline(&toaster_module, t.scene_bgl, Some(t.surface), Stage::Color);
        let photoreal = pipeline(&photoreal_module, t.scene_bgl, Some(t.hdr), Stage::Color);

        let uniforms = uniform_buffer(device, INITIAL_CAPACITY);
        let groups = bind_groups(device, &layout, &models, &sampler, &uniforms);
        let staging = Vec::with_capacity(INITIAL_CAPACITY * STRIDE);
        Some(Self { models, layout, sampler, uniforms, capacity: INITIAL_CAPACITY, groups, shadow, toaster, photoreal, advanced: None, staging, draws: Vec::with_capacity(INITIAL_CAPACITY) })
    }

    pub(crate) fn build_advanced(&mut self, device: &wgpu::Device, shader_dir: Option<&str>, scene: &wgpu::BindGroupLayout, depth: wgpu::TextureFormat, hdr: wgpu::TextureFormat) {
        let module = crate::shaders::module(device, "character:advanced", wgsl!(in shader_dir; "common.wgsl", "character_vs.wgsl", "fs_photoreal.wgsl", "fs_character_photoreal.wgsl"));
        let vel_module = crate::shaders::module(device, "character:velocity", wgsl!(in shader_dir; "common.wgsl", "character_vs.wgsl", "velocity_character.wgsl"));
        let make = |color, stage, shading| create_pipeline(device, &module, [scene, &self.layout], color, stage, shading, depth);
        let vel = create_pipeline(device, &vel_module, [scene, &self.layout], Some(crate::post::VELOCITY_FORMAT), Stage::Velocity, Shading::Near, depth);
        self.advanced = Some([make(Some(hdr), Stage::Color, Shading::Near), make(Some(hdr), Stage::Color, Shading::Far), make(None, Stage::Depth, Shading::Near), vel]);
    }

    pub fn frame(&self, id: usize) -> Frame {
        self.models[id].frame
    }

    pub fn bind_pose(&self, id: usize) -> [Mat4; BONES] {
        self.models[id].inverse_bind.map(|m| m.inverse())
    }

    pub fn clear(&mut self) {
        self.staging.clear();
        self.draws.clear();
    }

    /// `bones` are the posed matrices in `Bone` order. `lod` is `None` outside the frustum.
    #[allow(clippy::too_many_arguments)]
    pub fn push(&mut self, id: usize, bones: &[Mat4; BONES], prev_bones: Option<&[Mat4; BONES]>, tint: [f32; 4], lod: Option<usize>, shadow: bool, arms_only: bool, cheap: bool) {
        let model = &self.models[id];
        for (bone, inverse) in bones.iter().zip(&model.inverse_bind) {
            self.staging.extend_from_slice(bytemuck::bytes_of(&(*bone * *inverse).to_cols_array()));
        }
        self.staging.extend_from_slice(bytemuck::bytes_of(&tint));
        if let Some(prev) = prev_bones {
            for (bone, inverse) in prev.iter().zip(&model.inverse_bind) {
                self.staging.extend_from_slice(bytemuck::bytes_of(&(*bone * *inverse).to_cols_array()));
            }
        }
        self.draws.push(Draw {
            id,
            range: lod.map(|l| {
                let l = model.lods[l];
                l.first..l.first + if arms_only { l.arms } else { l.count }
            }),
            shadow,
            cheap,
            moving: prev_bones.is_some() && !arms_only,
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
        queue.write_buffer(&self.uniforms, 0, crate::uploads::payload(crate::uploads::Kind::Buffer, &self.staging));
    }

    /// Instances submitted for the main pass.
    pub fn visible(&self) -> u32 {
        self.draws.iter().filter(|d| d.range.is_some()).count() as u32
    }

    /// Returns (draw calls, triangles).
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, photoreal: bool, advanced: bool) -> (u32, u32) {
        if let Some([full, cheap, _, _]) = self.advanced.as_ref().filter(|_| advanced) {
            let a = self.draw_ranges(pass, full, |d| d.range.clone().filter(|_| !d.cheap));
            let b = self.draw_ranges(pass, cheap, |d| d.range.clone().filter(|_| d.cheap));
            return (a.0 + b.0, a.1 + b.1);
        }
        let pipeline = if photoreal { &self.photoreal } else { &self.toaster };
        self.draw_ranges(pass, pipeline, |d| d.range.clone())
    }

    /// Only depth, for the advanced renderer.
    pub fn draw_depth(&self, pass: &mut wgpu::RenderPass<'_>) -> (u32, u32) {
        self.advanced.as_ref().map_or((0, 0), |[_, _, depth, _]| self.draw_ranges(pass, depth, |d| d.range.clone()))
    }

    /// Per-vertex skeletal velocity pass for moving characters.
    pub fn draw_velocity(&self, pass: &mut wgpu::RenderPass<'_>) -> (u32, u32) {
        self.advanced.as_ref().map_or((0, 0), |[_, _, _, vel]| self.draw_ranges(pass, vel, |d| d.range.clone().filter(|_| d.moving)))
    }

    pub fn draw_shadow(&self, pass: &mut wgpu::RenderPass<'_>) -> (u32, u32) {
        self.draw_ranges(pass, &self.shadow, |d| {
            let l = self.models[d.id].lods[LODS - 1];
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
            let model = &self.models[d.id];
            pass.set_bind_group(1, &self.groups[d.id], &[(slot * STRIDE) as u32]);
            pass.set_vertex_buffer(0, model.vertices.slice(..));
            pass.set_index_buffer(model.indices.slice(..), wgpu::IndexFormat::Uint16);
            calls += 1;
            triangles += r.len() as u32 / 3;
            pass.draw_indexed(r, 0, 0..1);
        }
        (calls, triangles)
    }
}

#[derive(Copy, Clone, PartialEq)]
enum Stage {
    Shadow,
    Color,
    Depth,
    Velocity,
}

fn create_pipeline(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    groups: [&wgpu::BindGroupLayout; 2],
    color: Option<wgpu::TextureFormat>,
    stage: Stage,
    shading: Shading,
    depth: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let shadow = stage == Stage::Shadow;
    let velocity = stage == Stage::Velocity;
    let constants = shading.constants();
    let options = wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() };
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("character_layout"), bind_group_layouts: &groups, push_constant_ranges: &[] });
    let targets = [color.map(wgpu::ColorTargetState::from)];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(if velocity { "character_velocity_pipeline" } else { "character_pipeline" }),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(match stage {
                Stage::Shadow => "vs_character_shadow",
                Stage::Velocity => "vs_character_velocity",
                _ => "vs_character",
            }),
            buffers: &[wgpu::VertexBufferLayout {
                array_stride: VERTEX_SIZE as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 3 => Unorm16x2, 4 => Uint8x4, 5 => Unorm8x4],
            }],
            compilation_options: options.clone(),
        },
        fragment: color.map(|_| wgpu::FragmentState {
            module,
            entry_point: Some(if velocity { "fs_character_velocity" } else { "fs_character" }),
            targets: &targets,
            compilation_options: options,
        }),
        primitive: wgpu::PrimitiveState { cull_mode: (!shadow).then_some(wgpu::Face::Back), ..Default::default() },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: depth,
            depth_write_enabled: !velocity,
            // The advanced renderer may have drawn this depth already.
            depth_compare: if shadow || velocity || shading != Shading::Plain { wgpu::CompareFunction::LessEqual } else { wgpu::CompareFunction::Less },
            stencil: Default::default(),
            bias: if shadow { wgpu::DepthBiasState { constant: 2, slope_scale: 1.0, clamp: 0.0 } } else { Default::default() },
        }),
        multisample: Default::default(),
        multiview: None,
        cache: None,
    })
}

fn uniform_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("character_uniforms"),
        size: (capacity * STRIDE) as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn bind_groups(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, models: &[Model], sampler: &wgpu::Sampler, uniforms: &wgpu::Buffer) -> Vec<wgpu::BindGroup> {
    models.iter().map(|model| {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("character_bind_group"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: uniforms, offset: 0, size: std::num::NonZeroU64::new((BONES * 64 * 2 + 16) as u64) }),
                },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&model.color) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&model.detail) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        })
    }).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn malformed_files_are_rejected() {
        assert!(super::parse(b"nope").is_none());
    }
}
