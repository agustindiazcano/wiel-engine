use std::sync::Arc;

use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;
use winit::window::Window;

use crate::engine::characters::{CharacterId, Characters, Frame, Targets, BONES};
use crate::engine::math::Frustum;
use crate::engine::textures::ProceduralTextures;
use crate::engine::mesh::{cluster_indices, CHUNKS, CHUNK_QUADS, TERRAIN_SIZE};
use crate::engine::types::{
    GraphicsMode, HudVertex, InstanceRaw, MapId, MeshData, MeshId, RenderStats, SceneUniform,
    TimeOfDay, Vertex, ZombieInstanceRaw,
};

const SHADOW_MAP_SIZE: u32 = 1024;
const SHADOW_HALF_EXTENT: f32 = 42.0;
const SHADOW_DIST: f32 = 65.0;
const SHADOW_NEAR: f32 = 1.0;
const SHADOW_FAR: f32 = 140.0;

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const HDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const INITIAL_INSTANCE_CAPACITY: usize = 1024;
const INITIAL_CREATURE_CAPACITY: usize = 512;
/// Beyond this distance creatures switch to their low-poly mesh (TOASTER, PHOTOREAL).
const CREATURE_LOD_DIST: [f32; 2] = [15.0, 24.0];
/// Textured characters (TOASTER, PHOTOREAL): distances where the 35% and the 10% mesh take over.
const CHARACTER_LOD_DIST: [[f32; 2]; 2] = [[6.0, 18.0], [14.0, 55.0]];
/// Same switch for static props, plus their radius (large props change later).
const PROP_LOD_DIST: [f32; 2] = [20.0, 34.0];
/// Clustering cells in meters: far main-pass meshes, and shadow casters (one shadow texel = 8 cm).
const FAR_CELL: f32 = 0.14;
/// Far cell for meshes under 1.5 m (soldier parts, weapons), which the tactical view always sees.
const FAR_CELL_SMALL: f32 = 0.04;
/// Massive organic growth (spires, arches, resin): over 100 instances frame the LV-426 arena.
const CELL_HIVE: f32 = 0.34;
const SHADOW_CELL: f32 = 0.17;
/// Instances whose bounding radius covers less than this fraction of the distance are skipped
/// (about 3 px at 720p).
const MIN_ANGULAR_RADIUS: f32 = 0.009;
/// Pebbles and small debris do not cast shadows: they are thinner than a few shadow texels.
const MIN_CASTER_RADIUS: f32 = 0.60;
const INITIAL_HUD_VERTEX_CAPACITY: usize = 1024;

struct LightingPreset {
    sun_dir: Vec3,
    sun_color: [f32; 3],
    ambient: f32,
    sky_color: [f32; 3],
    ground_color: [f32; 3],
    fog_color: [f32; 3],
    fog_start: f32,
    fog_end: f32,
    flashlight: f32,
}

fn lighting_preset(time_of_day: TimeOfDay, map_id: MapId) -> LightingPreset {
    match map_id {
        MapId::EarthOutpost => match time_of_day {
            TimeOfDay::Day => LightingPreset {
                sun_dir: Vec3::new(0.55, 0.78, 0.30).normalize(),
                sun_color: [1.05, 0.96, 0.82],
                ambient: 0.44,
                sky_color: [0.48, 0.60, 0.78],
                ground_color: [0.24, 0.19, 0.13],
                fog_color: [0.58, 0.64, 0.70],
                fog_start: 48.0,
                fog_end: 148.0,
                flashlight: 0.0,
            },
            TimeOfDay::Sunset => LightingPreset {
                sun_dir: Vec3::new(0.84, 0.27, -0.47).normalize(),
                sun_color: [1.25, 0.66, 0.36],
                ambient: 0.34,
                sky_color: [0.55, 0.32, 0.44],
                ground_color: [0.20, 0.12, 0.09],
                fog_color: [0.52, 0.30, 0.26],
                fog_start: 38.0,
                fog_end: 130.0,
                flashlight: 0.45,
            },
            TimeOfDay::Night => LightingPreset {
                sun_dir: Vec3::new(-0.42, 0.72, -0.55).normalize(),
                sun_color: [0.22, 0.34, 0.58],
                ambient: 0.18,
                sky_color: [0.08, 0.13, 0.24],
                ground_color: [0.03, 0.04, 0.06],
                fog_color: [0.04, 0.06, 0.11],
                fog_start: 26.0,
                fog_end: 105.0,
                flashlight: 1.0,
            },
        },
        MapId::AlienHive => match time_of_day {
            TimeOfDay::Day => LightingPreset {
                sun_dir: Vec3::new(0.45, 0.72, 0.38).normalize(),
                sun_color: [0.68, 0.86, 0.84],
                ambient: 0.34,
                sky_color: [0.18, 0.34, 0.38],
                ground_color: [0.06, 0.09, 0.08],
                fog_color: [0.14, 0.24, 0.26],
                fog_start: 30.0,
                fog_end: 115.0,
                flashlight: 0.45,
            },
            TimeOfDay::Sunset => LightingPreset {
                sun_dir: Vec3::new(0.80, 0.28, -0.52).normalize(),
                sun_color: [1.15, 0.38, 0.48],
                ambient: 0.26,
                sky_color: [0.34, 0.16, 0.36],
                ground_color: [0.08, 0.05, 0.07],
                fog_color: [0.22, 0.12, 0.20],
                fog_start: 26.0,
                fog_end: 105.0,
                flashlight: 0.65,
            },
            TimeOfDay::Night => LightingPreset {
                sun_dir: Vec3::new(-0.38, 0.70, -0.58).normalize(),
                sun_color: [0.14, 0.32, 0.36],
                ambient: 0.14,
                sky_color: [0.04, 0.11, 0.14],
                ground_color: [0.02, 0.04, 0.04],
                fog_color: [0.02, 0.05, 0.06],
                fog_start: 20.0,
                fog_end: 90.0,
                flashlight: 1.0,
            },
        },
    }
}

struct BloomResources {
    hdr_view: wgpu::TextureView,
    bloom_a_view: wgpu::TextureView,
    bloom_b_view: wgpu::TextureView,
    bright_bg: wgpu::BindGroup,
    blur_h_bg: wgpu::BindGroup,
    blur_v_bg: wgpu::BindGroup,
    composite_bg: wgpu::BindGroup,
}

struct GpuMesh {
    vertex_buffer: wgpu::Buffer,
    /// All detail levels back to back: full, far (main pass), shadow.
    index_buffer: wgpu::Buffer,
    index_count: u32,
    far: std::ops::Range<u32>,
    shadow: std::ops::Range<u32>,
}

impl GpuMesh {
    fn upload(device: &wgpu::Device, i: usize, m: &crate::engine::types::MeshData) -> Self {
        let full = m.indices.len() as u32;
        let mut indices = m.indices.clone();
        let mut append = |level: Vec<u16>| {
            // Thin meshes (wire, blades) can collapse entirely: keep the full mesh for those.
            if level.len() < 36 || level.len() * 5 > m.indices.len() * 4 {
                return 0..full;
            }
            let start = indices.len() as u32;
            indices.extend_from_slice(&level);
            start..indices.len() as u32
        };
        let (lo, hi) = m.vertices.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), v| {
            let p = Vec3::from_array(v.position);
            (lo.min(p), hi.max(p))
        });
        let hive = [MeshId::AlienHiveSpire, MeshId::HiveArch, MeshId::ResinWall].iter().any(|&h| h as usize == i);
        let (far_cell, shadow_cell) = if hive {
            (CELL_HIVE, CELL_HIVE)
        } else if (hi - lo).max_element() < 1.5 {
            (FAR_CELL_SMALL, SHADOW_CELL)
        } else {
            (FAR_CELL, SHADOW_CELL)
        };
        let creature = i == MeshId::ZombieLod as usize || i == MeshId::XenomorphLod as usize;
        let (far, shadow) = if creature {
            (0..full, append(cluster_indices(m, SHADOW_CELL * 0.6, false)))
        } else if keeps_full_detail(i) {
            (0..full, 0..full)
        } else {
            (append(cluster_indices(m, far_cell, true)), append(cluster_indices(m, shadow_cell, false)))
        };
        Self {
            vertex_buffer: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(&format!("mesh_vb_{i}")),
                contents: bytemuck::cast_slice(&m.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            }),
            index_buffer: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(&format!("mesh_ib_{i}")),
                contents: bytemuck::cast_slice(&indices),
                usage: wgpu::BufferUsages::INDEX,
            }),
            index_count: full,
            far,
            shadow,
        }
    }
}

/// Meshes without clustered LODs: terrain is chunk-culled, creatures and trees have modeled LODs.
fn keeps_full_detail(mesh_idx: usize) -> bool {
    [
        MeshId::Terrain,
        MeshId::TerrainAlien,
        MeshId::Tree,
        MeshId::TreeLod,
        MeshId::GrassPatch,
        MeshId::BarbedWire,
        MeshId::ZombieUnified,
        MeshId::XenomorphUnified,
    ]
    .iter()
    .any(|&m| m as usize == mesh_idx)
}

#[derive(Copy, Clone, Debug)]
struct DrawBatch {
    mesh_idx: usize,
    far: bool,
    start: u32,
    end: u32,
}

/// Forward pipelines of one graphics mode (static meshes, creatures, sky).
struct ScenePipelines {
    statics: wgpu::RenderPipeline,
    zombie: wgpu::RenderPipeline,
    xeno: wgpu::RenderPipeline,
    sky: wgpu::RenderPipeline,
}

/// GPU-animated creature batch (32 bytes per creature). Near creatures use the detailed mesh;
/// far ones and every shadow caster use the LOD mesh. One buffer: `[near | far | shadow]`.
struct CreatureBatch {
    label: &'static str,
    mesh_near: usize,
    mesh_far: usize,
    near: Vec<ZombieInstanceRaw>,
    far: Vec<ZombieInstanceRaw>,
    shadow: Vec<ZombieInstanceRaw>,
    packed: Vec<ZombieInstanceRaw>,
    buffer: wgpu::Buffer,
    capacity: usize,
}

impl CreatureBatch {
    fn new(device: &wgpu::Device, label: &'static str, mesh_near: MeshId, mesh_far: MeshId) -> Self {
        let cap = INITIAL_CREATURE_CAPACITY;
        Self {
            label,
            mesh_near: mesh_near as usize,
            mesh_far: mesh_far as usize,
            near: Vec::with_capacity(cap),
            far: Vec::with_capacity(cap),
            shadow: Vec::with_capacity(cap),
            packed: Vec::with_capacity(cap * 2),
            buffer: create_creature_buffer(device, label, cap),
            capacity: cap,
        }
    }

    fn clear(&mut self) {
        self.near.clear();
        self.far.clear();
        self.shadow.clear();
    }

    fn visible(&self) -> u32 {
        (self.near.len() + self.far.len()) as u32
    }

    fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        self.packed.clear();
        self.packed.extend_from_slice(&self.near);
        self.packed.extend_from_slice(&self.far);
        self.packed.extend_from_slice(&self.shadow);
        if self.packed.is_empty() {
            return;
        }
        if self.packed.len() > self.capacity {
            self.capacity = self.packed.len().max(self.capacity * 2).next_power_of_two();
            self.buffer = create_creature_buffer(device, self.label, self.capacity);
        }
        queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&self.packed));
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, meshes: &[GpuMesh], pipeline: &wgpu::RenderPipeline) -> u32 {
        let near = self.near.len() as u32;
        let far = near + self.far.len() as u32;
        self.draw_ranges(pass, meshes, pipeline, &[(self.mesh_near, 0..near), (self.mesh_far, near..far)], false)
    }

    fn draw_shadow(&self, pass: &mut wgpu::RenderPass<'_>, meshes: &[GpuMesh], pipeline: &wgpu::RenderPipeline) -> u32 {
        let start = self.visible();
        let end = start + self.shadow.len() as u32;
        self.draw_ranges(pass, meshes, pipeline, &[(self.mesh_far, start..end)], true)
    }

    /// Triangles submitted this frame (main + shadow).
    fn triangles(&self, meshes: &[GpuMesh]) -> u32 {
        let near = self.near.len() as u32;
        let far = &meshes[self.mesh_far];
        let casters = self.shadow.len() as u32 * far.shadow.len() as u32;
        (near * meshes[self.mesh_near].index_count + (self.visible() - near) * far.index_count + casters) / 3
    }

    fn draw_ranges(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        meshes: &[GpuMesh],
        pipeline: &wgpu::RenderPipeline,
        ranges: &[(usize, std::ops::Range<u32>)],
        shadow: bool,
    ) -> u32 {
        let mut draws = 0;
        for (mesh_idx, range) in ranges {
            if range.is_empty() {
                continue;
            }
            if draws == 0 {
                pass.set_pipeline(pipeline);
                pass.set_vertex_buffer(1, self.buffer.slice(..));
            }
            let mesh = &meshes[*mesh_idx];
            pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
            pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint16);
            pass.draw_indexed(if shadow { mesh.shadow.clone() } else { 0..mesh.index_count }, 0, range.clone());
            draws += 1;
        }
        draws
    }
}

pub struct Renderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    /// Debug console: write the next presented frame to this PNG path.
    pub screenshot_request: Option<std::path::PathBuf>,
    /// Time blocked in `get_current_texture` last frame (GPU/compositor back-pressure).
    pub last_acquire_ms: f64,
    can_capture: bool,
    size: (u32, u32),

    // Depth, shadow & offscreen HDR/bloom resources
    depth_view: wgpu::TextureView,
    shadow_view: wgpu::TextureView,
    bloom_bgl: wgpu::BindGroupLayout,
    bloom_sampler: wgpu::Sampler,
    bloom: BloomResources,

    // Shared uniform & bind groups
    scene_buffer: wgpu::Buffer,
    shadow_bind_group: wgpu::BindGroup,
    scene_bind_group: wgpu::BindGroup,

    // Pipelines
    shadow_pipeline: wgpu::RenderPipeline,
    zombie_shadow_pipeline: wgpu::RenderPipeline,
    xeno_shadow_pipeline: wgpu::RenderPipeline,
    toaster: ScenePipelines,
    photoreal: ScenePipelines,
    bloom_bright_pipeline: wgpu::RenderPipeline,
    bloom_blur_h_pipeline: wgpu::RenderPipeline,
    bloom_blur_v_pipeline: wgpu::RenderPipeline,
    bloom_composite_pipeline: wgpu::RenderPipeline,
    hud_pipeline: wgpu::RenderPipeline,

    // Uploaded procedural meshes indexed by MeshId as usize
    meshes: Vec<GpuMesh>,

    // Dynamic instance batching
    pending_instances: [Vec<InstanceRaw>; MeshId::ALL_COUNT],
    far_pending: [Vec<InstanceRaw>; MeshId::ALL_COUNT],
    shadow_pending: [Vec<InstanceRaw>; MeshId::ALL_COUNT],
    packed_instances: Vec<InstanceRaw>,
    draw_batches: Vec<DrawBatch>,
    shadow_batches: Vec<DrawBatch>,
    instance_buffer: wgpu::Buffer,
    instance_capacity: usize,

    // GPU-animated creatures
    zombies: CreatureBatch,
    xenos: CreatureBatch,
    characters: Option<Characters>,
    /// Console switch that forces the procedural soldiers.
    pub procedural_soldiers: bool,

    // Dynamic 2D HUD batching
    hud_vertices: Vec<HudVertex>,
    hud_buffer: wgpu::Buffer,
    hud_capacity: usize,

    // Per-frame culling & mode state
    frustum: Frustum,
    camera_pos: Vec3,
    shadow_center: Vec3,
    culled_count: u32,
    graphics_mode: GraphicsMode,
    clear_color: [f32; 3],
}

impl Renderer {
    pub async fn new(window: Arc<Window>, meshes: &[MeshData]) -> Self {
        let win_size = window.inner_size();
        let width = win_size.width.max(1);
        let height = win_size.height.max(1);

        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY | wgpu::Backends::GL,
            ..Default::default()
        });

        let surface = instance
            .create_surface(window)
            .expect("Failed to create wgpu surface");

        let adapter = request_adapter_with_fallback(&instance, &surface).await;

        let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("toaster_engine_device"),
                    // Textured characters need BC; without it soldiers use the procedural models.
                    required_features: adapter.features() & wgpu::Features::TEXTURE_COMPRESSION_BC,
                    required_limits: limits,
                    memory_hints: wgpu::MemoryHints::default(),
                },
                None,
            )
            .await
            .expect("Failed to request wgpu device");

        let surface_caps = surface.get_capabilities(&adapter);
        let surface_format = surface_caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(surface_caps.formats[0]);

        // `--novsync` uncaps the frame rate for benchmarking (Immediate > Mailbox > Fifo).
        let novsync = std::env::args().any(|a| a == "--novsync");
        let modes = &surface_caps.present_modes;
        let present_mode = if novsync && modes.contains(&wgpu::PresentMode::Immediate) {
            wgpu::PresentMode::Immediate
        } else if novsync && modes.contains(&wgpu::PresentMode::Mailbox) {
            wgpu::PresentMode::Mailbox
        } else if modes.contains(&wgpu::PresentMode::Fifo) {
            wgpu::PresentMode::Fifo
        } else {
            modes[0]
        };

        // COPY_SRC (when supported) lets the debug console read back screenshots.
        let can_capture = surface_caps.usages.contains(wgpu::TextureUsages::COPY_SRC);
        let surface_usage = if can_capture {
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC
        } else {
            wgpu::TextureUsages::RENDER_ATTACHMENT
        };
        let config = wgpu::SurfaceConfiguration {
            usage: surface_usage,
            format: surface_format,
            width,
            height,
            present_mode,
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let depth_view = create_depth_view(&device, width, height);
        let shadow_view = create_shadow_view(&device);
        let proc_textures = ProceduralTextures::generate(&device, &queue);

        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });

        let bloom_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("bloom_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let default_preset = lighting_preset(TimeOfDay::Day, MapId::EarthOutpost);
        let initial_uniform = SceneUniform {
            view_proj: Mat4::IDENTITY.to_cols_array_2d(),
            light_view_proj: Mat4::IDENTITY.to_cols_array_2d(),
            camera_pos: [0.0, 10.0, 10.0, 0.0],
            sun_dir: [
                default_preset.sun_dir.x,
                default_preset.sun_dir.y,
                default_preset.sun_dir.z,
                default_preset.ambient,
            ],
            sun_color: [
                default_preset.sun_color[0],
                default_preset.sun_color[1],
                default_preset.sun_color[2],
                default_preset.fog_start,
            ],
            fog_color: [
                default_preset.fog_color[0],
                default_preset.fog_color[1],
                default_preset.fog_color[2],
                default_preset.fog_end,
            ],
            sky_color: [
                default_preset.sky_color[0],
                default_preset.sky_color[1],
                default_preset.sky_color[2],
                GraphicsMode::Toaster as u32 as f32,
            ],
            ground_color: [
                default_preset.ground_color[0],
                default_preset.ground_color[1],
                default_preset.ground_color[2],
                TimeOfDay::Day as u32 as f32,
            ],
            flash_pos: [0.0, 0.0, 0.0, 0.0],
            flash_dir: [0.0, 0.0, -1.0, default_preset.flashlight],
            inv_view_proj: Mat4::IDENTITY.to_cols_array_2d(),
            map_params: [0.0; 4],
        };
        let scene_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("scene_uniform_buffer"),
            contents: bytemuck::bytes_of(&initial_uniform),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        // Shadow pass bind group: binding 0 = SceneUniform (VERTEX)
        let shadow_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow_bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let shadow_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow_bind_group"),
            layout: &shadow_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: scene_buffer.as_entire_binding(),
            }],
        });

        // Scene bind group (both modes): 0 = SceneUniform, 1 = shadow map, 2 = shadow sampler,
        // 3 = albedo/roughness D2Array, 4 = normal/height D2Array, 5 = filtering sampler
        let scene_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let scene_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene_bind_group"),
            layout: &scene_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: scene_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&shadow_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&shadow_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(
                        &proc_textures.albedo_roughness_view,
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&proc_textures.normal_height_view),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(&proc_textures.sampler),
                },
            ],
        });

        // Bloom post-process bind group layout: 0 = src_tex, 1 = src_sampler, 2 = bloom_tex
        let bloom_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bloom_bgl"),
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
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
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
            ],
        });
        let bloom = create_bloom_resources(&device, &bloom_bgl, &bloom_sampler, width, height);

        // Shaders: every module is `common + vertex stage + fragment stage` (no duplicated WGSL).
        let shader = |label: &str, src: &'static str| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(src.into()),
            })
        };
        let sky_shader = shader("sky_shader", concat!(include_str!("shaders/common.wgsl"), include_str!("shaders/sky.wgsl")));
        let bloom_shader = shader("bloom_shader", include_str!("shaders/bloom.wgsl"));
        let hud_shader = shader("hud_shader", include_str!("shaders/hud.wgsl"));

        macro_rules! scene_shaders {
            ($fs:literal) => {
                [
                    shader(
                        concat!("static:", $fs),
                        concat!(include_str!("shaders/common.wgsl"), include_str!("shaders/vs_static.wgsl"), include_str!($fs)),
                    ),
                    shader(
                        concat!("zombie:", $fs),
                        concat!(
                            include_str!("shaders/common.wgsl"),
                            include_str!("shaders/anim_zombie.wgsl"),
                            include_str!("shaders/creature_vs.wgsl"),
                            include_str!($fs)
                        ),
                    ),
                    shader(
                        concat!("xeno:", $fs),
                        concat!(
                            include_str!("shaders/common.wgsl"),
                            include_str!("shaders/anim_xeno.wgsl"),
                            include_str!("shaders/creature_vs.wgsl"),
                            include_str!($fs)
                        ),
                    ),
                ]
            };
        }
        let toaster_shaders = scene_shaders!("shaders/fs_toaster.wgsl");
        let photoreal_shaders = scene_shaders!("shaders/fs_photoreal.wgsl");

        let shadow_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shadow_pipeline_layout"),
            bind_group_layouts: &[&shadow_bgl],
            push_constant_ranges: &[],
        });
        let scene_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene_pipeline_layout"),
            bind_group_layouts: &[&scene_bgl],
            push_constant_ranges: &[],
        });

        let shadow_pipe = |module: &wgpu::ShaderModule, instances: wgpu::VertexBufferLayout<'static>| {
            create_geometry_pipeline(&device, &shadow_pipeline_layout, module, instances, None)
        };
        let shadow_pipeline = shadow_pipe(&toaster_shaders[0], InstanceRaw::desc());
        let zombie_shadow_pipeline = shadow_pipe(&toaster_shaders[1], ZombieInstanceRaw::desc());
        let xeno_shadow_pipeline = shadow_pipe(&toaster_shaders[2], ZombieInstanceRaw::desc());

        let scene_set = |modules: &[wgpu::ShaderModule; 3], format: wgpu::TextureFormat| {
            let geo = |module: &wgpu::ShaderModule, instances: wgpu::VertexBufferLayout<'static>| {
                create_geometry_pipeline(&device, &scene_pipeline_layout, module, instances, Some(format))
            };
            ScenePipelines {
                statics: geo(&modules[0], InstanceRaw::desc()),
                zombie: geo(&modules[1], ZombieInstanceRaw::desc()),
                xeno: geo(&modules[2], ZombieInstanceRaw::desc()),
                sky: create_sky_pipeline(&device, &scene_pipeline_layout, &sky_shader, format),
            }
        };
        let toaster = scene_set(&toaster_shaders, surface_format);
        let photoreal = scene_set(&photoreal_shaders, HDR_FORMAT);

        // Fullscreen HDR bloom post-process pipelines
        let bloom_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("bloom_pipeline_layout"),
                bind_group_layouts: &[&bloom_bgl],
                push_constant_ranges: &[],
            });
        let bloom_bright_pipeline = create_fullscreen_pipeline(
            &device,
            &bloom_pipeline_layout,
            &bloom_shader,
            "bloom_bright_pipeline",
            "fs_bright",
            HDR_FORMAT,
        );
        let bloom_blur_h_pipeline = create_fullscreen_pipeline(
            &device,
            &bloom_pipeline_layout,
            &bloom_shader,
            "bloom_blur_h_pipeline",
            "fs_blur_h",
            HDR_FORMAT,
        );
        let bloom_blur_v_pipeline = create_fullscreen_pipeline(
            &device,
            &bloom_pipeline_layout,
            &bloom_shader,
            "bloom_blur_v_pipeline",
            "fs_blur_v",
            HDR_FORMAT,
        );
        let bloom_composite_pipeline = create_fullscreen_pipeline(
            &device,
            &bloom_pipeline_layout,
            &bloom_shader,
            "bloom_composite_pipeline",
            "fs_composite",
            surface_format,
        );

        // 2D HUD pipeline (no depth, alpha blending)
        let hud_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("hud_pipeline_layout"),
            bind_group_layouts: &[],
            push_constant_ranges: &[],
        });
        let hud_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("hud_pipeline"),
            layout: Some(&hud_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &hud_shader,
                entry_point: Some("vs_main"),
                buffers: &[HudVertex::desc()],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &hud_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // Upload static meshes
        let gpu_meshes = meshes
            .iter()
            .enumerate()
            .map(|(i, m)| GpuMesh::upload(&device, i, m))
            .collect();

        let instance_buffer = create_instance_buffer(&device, INITIAL_INSTANCE_CAPACITY);
        let zombies = CreatureBatch::new(&device, "zombie_instances", MeshId::ZombieUnified, MeshId::ZombieLod);
        let xenos = CreatureBatch::new(&device, "xeno_instances", MeshId::XenomorphUnified, MeshId::XenomorphLod);
        let characters = Characters::new(
            &device,
            &queue,
            &Targets { shadow_bgl: &shadow_bgl, scene_bgl: &scene_bgl, depth: DEPTH_FORMAT, surface: surface_format, hdr: HDR_FORMAT },
        );
        let hud_buffer = create_hud_buffer(&device, INITIAL_HUD_VERTEX_CAPACITY);

        Self {
            screenshot_request: None,
            last_acquire_ms: 0.0,
            can_capture,
            surface,
            device,
            queue,
            config,
            size: (width, height),
            depth_view,
            shadow_view,
            bloom_bgl,
            bloom_sampler,
            bloom,
            scene_buffer,
            shadow_bind_group,
            scene_bind_group,
            shadow_pipeline,
            zombie_shadow_pipeline,
            xeno_shadow_pipeline,
            toaster,
            photoreal,
            bloom_bright_pipeline,
            bloom_blur_h_pipeline,
            bloom_blur_v_pipeline,
            bloom_composite_pipeline,
            hud_pipeline,
            meshes: gpu_meshes,
            pending_instances: std::array::from_fn(|_| Vec::new()),
            far_pending: std::array::from_fn(|_| Vec::new()),
            shadow_pending: std::array::from_fn(|_| Vec::new()),
            packed_instances: Vec::with_capacity(INITIAL_INSTANCE_CAPACITY),
            draw_batches: Vec::with_capacity(MeshId::ALL_COUNT),
            shadow_batches: Vec::with_capacity(MeshId::ALL_COUNT),
            instance_buffer,
            instance_capacity: INITIAL_INSTANCE_CAPACITY,
            zombies,
            xenos,
            characters,
            procedural_soldiers: false,
            hud_vertices: Vec::with_capacity(INITIAL_HUD_VERTEX_CAPACITY),
            hud_buffer,
            hud_capacity: INITIAL_HUD_VERTEX_CAPACITY,
            frustum: Frustum::from_view_proj(Mat4::IDENTITY),
            camera_pos: Vec3::ZERO,
            shadow_center: Vec3::ZERO,
            culled_count: 0,
            graphics_mode: GraphicsMode::Toaster,
            clear_color: default_preset.fog_color,
        }
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.size = (width, height);
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        self.depth_view = create_depth_view(&self.device, width, height);
        self.bloom = create_bloom_resources(
            &self.device,
            &self.bloom_bgl,
            &self.bloom_sampler,
            width,
            height,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn begin_frame(
        &mut self,
        camera_pos: Vec3,
        camera_target: Vec3,
        view_proj: Mat4,
        frustum: Frustum,
        graphics_mode: GraphicsMode,
        time_of_day: TimeOfDay,
        map_id: MapId,
        elapsed_time: f32,
        flash_pos: Vec3,
        flash_dir: Vec3,
        muzzle_intensity: f32,
    ) {
        for bucket in self.pending_instances.iter_mut().chain(&mut self.far_pending) {
            bucket.clear();
        }
        for bucket in &mut self.shadow_pending {
            bucket.clear();
        }
        self.zombies.clear();
        self.xenos.clear();
        if let Some(c) = &mut self.characters {
            c.clear();
        }
        self.hud_vertices.clear();
        self.culled_count = 0;
        self.frustum = frustum;
        self.camera_pos = camera_pos;
        self.shadow_center = camera_target;
        self.graphics_mode = graphics_mode;

        let preset = lighting_preset(time_of_day, map_id);
        self.clear_color = preset.fog_color;

        let light_view_proj = compute_snapped_light_view_proj(camera_target, preset.sun_dir);
        let norm_flash_dir = if flash_dir.length_squared() > 1e-6 {
            flash_dir.normalize()
        } else {
            Vec3::NEG_Z
        };

        let uniform = SceneUniform {
            view_proj: view_proj.to_cols_array_2d(),
            light_view_proj: light_view_proj.to_cols_array_2d(),
            camera_pos: [camera_pos.x, camera_pos.y, camera_pos.z, elapsed_time],
            sun_dir: [
                preset.sun_dir.x,
                preset.sun_dir.y,
                preset.sun_dir.z,
                preset.ambient,
            ],
            sun_color: [
                preset.sun_color[0],
                preset.sun_color[1],
                preset.sun_color[2],
                preset.fog_start,
            ],
            fog_color: [
                preset.fog_color[0],
                preset.fog_color[1],
                preset.fog_color[2],
                preset.fog_end,
            ],
            sky_color: [
                preset.sky_color[0],
                preset.sky_color[1],
                preset.sky_color[2],
                graphics_mode as u32 as f32,
            ],
            ground_color: [
                preset.ground_color[0],
                preset.ground_color[1],
                preset.ground_color[2],
                time_of_day as u32 as f32,
            ],
            flash_pos: [flash_pos.x, flash_pos.y, flash_pos.z, muzzle_intensity],
            flash_dir: [
                norm_flash_dir.x,
                norm_flash_dir.y,
                norm_flash_dir.z,
                preset.flashlight,
            ],
            inv_view_proj: view_proj.inverse().to_cols_array_2d(),
            map_params: [map_id as u32 as f32, 0.0, 0.0, 0.0],
        };
        self.queue
            .write_buffer(&self.scene_buffer, 0, bytemuck::bytes_of(&uniform));
    }

    pub fn submit(&mut self, mesh: MeshId, instance: InstanceRaw, center: Vec3, radius: f32) {
        let mesh_idx = mesh as usize;
        if radius <= 0.0 || self.frustum.contains_sphere(center, radius) {
            // Small props switch earlier, large ones later: roughly constant screen-space error.
            let lod = self.by_mode(PROP_LOD_DIST) * (0.25 + 0.5 * radius).min(1.6);
            let d2 = center.distance_squared(self.camera_pos);
            if radius > 0.0 && radius * radius < d2 * MIN_ANGULAR_RADIUS * MIN_ANGULAR_RADIUS {
                self.culled_count += 1;
            } else if d2 > lod * lod {
                self.far_pending[mesh_idx].push(instance);
            } else {
                self.pending_instances[mesh_idx].push(instance);
            }
        } else {
            self.culled_count += 1;
        }

        if casts_shadow(mesh_idx) && !(radius > 0.0 && radius < MIN_CASTER_RADIUS) {
            let extent = SHADOW_HALF_EXTENT + radius.max(0.0);
            if (center.x - self.shadow_center.x).abs() <= extent
                && (center.z - self.shadow_center.z).abs() <= extent
            {
                // Conifer shadows are soft blobs at 8 cm per texel: the LOD tree is enough.
                let caster = if mesh == MeshId::Tree { MeshId::TreeLod as usize } else { mesh_idx };
                self.shadow_pending[caster].push(instance);
            }
        }
    }

    /// Camera position of the current frame, for distance-based detail selection.
    pub fn camera_pos(&self) -> Vec3 {
        self.camera_pos
    }

    /// Picks the TOASTER or PHOTOREAL variant of a quality constant.
    pub fn by_mode(&self, values: [f32; 2]) -> f32 {
        values[(self.graphics_mode == GraphicsMode::Photoreal) as usize]
    }

    pub fn submit_uncullable(&mut self, mesh: MeshId, instance: InstanceRaw) {
        let mesh_idx = mesh as usize;
        self.pending_instances[mesh_idx].push(instance);
        if casts_shadow(mesh_idx) {
            self.shadow_pending[mesh_idx].push(instance);
        }
    }

    /// Joint offsets of a textured character, or `None` when the procedural soldier must be used.
    pub fn character_frame(&self, id: CharacterId) -> Option<Frame> {
        self.characters.as_ref().filter(|_| !self.procedural_soldiers).map(|c| c.frame(id))
    }

    /// Joints of the T-pose stored with a textured character.
    pub fn character_bind_pose(&self, id: CharacterId) -> Option<[Mat4; BONES]> {
        self.characters.as_ref().filter(|_| !self.procedural_soldiers).map(|c| c.bind_pose(id))
    }

    pub fn submit_character(&mut self, id: CharacterId, bones: &[Mat4; BONES], tint: [f32; 4], center: Vec3, radius: f32) {
        let (visible, _, shadow) = self.classify_creature(center, radius);
        let distance = center.distance(self.camera_pos);
        let lod = CHARACTER_LOD_DIST.iter().filter(|&&d| distance > self.by_mode(d)).count();
        if let Some(c) = self.characters.as_mut().filter(|_| visible || shadow) {
            c.push(id, bones, tint, visible.then_some(lod), shadow, false);
        }
    }

    /// First-person arms: only the arm triangles, never culled, without a shadow.
    pub fn submit_character_arms(&mut self, id: CharacterId, bones: &[Mat4; BONES], tint: [f32; 4]) {
        if let Some(c) = &mut self.characters {
            c.push(id, bones, tint, Some(0), false, true);
        }
    }

    pub fn submit_zombie(&mut self, inst: ZombieInstanceRaw, center: Vec3, radius: f32) {
        let (visible, near, shadow) = self.classify_creature(center, radius);
        push_creature(&mut self.zombies, inst, visible, near, shadow);
    }

    pub fn submit_xenomorph(&mut self, inst: ZombieInstanceRaw, center: Vec3, radius: f32) {
        let (visible, near, shadow) = self.classify_creature(center, radius);
        push_creature(&mut self.xenos, inst, visible, near, shadow);
    }

    /// Returns (inside frustum, closer than the LOD distance, inside the shadow map).
    fn classify_creature(&mut self, center: Vec3, radius: f32) -> (bool, bool, bool) {
        let visible = radius <= 0.0 || self.frustum.contains_sphere(center, radius);
        if !visible {
            self.culled_count += 1;
        }
        let lod = self.by_mode(CREATURE_LOD_DIST);
        let near = center.distance_squared(self.camera_pos) < lod * lod;
        let extent = SHADOW_HALF_EXTENT + radius.max(0.0);
        let shadow = (center.x - self.shadow_center.x).abs() <= extent
            && (center.z - self.shadow_center.z).abs() <= extent;
        (visible, near, shadow)
    }

    /// Appends a solid 2D rectangle specified in normalized top-left `(0..1, 0..1)` coordinates.
    pub fn submit_hud_rect(&mut self, x01: f32, y01: f32, w01: f32, h01: f32, color: [f32; 4]) {
        let x0 = x01 * 2.0 - 1.0;
        let x1 = (x01 + w01) * 2.0 - 1.0;
        let y0 = 1.0 - y01 * 2.0;
        let y1 = 1.0 - (y01 + h01) * 2.0;

        self.hud_vertices.extend_from_slice(&[
            HudVertex { pos: [x0, y0], color },
            HudVertex { pos: [x0, y1], color },
            HudVertex { pos: [x1, y1], color },
            HudVertex { pos: [x0, y0], color },
            HudVertex { pos: [x1, y1], color },
            HudVertex { pos: [x1, y0], color },
        ]);
    }

    pub fn render(&mut self) -> Result<RenderStats, wgpu::SurfaceError> {
        if self.size.0 == 0 || self.size.1 == 0 {
            return Ok(RenderStats::default());
        }

        // Pack main and shadow instances by mesh into a single contiguous staging vec
        // so both passes share one queue.write_buffer upload per frame.
        self.packed_instances.clear();
        self.draw_batches.clear();
        self.shadow_batches.clear();

        for slot in 0..MeshId::ALL_COUNT * 2 {
            let (mesh_idx, far) = (slot / 2, slot % 2 == 1);
            let bucket = if far { &self.far_pending[mesh_idx] } else { &self.pending_instances[mesh_idx] };
            if bucket.is_empty() {
                continue;
            }
            if mesh_idx >= self.meshes.len() || self.meshes[mesh_idx].index_count == 0 {
                continue;
            }
            let start = self.packed_instances.len() as u32;
            self.packed_instances.extend_from_slice(bucket);
            let end = self.packed_instances.len() as u32;
            self.draw_batches.push(DrawBatch {
                mesh_idx,
                far,
                start,
                end,
            });
        }

        let main_instances = self.packed_instances.len();

        for mesh_idx in 0..MeshId::ALL_COUNT {
            let bucket = &self.shadow_pending[mesh_idx];
            if bucket.is_empty() {
                continue;
            }
            if mesh_idx >= self.meshes.len() || self.meshes[mesh_idx].index_count == 0 {
                continue;
            }
            let start = self.packed_instances.len() as u32;
            self.packed_instances.extend_from_slice(bucket);
            let end = self.packed_instances.len() as u32;
            self.shadow_batches.push(DrawBatch {
                mesh_idx,
                far: false,
                start,
                end,
            });
        }

        let total_packed = self.packed_instances.len();
        if total_packed > 0 {
            self.ensure_instance_capacity(total_packed);
            self.queue.write_buffer(
                &self.instance_buffer,
                0,
                bytemuck::cast_slice(&self.packed_instances),
            );
        }

        self.zombies.upload(&self.device, &self.queue);
        self.xenos.upload(&self.device, &self.queue);
        if let Some(c) = &mut self.characters {
            c.upload(&self.device, &self.queue);
        }
        let character_count = self.characters.as_ref().map_or(0, |c| c.visible());
        let zombie_main_count = self.zombies.visible();
        let xeno_main_count = self.xenos.visible();

        let hud_vert_count = self.hud_vertices.len();
        if hud_vert_count > 0 {
            self.ensure_hud_capacity(hud_vert_count);
            self.queue.write_buffer(
                &self.hud_buffer,
                0,
                bytemuck::cast_slice(&self.hud_vertices),
            );
        }

        let t_acquire = std::time::Instant::now();
        let output = self.surface.get_current_texture()?;
        self.last_acquire_ms = t_acquire.elapsed().as_secs_f64() * 1000.0;
        let color_view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame_encoder"),
            });

        let mut draw_calls = 0_u32;
        let mut triangles = self.zombies.triangles(&self.meshes) + self.xenos.triangles(&self.meshes);

        // Pass 1: Shadow map depth pass
        {
            let mut shadow_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow_pass"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            shadow_pass.set_bind_group(0, &self.shadow_bind_group, &[]);
            if !self.shadow_batches.is_empty() {
                shadow_pass.set_pipeline(&self.shadow_pipeline);
                shadow_pass.set_vertex_buffer(1, self.instance_buffer.slice(..));

                for batch in &self.shadow_batches {
                    let mesh = &self.meshes[batch.mesh_idx];
                    shadow_pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                    shadow_pass.set_index_buffer(
                        mesh.index_buffer.slice(..),
                        wgpu::IndexFormat::Uint16,
                    );
                    shadow_pass.draw_indexed(mesh.shadow.clone(), 0, batch.start..batch.end);
                    triangles += mesh.shadow.len() as u32 / 3 * (batch.end - batch.start);
                    draw_calls += 1;
                }
            }

            draw_calls += self.zombies.draw_shadow(&mut shadow_pass, &self.meshes, &self.zombie_shadow_pipeline);
            draw_calls += self.xenos.draw_shadow(&mut shadow_pass, &self.meshes, &self.xeno_shadow_pipeline);
            if let Some(c) = &self.characters {
                let (calls, tris) = c.draw_shadow(&mut shadow_pass);
                draw_calls += calls;
                triangles += tris;
            }
        }

        // Pass 2: Main forward shaded pass (Toaster -> swapchain directly; Photoreal -> offscreen HDR)
        {
            let (pass_label, target_view, pipes) = match self.graphics_mode {
                GraphicsMode::Toaster => ("main_pass", &color_view, &self.toaster),
                GraphicsMode::Photoreal => ("photoreal_hdr_pass", &self.bloom.hdr_view, &self.photoreal),
            };

            let mut main_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(pass_label),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: self.clear_color[0] as f64,
                            g: self.clear_color[1] as f64,
                            b: self.clear_color[2] as f64,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            main_pass.set_bind_group(0, &self.scene_bind_group, &[]);
            draw_calls += self.zombies.draw(&mut main_pass, &self.meshes, &pipes.zombie);
            draw_calls += self.xenos.draw(&mut main_pass, &self.meshes, &pipes.xeno);
            if let Some(c) = &self.characters {
                let (calls, tris) = c.draw(&mut main_pass, self.graphics_mode == GraphicsMode::Photoreal);
                draw_calls += calls;
                triangles += tris;
            }
            // Front-to-back friendly order: animated creatures, then props, terrain LAST.
            // The terrain covers most of the screen; drawing it after everything else lets
            // early-Z reject every ground pixel hidden under props/creatures (no double shading).
            if !self.draw_batches.is_empty() {
                main_pass.set_pipeline(&pipes.statics);
                main_pass.set_vertex_buffer(1, self.instance_buffer.slice(..));

                for terrain_pass in [false, true] {
                    for batch in &self.draw_batches {
                        let is_terrain = batch.mesh_idx == MeshId::Terrain as usize
                            || batch.mesh_idx == MeshId::TerrainAlien as usize;
                        if is_terrain != terrain_pass {
                            continue;
                        }
                        let mesh = &self.meshes[batch.mesh_idx];
                        main_pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                        main_pass.set_index_buffer(
                            mesh.index_buffer.slice(..),
                            wgpu::IndexFormat::Uint16,
                        );
                        if is_terrain {
                            let (calls, tris) = draw_terrain_chunks(&mut main_pass, &self.frustum, batch.start..batch.end);
                            draw_calls += calls;
                            triangles += tris;
                            continue;
                        }
                        let range = if batch.far { mesh.far.clone() } else { 0..mesh.index_count };
                        triangles += range.len() as u32 / 3 * (batch.end - batch.start);
                        main_pass.draw_indexed(range, 0, batch.start..batch.end);
                        draw_calls += 1;
                    }
                }
            }

            // Sky last at the far plane: only pixels not covered by geometry are shaded.
            main_pass.set_pipeline(&pipes.sky);
            main_pass.draw(0..3, 0..1);
            draw_calls += 1;
        }

        // Optional HDR Bloom post-process pipeline (Photoreal mode only)
        if self.graphics_mode == GraphicsMode::Photoreal {
            run_fullscreen_pass(
                &mut encoder,
                "bloom_bright_pass",
                &self.bloom.bloom_a_view,
                &self.bloom_bright_pipeline,
                &self.bloom.bright_bg,
            );
            run_fullscreen_pass(
                &mut encoder,
                "bloom_blur_h_pass",
                &self.bloom.bloom_b_view,
                &self.bloom_blur_h_pipeline,
                &self.bloom.blur_h_bg,
            );
            run_fullscreen_pass(
                &mut encoder,
                "bloom_blur_v_pass",
                &self.bloom.bloom_a_view,
                &self.bloom_blur_v_pipeline,
                &self.bloom.blur_v_bg,
            );
            run_fullscreen_pass(
                &mut encoder,
                "bloom_composite_pass",
                &color_view,
                &self.bloom_composite_pipeline,
                &self.bloom.composite_bg,
            );
            draw_calls += 4;
        }

        // Final Pass: 2D HUD overlay pass (1 draw call for all rects)
        if hud_vert_count > 0 {
            let mut hud_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hud_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &color_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            hud_pass.set_pipeline(&self.hud_pipeline);
            hud_pass.set_vertex_buffer(0, self.hud_buffer.slice(..));
            hud_pass.draw(0..hud_vert_count as u32, 0..1);
            draw_calls += 1;
        }

        let capture = match self.screenshot_request.take() {
            Some(path) if self.can_capture => {
                let w = output.texture.width();
                let h = output.texture.height();
                let padded = (w * 4 + 255) & !255;
                let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("screenshot_readback"),
                    size: (padded * h) as u64,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                });
                encoder.copy_texture_to_buffer(
                    output.texture.as_image_copy(),
                    wgpu::TexelCopyBufferInfo {
                        buffer: &buf,
                        layout: wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(padded),
                            rows_per_image: Some(h),
                        },
                    },
                    wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                );
                Some((path, buf, w, h, padded))
            }
            Some(path) => {
                eprintln!("[console] screenshot unsupported by this surface: {}", path.display());
                None
            }
            None => None,
        };

        self.queue.submit(std::iter::once(encoder.finish()));

        if let Some((path, buf, w, h, padded)) = capture {
            let slice = buf.slice(..);
            slice.map_async(wgpu::MapMode::Read, |_| {});
            let _ = self.device.poll(wgpu::Maintain::Wait);
            let data = slice.get_mapped_range();
            let bgra = matches!(
                self.config.format,
                wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
            );
            let mut rgba = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h as usize {
                let row = &data[y * padded as usize..y * padded as usize + w as usize * 4];
                for px in row.chunks_exact(4) {
                    if bgra {
                        rgba.extend_from_slice(&[px[2], px[1], px[0], 255]);
                    } else {
                        rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
                    }
                }
            }
            drop(data);
            buf.unmap();
            match crate::engine::png::write_rgba_png(&path, w, h, &rgba) {
                Ok(()) => println!("[console] screenshot saved {}", path.display()),
                Err(e) => println!("[console] screenshot failed {}: {e}", path.display()),
            }
        }

        output.present();

        Ok(RenderStats {
            draw_calls,
            total_instances: main_instances as u32 + zombie_main_count + xeno_main_count + character_count,
            culled_instances: self.culled_count,
            triangles,
        })
    }

    fn ensure_instance_capacity(&mut self, required: usize) {
        if required <= self.instance_capacity {
            return;
        }
        let new_cap = required.max(self.instance_capacity * 2).next_power_of_two();
        self.instance_buffer = create_instance_buffer(&self.device, new_cap);
        self.instance_capacity = new_cap;
    }

    fn ensure_hud_capacity(&mut self, required: usize) {
        if required <= self.hud_capacity {
            return;
        }
        let new_cap = required.max(self.hud_capacity * 2).next_power_of_two();
        self.hud_buffer = create_hud_buffer(&self.device, new_cap);
        self.hud_capacity = new_cap;
    }
}

#[inline]
/// Draws only the terrain chunks inside the frustum, merging neighbors of a row into one call.
fn draw_terrain_chunks(pass: &mut wgpu::RenderPass<'_>, frustum: &Frustum, instances: std::ops::Range<u32>) -> (u32, u32) {
    let side = TERRAIN_SIZE / CHUNKS as f32;
    let per_chunk = (CHUNK_QUADS * CHUNK_QUADS * 6) as u32;
    let (mut calls, mut tris) = (0, 0);
    let mut run: Option<std::ops::Range<u32>> = None;
    for k in 0..CHUNKS * CHUNKS {
        let c = |i: usize| (i as f32 + 0.5) * side - TERRAIN_SIZE * 0.5;
        // Heights stay within 0..3 m, so this sphere bounds the whole chunk.
        if !frustum.contains_sphere(Vec3::new(c(k % CHUNKS), 1.0, c(k / CHUNKS)), side * 0.75) {
            continue;
        }
        tris += per_chunk / 3;
        let first = k as u32 * per_chunk;
        match &mut run {
            Some(r) if r.end == first => r.end += per_chunk,
            _ => {
                if let Some(r) = run.replace(first..first + per_chunk) {
                    pass.draw_indexed(r, 0, instances.clone());
                    calls += 1;
                }
            }
        }
    }
    if let Some(r) = run {
        pass.draw_indexed(r, 0, instances);
        calls += 1;
    }
    (calls, tris)
}

fn casts_shadow(mesh_idx: usize) -> bool {
    mesh_idx != MeshId::Terrain as usize
        && mesh_idx != MeshId::TerrainAlien as usize
        && mesh_idx != MeshId::Tracer as usize
        && mesh_idx != MeshId::Particle as usize
        && mesh_idx != MeshId::GrassPatch as usize
        && mesh_idx != MeshId::HiveTendrils as usize
        && mesh_idx != MeshId::BarbedWire as usize
        && mesh_idx != MeshId::Rubble as usize
}

fn compute_snapped_light_view_proj(camera_target: Vec3, sun_dir: Vec3) -> Mat4 {
    let up = if sun_dir.y.abs() > 0.99 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    let light_view_origin = Mat4::look_to_rh(Vec3::ZERO, -sun_dir, up);
    let target_light = light_view_origin.transform_point3(camera_target);

    let texel_size = (SHADOW_HALF_EXTENT * 2.0) / SHADOW_MAP_SIZE as f32;
    let snapped_x = (target_light.x / texel_size).floor() * texel_size;
    let snapped_y = (target_light.y / texel_size).floor() * texel_size;
    let snapped_target = light_view_origin
        .inverse()
        .transform_point3(Vec3::new(snapped_x, snapped_y, target_light.z));

    let light_pos = snapped_target + sun_dir * SHADOW_DIST;
    let light_view = Mat4::look_at_rh(light_pos, snapped_target, up);
    let light_proj = Mat4::orthographic_rh(
        -SHADOW_HALF_EXTENT,
        SHADOW_HALF_EXTENT,
        -SHADOW_HALF_EXTENT,
        SHADOW_HALF_EXTENT,
        SHADOW_NEAR,
        SHADOW_FAR,
    );
    light_proj * light_view
}

async fn request_adapter_with_fallback(
    instance: &wgpu::Instance,
    surface: &wgpu::Surface<'_>,
) -> wgpu::Adapter {
    let attempts = [
        (wgpu::PowerPreference::HighPerformance, false),
        (wgpu::PowerPreference::LowPower, false),
        (wgpu::PowerPreference::None, true),
    ];

    for (power_preference, force_fallback_adapter) in attempts {
        if let Some(adapter) = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference,
                compatible_surface: Some(surface),
                force_fallback_adapter,
            })
            .await
        {
            return adapter;
        }
    }

    panic!("No compatible wgpu adapter found");
}

fn create_depth_view(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("main_depth_texture"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

fn create_shadow_view(device: &wgpu::Device) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("shadow_map_texture"),
        size: wgpu::Extent3d {
            width: SHADOW_MAP_SIZE,
            height: SHADOW_MAP_SIZE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

fn create_hdr_view(
    device: &wgpu::Device,
    label: &str,
    width: u32,
    height: u32,
) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: HDR_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

fn create_bloom_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    label: &str,
    src_view: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
    bloom_view: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(src_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(bloom_view),
            },
        ],
    })
}

fn create_bloom_resources(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    width: u32,
    height: u32,
) -> BloomResources {
    let w = width.max(1);
    let h = height.max(1);
    let hw = (w / 2).max(1);
    let hh = (h / 2).max(1);

    let hdr_view = create_hdr_view(device, "hdr_scene_texture", w, h);
    let bloom_a_view = create_hdr_view(device, "bloom_a_texture", hw, hh);
    let bloom_b_view = create_hdr_view(device, "bloom_b_texture", hw, hh);

    // Keep unused bloom_tex distinct from each pass's active color attachment to satisfy wgpu hazards.
    let bright_bg = create_bloom_bind_group(
        device,
        layout,
        "bloom_bright_bg",
        &hdr_view,
        sampler,
        &bloom_b_view,
    );
    let blur_h_bg = create_bloom_bind_group(
        device,
        layout,
        "bloom_blur_h_bg",
        &bloom_a_view,
        sampler,
        &hdr_view,
    );
    let blur_v_bg = create_bloom_bind_group(
        device,
        layout,
        "bloom_blur_v_bg",
        &bloom_b_view,
        sampler,
        &hdr_view,
    );
    let composite_bg = create_bloom_bind_group(
        device,
        layout,
        "bloom_composite_bg",
        &hdr_view,
        sampler,
        &bloom_a_view,
    );

    BloomResources {
        hdr_view,
        bloom_a_view,
        bloom_b_view,
        bright_bg,
        blur_h_bg,
        blur_v_bg,
        composite_bg,
    }
}

fn create_fullscreen_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    label: &str,
    fs_entry: &str,
    target_format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_fullscreen"),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fs_entry),
            targets: &[Some(wgpu::ColorTargetState {
                format: target_format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            strip_index_format: None,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: None,
            polygon_mode: wgpu::PolygonMode::Fill,
            unclipped_depth: false,
            conservative: false,
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    })
}

fn run_fullscreen_pass(
    encoder: &mut wgpu::CommandEncoder,
    label: &str,
    target_view: &wgpu::TextureView,
    pipeline: &wgpu::RenderPipeline,
    bind_group: &wgpu::BindGroup,
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target_view,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, bind_group, &[]);
    pass.draw(0..3, 0..1);
}

fn create_instance_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("instance_buffer"),
        size: (capacity * std::mem::size_of::<InstanceRaw>()) as wgpu::BufferAddress,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn create_creature_buffer(device: &wgpu::Device, label: &str, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: (capacity * std::mem::size_of::<ZombieInstanceRaw>()) as wgpu::BufferAddress,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

#[inline]
fn push_creature(batch: &mut CreatureBatch, inst: ZombieInstanceRaw, visible: bool, near: bool, shadow: bool) {
    if visible {
        if near {
            batch.near.push(inst);
        } else {
            batch.far.push(inst);
        }
    }
    if shadow {
        batch.shadow.push(inst);
    }
}

/// Opaque depth-tested pipeline. `color == None` builds the front-face-culled, biased shadow variant.
fn create_geometry_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    instances: wgpu::VertexBufferLayout<'static>,
    color: Option<wgpu::TextureFormat>,
) -> wgpu::RenderPipeline {
    let targets = [color.map(|format| wgpu::ColorTargetState {
        format,
        blend: None,
        write_mask: wgpu::ColorWrites::ALL,
    })];
    let is_shadow = color.is_none();
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(if is_shadow { "shadow_geometry" } else { "scene_geometry" }),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(if is_shadow { "vs_shadow" } else { "vs_main" }),
            buffers: &[Vertex::desc(), instances],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: color.map(|_| wgpu::FragmentState {
            module,
            entry_point: Some("fs_main"),
            targets: &targets,
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState {
            cull_mode: Some(if is_shadow { wgpu::Face::Front } else { wgpu::Face::Back }),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: true,
            depth_compare: if is_shadow { wgpu::CompareFunction::LessEqual } else { wgpu::CompareFunction::Less },
            stencil: wgpu::StencilState::default(),
            bias: if is_shadow {
                wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 1.0,
                    clamp: 0.0,
                }
            } else {
                wgpu::DepthBiasState::default()
            },
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    })
}

/// Fullscreen triangle at depth 1.0, tested `LessEqual` and never written.
fn create_sky_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("sky_pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_sky"),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs_sky"),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: false,
            depth_compare: wgpu::CompareFunction::LessEqual,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    })
}

fn create_hud_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("hud_vertex_buffer"),
        size: (capacity * std::mem::size_of::<HudVertex>()) as wgpu::BufferAddress,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
