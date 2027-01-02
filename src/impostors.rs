//! RAM-cached Octahedral Impostors for distant trees, palms, and clouds.
//! Bakes registered meshes on CPU into an 8x8 hemi-octahedral atlas (albedo+alpha and normal+ao),
//! caches them in RAM across map switches, and renders distant instances as single billboard quads.

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};

use crate::mesh::OptimizedMesh;
use crate::shaders::{self, wgsl};
use crate::types::MeshIndex;

const OCT_GRID: usize = 8;
const CELL_PX: usize = 32;
const ATLAS_SIZE: usize = OCT_GRID * CELL_PX; // 256x256 per registered mesh (512 KB total RGBA albedo+normal)
/// How much a picture may be stretched on the screen. Beyond it the texels show and the mesh is drawn instead.
const MOST_STRETCH: f32 = 1.25;
const MAX_IMPOSTOR_MESHES: usize = 64;
const MAX_IMPOSTOR_INSTANCES: usize = 16384;

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct ImpostorInstGpu {
    pos_r: [f32; 4],
    tint_layer: [f32; 4],
    extra: [f32; 4],
}

const _: () = assert!(std::mem::size_of::<ImpostorInstGpu>() == 48);

/// Cached RAM bake of one mesh's 8x8 octahedral impostor atlas.
struct BakedAtlas {
    switch_dist2: f32,
    center_y: f32,
    radius: f32,
    albedo: Vec<u8>,
    normal: Vec<u8>,
}

struct ImpostorGpu {
    pipeline: wgpu::RenderPipeline,
    bgl: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    inst_buf: wgpu::Buffer,
    bg: Option<wgpu::BindGroup>,
    uploaded_layers: usize,
    bytes: u64,
}

/// Manages octahedral impostor registration, RAM-cached CPU baking, and GPU instanced rendering.
pub struct ImpostorBank {
    atlases: Vec<BakedAtlas>,
    /// Fast O(1) lookup `mesh_idx -> Some(atlas_layer)` (zero allocations in hot loop).
    lookup: Vec<Option<usize>>,
    pending: Vec<ImpostorInstGpu>,
    gpu: Option<ImpostorGpu>,
    dirty: bool,
}

impl ImpostorBank {
    pub fn new(mesh_count: usize) -> Self {
        Self {
            atlases: Vec::new(),
            lookup: vec![None; mesh_count],
            pending: Vec::with_capacity(512),
            gpu: None,
            dirty: false,
        }
    }

    pub fn resize_meshes(&mut self, mesh_count: usize) {
        self.atlases.clear();
        self.lookup.clear();
        self.lookup.resize(mesh_count, None);
        self.pending.clear();
        self.dirty = true;
    }

    pub fn clear_frame(&mut self) {
        self.pending.clear();
    }

    pub fn bytes(&self) -> u64 {
        self.gpu.as_ref().map_or(0, |g| g.bytes)
    }

    /// Registers a mesh for octahedral impostor substitution beyond `switch_distance` meters.
    /// Bakes the 8x8 octahedral atlas once on CPU and keeps it cached in RAM.
    pub fn register(&mut self, mesh_idx: MeshIndex, mesh: &OptimizedMesh, switch_distance: f32) {
        let id = mesh_idx.0;
        if id >= self.lookup.len() || self.lookup[id].is_some() || self.atlases.len() >= MAX_IMPOSTOR_MESHES {
            return;
        }
        let baked = bake_octahedral_atlas(mesh, switch_distance.max(12.0));
        let layer = self.atlases.len();
        self.atlases.push(baked);
        self.lookup[id] = Some(layer);
        self.dirty = true;
    }

    /// Attempts to substitute a distant static instance with an octahedral impostor quad.
    /// Returns `true` if handled as an impostor (caller skips the full 3D mesh submission). `pixels_per_radian` is that
    /// of the picture being drawn: whatever looks larger than its cell of the atlas keeps its mesh.
    #[allow(clippy::too_many_arguments)]
    pub fn try_submit(
        &mut self,
        mesh_idx: usize,
        pos: Vec3,
        scale: f32,
        yaw: f32,
        tint: [f32; 3],
        dist2: f32,
        pixels_per_radian: f32,
    ) -> bool {
        let Some(&Some(layer)) = self.lookup.get(mesh_idx) else {
            return false;
        };
        let atlas = &self.atlases[layer];
        if dist2 < atlas.switch_dist2 || self.pending.len() >= MAX_IMPOSTOR_INSTANCES {
            return false;
        }
        let world_r = atlas.radius * scale;
        let sharp = 2.0 * world_r * pixels_per_radian / (CELL_PX as f32 * MOST_STRETCH);
        if dist2 < sharp * sharp {
            return false;
        }
        let center = Vec3::new(pos.x, pos.y + atlas.center_y * scale, pos.z);
        self.pending.push(ImpostorInstGpu {
            pos_r: [center.x, center.y, center.z, world_r],
            tint_layer: [tint[0], tint[1], tint[2], layer as f32],
            extra: [yaw, 1.0, 0.0, 0.0],
        });
        true
    }

    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene_bgl: &wgpu::BindGroupLayout,
        hdr_format: wgpu::TextureFormat,
        dir: Option<&str>,
    ) {
        if self.atlases.is_empty() {
            return;
        }
        if self.gpu.is_none() {
            let module = shaders::module(device, "impostor_shader", wgsl!(in dir; "common.wgsl", "impostor.wgsl"));
            let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("impostor_bgl"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("impostor_layout"),
                bind_group_layouts: &[scene_bgl, &bgl],
                push_constant_ranges: &[],
            });
            let constants = [("FX".to_string(), 1.0), ("FAR".to_string(), 0.0)].into();
            let inst_layout = wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<ImpostorInstGpu>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4],
            };
            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("impostor_pipeline"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_impostor"),
                    buffers: &[inst_layout],
                    compilation_options: wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() },
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_impostor"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: hdr_format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() },
                }),
                primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::Less,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            });
            let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("impostor_sampler"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::FilterMode::Nearest,
                ..Default::default()
            });
            let inst_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("impostor_inst_buf"),
                size: (MAX_IMPOSTOR_INSTANCES * std::mem::size_of::<ImpostorInstGpu>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.gpu = Some(ImpostorGpu {
                pipeline,
                bgl,
                sampler,
                inst_buf,
                bg: None,
                uploaded_layers: 0,
                bytes: 0,
            });
            self.dirty = true;
        }

        let Some(gpu) = &mut self.gpu else { return };
        if self.dirty || gpu.uploaded_layers != self.atlases.len() {
            let layers = self.atlases.len() as u32;
            let make_arr = |label, data_fn: fn(&BakedAtlas) -> &[u8]| {
                let tex = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d { width: ATLAS_SIZE as u32, height: ATLAS_SIZE as u32, depth_or_array_layers: layers },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                for (i, a) in self.atlases.iter().enumerate() {
                    queue.write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: &tex,
                            mip_level: 0,
                            origin: wgpu::Origin3d { x: 0, y: 0, z: i as u32 },
                            aspect: wgpu::TextureAspect::All,
                        },
                        crate::uploads::payload(crate::uploads::Kind::Texture, data_fn(a)),
                        wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some((ATLAS_SIZE * 4) as u32),
                            rows_per_image: Some(ATLAS_SIZE as u32),
                        },
                        wgpu::Extent3d { width: ATLAS_SIZE as u32, height: ATLAS_SIZE as u32, depth_or_array_layers: 1 },
                    );
                }
                tex.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() })
            };
            let alb_view = make_arr("impostor_albedo", |a| &a.albedo);
            let nrm_view = make_arr("impostor_normal", |a| &a.normal);
            gpu.bg = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("impostor_bg"),
                layout: &gpu.bgl,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&alb_view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&nrm_view) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&gpu.sampler) },
                ],
            }));
            gpu.uploaded_layers = self.atlases.len();
            gpu.bytes = (ATLAS_SIZE * ATLAS_SIZE * 4 * 2 * self.atlases.len()) as u64 + gpu.inst_buf.size();
            self.dirty = false;
        }
    }

    pub fn upload(&self, queue: &wgpu::Queue) {
        if let Some(gpu) = &self.gpu {
            if !self.pending.is_empty() {
                queue.write_buffer(&gpu.inst_buf, 0, crate::uploads::payload(crate::uploads::Kind::Buffer, bytemuck::cast_slice(&self.pending)));
            }
        }
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) -> (u32, u32) {
        let Some(gpu) = &self.gpu else { return (0, 0) };
        let Some(bg) = &gpu.bg else { return (0, 0) };
        if self.pending.is_empty() {
            return (0, 0);
        }
        pass.set_pipeline(&gpu.pipeline);
        pass.set_bind_group(1, bg, &[]);
        pass.set_vertex_buffer(0, gpu.inst_buf.slice(..));
        let n = self.pending.len() as u32;
        pass.draw(0..4, 0..n);
        (1, 2 * n)
    }
}

/// Decodes a cell center in [0, 1]^2 of the hemi-octahedron back to a unit upper-hemisphere view direction.
fn hemi_oct_decode(uv: Vec2) -> Vec3 {
    let p = uv * 2.0 - Vec2::ONE;
    let x = 0.5 * (p.x + p.y);
    let z = 0.5 * (p.x - p.y);
    let y = (1.0 - x.abs() - z.abs()).max(0.02);
    Vec3::new(x, y, z).normalize()
}

/// Fast pure-Rust software rasterizer baking an 8x8 hemi-octahedral albedo+normal atlas from the mesh's coarsest LOD.
fn bake_octahedral_atlas(mesh: &OptimizedMesh, switch_dist: f32) -> BakedAtlas {
    let mut lo = Vec3::splat(f32::MAX);
    let mut hi = Vec3::splat(f32::MIN);
    for v in &mesh.vertices {
        let p = Vec3::from(v.position);
        lo = lo.min(p);
        hi = hi.max(p);
    }
    let center = (lo + hi) * 0.5;
    let radius = ((hi - lo) * 0.5).length().max(0.25);

    let mut albedo = vec![0u8; ATLAS_SIZE * ATLAS_SIZE * 4];
    let mut normal = vec![128u8; ATLAS_SIZE * ATLAS_SIZE * 4];
    let indices = mesh.lods.last().map_or(&mesh.indices[..], |l| &mesh.indices[l.range.start as usize..l.range.end as usize]);

    let mut depth_buf = vec![f32::NEG_INFINITY; CELL_PX * CELL_PX];
    for cy in 0..OCT_GRID {
        for cx in 0..OCT_GRID {
            depth_buf.fill(f32::NEG_INFINITY);
            let u = (cx as f32 + 0.5) / OCT_GRID as f32;
            let v = (cy as f32 + 0.5) / OCT_GRID as f32;
            let view = hemi_oct_decode(Vec2::new(u, v));
            let up_ref = if view.y.abs() > 0.96 { Vec3::X } else { Vec3::Y };
            let right = up_ref.cross(view).normalize();
            let up = view.cross(right);

            for tri in indices.chunks_exact(3) {
                let verts = [mesh.vertices[tri[0] as usize], mesh.vertices[tri[1] as usize], mesh.vertices[tri[2] as usize]];
                let mut sp = [Vec3::ZERO; 3];
                let mut cols = [Vec3::ZERO; 3];
                let mut nrms = [Vec3::Y; 3];
                for k in 0..3 {
                    let rel = Vec3::from(verts[k].position) - center;
                    let sx = (rel.dot(right) / radius * 0.5 + 0.5) * (CELL_PX as f32 - 1.0);
                    let sy = (-rel.dot(up) / radius * 0.5 + 0.5) * (CELL_PX as f32 - 1.0);
                    let sz = rel.dot(view);
                    sp[k] = Vec3::new(sx, sy, sz);
                    cols[k] = Vec3::new(verts[k].color[0] as f32 / 255.0, verts[k].color[1] as f32 / 255.0, verts[k].color[2] as f32 / 255.0);
                    nrms[k] = Vec3::new(verts[k].normal[0] as f32 / 127.0, verts[k].normal[1] as f32 / 127.0, verts[k].normal[2] as f32 / 127.0).normalize_or(Vec3::Y);
                }
                let min_x = sp[0].x.min(sp[1].x).min(sp[2].x).floor().max(0.0) as usize;
                let max_x = sp[0].x.max(sp[1].x).max(sp[2].x).ceil().min((CELL_PX - 1) as f32) as usize;
                let min_y = sp[0].y.min(sp[1].y).min(sp[2].y).floor().max(0.0) as usize;
                let max_y = sp[0].y.max(sp[1].y).max(sp[2].y).ceil().min((CELL_PX - 1) as f32) as usize;

                let area = (sp[1].x - sp[0].x) * (sp[2].y - sp[0].y) - (sp[2].x - sp[0].x) * (sp[1].y - sp[0].y);
                if area.abs() < 1e-4 {
                    continue;
                }
                let inv_area = 1.0 / area;
                for py in min_y..=max_y {
                    for px in min_x..=max_x {
                        let fx = px as f32 + 0.5;
                        let fy = py as f32 + 0.5;
                        let w0 = ((sp[1].x - fx) * (sp[2].y - fy) - (sp[2].x - fx) * (sp[1].y - fy)) * inv_area;
                        let w1 = ((sp[2].x - fx) * (sp[0].y - fy) - (sp[0].x - fx) * (sp[2].y - fy)) * inv_area;
                        let w2 = 1.0 - w0 - w1;
                        if w0 < -0.001 || w1 < -0.001 || w2 < -0.001 {
                            continue;
                        }
                        let z = sp[0].z * w0 + sp[1].z * w1 + sp[2].z * w2;
                        let cell_i = py * CELL_PX + px;
                        if z <= depth_buf[cell_i] {
                            continue;
                        }
                        depth_buf[cell_i] = z;
                        let col = cols[0] * w0 + cols[1] * w1 + cols[2] * w2;
                        let nrm = (nrms[0] * w0 + nrms[1] * w1 + nrms[2] * w2).normalize_or(Vec3::Y);
                        let ao = ((z / radius) * 0.35 + 0.72).clamp(0.42, 1.0);
                        let ax = cx * CELL_PX + px;
                        let ay = cy * CELL_PX + py;
                        let dst = (ay * ATLAS_SIZE + ax) * 4;
                        albedo[dst] = (col.x.clamp(0.0, 1.0) * 255.0) as u8;
                        albedo[dst + 1] = (col.y.clamp(0.0, 1.0) * 255.0) as u8;
                        albedo[dst + 2] = (col.z.clamp(0.0, 1.0) * 255.0) as u8;
                        albedo[dst + 3] = 255;
                        normal[dst] = ((nrm.x * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
                        normal[dst + 1] = ((nrm.y * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
                        normal[dst + 2] = ((nrm.z * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
                        normal[dst + 3] = (ao * 255.0) as u8;
                    }
                }
            }
        }
    }

    BakedAtlas {
        switch_dist2: switch_dist * switch_dist,
        center_y: center.y,
        radius,
        albedo,
        normal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{optimize, MeshTraits};
    use crate::types::{MeshData, Vertex};

    #[test]
    fn impostor_shader_is_valid() {
        let src = wgsl!("common.wgsl", "impostor.wgsl");
        shaders::validate(&src).unwrap_or_else(|e| panic!("impostor.wgsl: {e}"));
    }

    #[test]
    fn octahedral_bake_produces_opaque_coverage() {
        let vertices = vec![
            Vertex::pack([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.2, 0.6, 0.15]),
            Vertex::pack([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.2, 0.6, 0.15]),
            Vertex::pack([0.0, 2.5, 0.0], [0.0, 0.0, 1.0], [0.3, 0.7, 0.2]),
        ];
        let indices = vec![0, 1, 2];
        let mesh = optimize(MeshData { vertices, indices }, MeshTraits::default());
        let atlas = bake_octahedral_atlas(&mesh, 50.0);
        assert!(atlas.radius > 0.5);
        let covered = atlas.albedo.chunks_exact(4).filter(|px| px[3] > 0).count();
        assert!(covered > 100, "expected rasterized pixels, got {covered}");
    }

    #[test]
    fn only_what_looks_small_becomes_a_picture() {
        let vertices = vec![
            Vertex::pack([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.2, 0.6, 0.15]),
            Vertex::pack([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.2, 0.6, 0.15]),
            Vertex::pack([0.0, 6.0, 0.0], [0.0, 0.0, 1.0], [0.3, 0.7, 0.2]),
        ];
        let mesh = optimize(MeshData { vertices, indices: vec![0, 1, 2] }, MeshTraits::default());
        let mut bank = ImpostorBank::new(1);
        bank.register(MeshIndex(0), &mesh, 50.0);
        let radius = bank.atlases[0].radius;
        let mut at = |d: f32, ppr: f32| bank.try_submit(0, Vec3::ZERO, 1.0, 0.0, [0.5, 0.6, 0.7], d * d, ppr);
        for ppr in [300.0, 900.0, 3000.0] {
            let limit = (2.0 * radius * ppr / (CELL_PX as f32 * MOST_STRETCH)).max(50.0);
            assert!(!at(limit * 0.98, ppr), "{ppr}: stretched");
            assert!(at(limit * 1.02, ppr), "{ppr}: small enough");
        }
        assert_eq!(bank.pending[0].tint_layer, [0.5, 0.6, 0.7, 0.0]);
    }
}
