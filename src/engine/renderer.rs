use std::sync::Arc;

use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;
use winit::window::Window;

use crate::engine::math::Frustum;
use crate::engine::textures::ProceduralTextures;
use crate::engine::types::{
    GraphicsMode, HudVertex, InstanceRaw, MapId, MeshData, MeshId, RenderStats, SceneUniform,
    TimeOfDay, Vertex, ZombieInstanceRaw, MAX_POINT_LIGHTS,
};

const SHADOW_MAP_SIZE: u32 = 1024;
const SHADOW_HALF_EXTENT: f32 = 42.0;
const SHADOW_DIST: f32 = 65.0;
const SHADOW_NEAR: f32 = 1.0;
const SHADOW_FAR: f32 = 140.0;

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const HDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const INITIAL_INSTANCE_CAPACITY: usize = 1024;
const INITIAL_ZOMBIE_CAPACITY: usize = 512;
const INITIAL_XENO_CAPACITY: usize = 512;
const INITIAL_HUD_VERTEX_CAPACITY: usize = 1024;
/// Beast rigs in draw order; contiguous MeshIds starting at `MeshId::Raptor`.
const BEAST_KINDS: usize = 7;
const BEAST_BASE: usize = MeshId::Raptor as usize;

const TERRAIN_MESHES: [usize; 4] = [
    MeshId::Terrain as usize,
    MeshId::TerrainAlien as usize,
    MeshId::TerrainCity as usize,
    MeshId::TerrainWaste as usize,
];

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
                sun_color: [1.35, 0.56, 0.22],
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
        MapId::NeonCity => match time_of_day {
            TimeOfDay::Day => LightingPreset {
                sun_dir: Vec3::new(0.35, 0.82, 0.45).normalize(),
                sun_color: [0.92, 0.90, 0.86],
                ambient: 0.50,
                sky_color: [0.55, 0.60, 0.70],
                ground_color: [0.20, 0.20, 0.22],
                fog_color: [0.58, 0.61, 0.67],
                fog_start: 50.0,
                fog_end: 170.0,
                flashlight: 0.0,
            },
            TimeOfDay::Sunset => LightingPreset {
                sun_dir: Vec3::new(0.82, 0.30, -0.48).normalize(),
                sun_color: [1.30, 0.55, 0.35],
                ambient: 0.32,
                sky_color: [0.50, 0.28, 0.45],
                ground_color: [0.16, 0.10, 0.12],
                fog_color: [0.42, 0.22, 0.32],
                fog_start: 40.0,
                fog_end: 150.0,
                flashlight: 0.5,
            },
            TimeOfDay::Night => LightingPreset {
                sun_dir: Vec3::new(-0.30, 0.80, -0.52).normalize(),
                sun_color: [0.26, 0.27, 0.44],
                ambient: 0.36,
                sky_color: [0.26, 0.17, 0.38],
                ground_color: [0.15, 0.08, 0.15],
                fog_color: [0.07, 0.04, 0.11],
                fog_start: 36.0,
                fog_end: 140.0,
                flashlight: 1.0,
            },
        },
        // Clear pre-strike sky; `Renderer::storm` blends toward `storm_preset()`.
        MapId::Blackstorm => LightingPreset {
            sun_dir: Vec3::new(0.30, 0.80, 0.52).normalize(),
            sun_color: [1.12, 1.04, 0.92],
            ambient: 0.46,
            sky_color: [0.62, 0.68, 0.78],
            ground_color: [0.25, 0.22, 0.18],
            fog_color: [0.60, 0.67, 0.78],
            fog_start: 70.0,
            fog_end: 215.0,
            flashlight: 0.0,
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

/// Sky scorched by the nanite cloud: almost no sun, fires bounce red light off the ground.
fn storm_preset() -> LightingPreset {
    LightingPreset {
        sun_dir: Vec3::new(0.20, 0.90, 0.36).normalize(),
        sun_color: [0.12, 0.12, 0.15],
        ambient: 0.40,
        sky_color: [0.16, 0.15, 0.19],
        ground_color: [0.16, 0.06, 0.04],
        fog_color: [0.035, 0.034, 0.042],
        fog_start: 24.0,
        fog_end: 125.0,
        flashlight: 1.0,
    }
}

fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// Blends `a` toward `b` by `t`, then adds a lightning flash to the sky terms.
fn blend_preset(a: LightingPreset, b: LightingPreset, t: f32, flash: f32) -> LightingPreset {
    let bolt = [0.85 * flash, 0.90 * flash, 1.15 * flash];
    let add = |c: [f32; 3]| [c[0] + bolt[0], c[1] + bolt[1], c[2] + bolt[2]];
    LightingPreset {
        sun_dir: a.sun_dir.lerp(b.sun_dir, t).normalize(),
        sun_color: add(mix3(a.sun_color, b.sun_color, t)),
        ambient: a.ambient + (b.ambient - a.ambient) * t + 0.25 * flash,
        sky_color: add(mix3(a.sky_color, b.sky_color, t)),
        ground_color: mix3(a.ground_color, b.ground_color, t),
        fog_color: { let f = mix3(a.fog_color, b.fog_color, t); [f[0] + 0.25 * bolt[0], f[1] + 0.25 * bolt[1], f[2] + 0.25 * bolt[2]] },
        fog_start: a.fog_start + (b.fog_start - a.fog_start) * t,
        fog_end: a.fog_end + (b.fog_end - a.fog_end) * t,
        flashlight: a.flashlight + (b.flashlight - a.flashlight) * t,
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
    index_buffer: wgpu::Buffer,
    index_count: u32,
}

#[derive(Copy, Clone, Debug)]
struct DrawBatch {
    mesh_idx: usize,
    start: u32,
    end: u32,
}

pub struct Renderer {
    surface: Option<wgpu::Surface<'static>>,
    offscreen: Option<wgpu::Texture>,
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
    main_bind_group: wgpu::BindGroup,
    photoreal_bind_group: wgpu::BindGroup,

    // Pipelines
    shadow_pipeline: wgpu::RenderPipeline,
    main_pipeline: wgpu::RenderPipeline,
    photoreal_pipeline: wgpu::RenderPipeline,
    zombie_shadow_pipeline: wgpu::RenderPipeline,
    zombie_pipeline: wgpu::RenderPipeline,
    zombie_photoreal_pipeline: wgpu::RenderPipeline,
    xeno_shadow_pipeline: wgpu::RenderPipeline,
    xeno_pipeline: wgpu::RenderPipeline,
    xeno_photoreal_pipeline: wgpu::RenderPipeline,
    beast_shadow_pipeline: wgpu::RenderPipeline,
    beast_pipeline: wgpu::RenderPipeline,
    beast_photoreal_pipeline: wgpu::RenderPipeline,
    bloom_bright_pipeline: wgpu::RenderPipeline,
    bloom_blur_h_pipeline: wgpu::RenderPipeline,
    bloom_blur_v_pipeline: wgpu::RenderPipeline,
    bloom_composite_pipeline: wgpu::RenderPipeline,
    hud_pipeline: wgpu::RenderPipeline,

    // Uploaded procedural meshes indexed by MeshId as usize
    meshes: Vec<GpuMesh>,

    // Dynamic instance batching
    pending_instances: [Vec<InstanceRaw>; MeshId::ALL_COUNT],
    shadow_pending: [Vec<InstanceRaw>; MeshId::ALL_COUNT],
    packed_instances: Vec<InstanceRaw>,
    draw_batches: Vec<DrawBatch>,
    shadow_batches: Vec<DrawBatch>,
    instance_buffer: wgpu::Buffer,
    instance_capacity: usize,

    // Dynamic unified GPU-animated zombie batching (32 bytes/zombie, 1 draw call)
    zombie_pending: Vec<ZombieInstanceRaw>,
    zombie_shadow_pending: Vec<ZombieInstanceRaw>,
    zombie_packed: Vec<ZombieInstanceRaw>,
    zombie_buffer: wgpu::Buffer,
    zombie_capacity: usize,

    // Dynamic unified GPU-animated Xenomorph batching (32 bytes/xeno, 1 draw call)
    xeno_pending: Vec<ZombieInstanceRaw>,
    xeno_shadow_pending: Vec<ZombieInstanceRaw>,
    xeno_packed: Vec<ZombieInstanceRaw>,
    xeno_buffer: wgpu::Buffer,
    xeno_capacity: usize,

    // GPU-animated beast rigs (dinosaurs, squids, machines): one buffer, one draw per species
    beast_pending: [Vec<ZombieInstanceRaw>; BEAST_KINDS],
    beast_shadow_pending: [Vec<ZombieInstanceRaw>; BEAST_KINDS],
    beast_packed: Vec<ZombieInstanceRaw>,
    beast_buffer: wgpu::Buffer,
    beast_capacity: usize,

    // Dynamic 2D HUD batching
    hud_vertices: Vec<HudVertex>,
    hud_buffer: wgpu::Buffer,
    hud_capacity: usize,

    // Per-frame culling & mode state
    frustum: Frustum,
    shadow_center: Vec3,
    culled_count: u32,
    graphics_mode: GraphicsMode,
    clear_color: [f32; 3],
    /// BLACKSTORM sky darkening (0 = clear, 1 = scorched) and lightning flash (0..1).
    pub storm: f32,
    pub lightning: f32,
    // Scene uniform is assembled in `begin_frame` and uploaded in `render` once lights are known.
    scene_uniform: SceneUniform,
    lights: [[f32; 8]; MAX_POINT_LIGHTS],
    light_dist2: [f32; MAX_POINT_LIGHTS],
    light_len: usize,
}

impl Renderer {
    pub async fn new(window: Option<Arc<Window>>, meshes: &[MeshData]) -> Self {
        let win_size = window.as_ref().map(|w| w.inner_size()).unwrap_or(winit::dpi::PhysicalSize::new(1280, 720));
        let width = win_size.width.max(1);
        let height = win_size.height.max(1);

        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY | wgpu::Backends::GL,
            ..Default::default()
        });

        let surface = window.map(|window| instance
            .create_surface(window)
            .expect("Failed to create wgpu surface"));

        let adapter = request_adapter_with_fallback(&instance, surface.as_ref()).await;
        println!("[renderer] {}", adapter.get_info().name);

        let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("toaster_engine_device"),
                    required_features: wgpu::Features::empty(),
                    required_limits: limits,
                    memory_hints: wgpu::MemoryHints::default(),
                },
                None,
            )
            .await
            .expect("Failed to request wgpu device");

        let surface_caps = surface.as_ref().map(|s| s.get_capabilities(&adapter))
            .unwrap_or_else(|| wgpu::SurfaceCapabilities {
                formats: vec![wgpu::TextureFormat::Rgba8UnormSrgb],
                present_modes: vec![wgpu::PresentMode::Fifo],
                alpha_modes: vec![wgpu::CompositeAlphaMode::Opaque],
                usages: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            });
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
        let offscreen = configure_target(surface.as_ref(), &device, &config);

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
            light_count: [0.0; 4],
            point_lights: [[0.0; 4]; MAX_POINT_LIGHTS * 2],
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

        // Main pass bind group: 0 = SceneUniform, 1 = shadow_map, 2 = shadow_sampler
        let main_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("main_bgl"),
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
            ],
        });
        let main_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("main_bind_group"),
            layout: &main_bgl,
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
            ],
        });

        // Photoreal pass bind group: 0..2 same as main + 3 = albedo/roughness D2Array,
        // 4 = normal/height D2Array, 5 = filtering sampler
        let photoreal_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("photoreal_bgl"),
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
        let photoreal_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("photoreal_bind_group"),
            layout: &photoreal_bgl,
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

        // Shaders
        let shadow_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shadow_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/shadow.wgsl").into()),
        });
        let main_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("main_shader"),
            source: wgpu::ShaderSource::Wgsl(concat!(include_str!("shaders/scene.wgsl"), include_str!("shaders/main.wgsl")).into()),
        });
        let photoreal_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("photoreal_shader"),
            source: wgpu::ShaderSource::Wgsl(concat!(include_str!("shaders/scene.wgsl"), include_str!("shaders/photoreal.wgsl")).into()),
        });
        let zombie_shadow_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("zombie_shadow_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/zombie_shadow.wgsl").into()),
        });
        let zombie_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("zombie_shader"),
            source: wgpu::ShaderSource::Wgsl(concat!(include_str!("shaders/scene.wgsl"), include_str!("shaders/zombie.wgsl")).into()),
        });
        let zombie_photoreal_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("zombie_photoreal_shader"),
            source: wgpu::ShaderSource::Wgsl(concat!(include_str!("shaders/scene.wgsl"), include_str!("shaders/zombie_photoreal.wgsl")).into()),
        });
        let xeno_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("xeno_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/xeno.wgsl").into()),
        });
        let xeno_shadow_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("xeno_shadow_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/xeno_shadow.wgsl").into()),
        });
        let xeno_photoreal_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("xeno_photoreal_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/xeno_photoreal.wgsl").into()),
        });
        let beast_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("beast_shader"),
            source: wgpu::ShaderSource::Wgsl(concat!(include_str!("shaders/scene.wgsl"), include_str!("shaders/beast_anim.wgsl"), include_str!("shaders/beast.wgsl")).into()),
        });
        let beast_shadow_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("beast_shadow_shader"),
            source: wgpu::ShaderSource::Wgsl(concat!(include_str!("shaders/beast_anim.wgsl"), include_str!("shaders/beast_shadow.wgsl")).into()),
        });
        let beast_photoreal_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("beast_photoreal_shader"),
            source: wgpu::ShaderSource::Wgsl(concat!(include_str!("shaders/scene.wgsl"), include_str!("shaders/beast_anim.wgsl"), include_str!("shaders/beast_photoreal.wgsl")).into()),
        });
        let bloom_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("bloom_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/bloom.wgsl").into()),
        });
        let hud_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("hud_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/hud.wgsl").into()),
        });

        // Shadow pipeline
        let shadow_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("shadow_pipeline_layout"),
                bind_group_layouts: &[&shadow_bgl],
                push_constant_ranges: &[],
            });
        let shadow_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shadow_pipeline"),
            layout: Some(&shadow_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shadow_shader,
                entry_point: Some("vs_main"),
                buffers: &[Vertex::desc(), InstanceRaw::desc()],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: None,
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Front),
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 2.0,
                    clamp: 0.0,
                },
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // Main forward pipeline
        let main_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("main_pipeline_layout"),
            bind_group_layouts: &[&main_bgl],
            push_constant_ranges: &[],
        });
        let main_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("main_pipeline"),
            layout: Some(&main_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &main_shader,
                entry_point: Some("vs_main"),
                buffers: &[Vertex::desc(), InstanceRaw::desc()],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &main_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // Photoreal forward pipeline (HDR Rgba16Float target, PBR + POM + 5x5 PCF)
        let photoreal_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("photoreal_pipeline_layout"),
                bind_group_layouts: &[&photoreal_bgl],
                push_constant_ranges: &[],
            });
        let photoreal_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("photoreal_pipeline"),
            layout: Some(&photoreal_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &photoreal_shader,
                entry_point: Some("vs_main"),
                buffers: &[Vertex::desc(), InstanceRaw::desc()],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &photoreal_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: HDR_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // Unified GPU-animated zombie shadow pipeline
        let zombie_shadow_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("zombie_shadow_pipeline"),
                layout: Some(&shadow_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &zombie_shadow_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[Vertex::desc(), ZombieInstanceRaw::desc()],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: None,
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: Some(wgpu::Face::Front),
                    polygon_mode: wgpu::PolygonMode::Fill,
                    unclipped_depth: false,
                    conservative: false,
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::LessEqual,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState {
                        constant: 2,
                        slope_scale: 2.0,
                        clamp: 0.0,
                    },
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            });

        // Unified GPU-animated zombie forward pipeline (opaque, back-face culled)
        let zombie_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("zombie_pipeline"),
            layout: Some(&main_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &zombie_shader,
                entry_point: Some("vs_main"),
                buffers: &[Vertex::desc(), ZombieInstanceRaw::desc()],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &zombie_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // Unified GPU-animated zombie photoreal pipeline (HDR Rgba16Float target)
        let zombie_photoreal_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("zombie_photoreal_pipeline"),
                layout: Some(&photoreal_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &zombie_photoreal_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[Vertex::desc(), ZombieInstanceRaw::desc()],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &zombie_photoreal_shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: HDR_FORMAT,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: Some(wgpu::Face::Back),
                    polygon_mode: wgpu::PolygonMode::Fill,
                    unclipped_depth: false,
                    conservative: false,
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::Less,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            });

        // Unified GPU-animated Xenomorph shadow pipeline
        let xeno_shadow_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("xeno_shadow_pipeline"),
                layout: Some(&shadow_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &xeno_shadow_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[Vertex::desc(), ZombieInstanceRaw::desc()],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: None,
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: Some(wgpu::Face::Front),
                    polygon_mode: wgpu::PolygonMode::Fill,
                    unclipped_depth: false,
                    conservative: false,
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::LessEqual,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState {
                        constant: 2,
                        slope_scale: 2.0,
                        clamp: 0.0,
                    },
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            });

        // Unified GPU-animated Xenomorph forward pipeline (opaque, back-face culled)
        let xeno_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("xeno_pipeline"),
            layout: Some(&main_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &xeno_shader,
                entry_point: Some("vs_main"),
                buffers: &[Vertex::desc(), ZombieInstanceRaw::desc()],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &xeno_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // Unified GPU-animated Xenomorph photoreal pipeline (HDR Rgba16Float target)
        let xeno_photoreal_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("xeno_photoreal_pipeline"),
                layout: Some(&photoreal_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &xeno_photoreal_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[Vertex::desc(), ZombieInstanceRaw::desc()],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &xeno_photoreal_shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: HDR_FORMAT,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: Some(wgpu::Face::Back),
                    polygon_mode: wgpu::PolygonMode::Fill,
                    unclipped_depth: false,
                    conservative: false,
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::Less,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            });

        // Unified GPU-animated beast-rig shadow pipeline
        let beast_shadow_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("beast_shadow_pipeline"),
                layout: Some(&shadow_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &beast_shadow_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[Vertex::desc(), ZombieInstanceRaw::desc()],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: None,
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: Some(wgpu::Face::Front),
                    polygon_mode: wgpu::PolygonMode::Fill,
                    unclipped_depth: false,
                    conservative: false,
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::LessEqual,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState {
                        constant: 2,
                        slope_scale: 2.0,
                        clamp: 0.0,
                    },
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            });

        // Unified GPU-animated beast-rig forward pipeline (opaque, back-face culled)
        let beast_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("beast_pipeline"),
            layout: Some(&main_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &beast_shader,
                entry_point: Some("vs_main"),
                buffers: &[Vertex::desc(), ZombieInstanceRaw::desc()],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &beast_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // Unified GPU-animated beast-rig photoreal pipeline (HDR Rgba16Float target)
        let beast_photoreal_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("beast_photoreal_pipeline"),
                layout: Some(&photoreal_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &beast_photoreal_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[Vertex::desc(), ZombieInstanceRaw::desc()],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &beast_photoreal_shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: HDR_FORMAT,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: Some(wgpu::Face::Back),
                    polygon_mode: wgpu::PolygonMode::Fill,
                    unclipped_depth: false,
                    conservative: false,
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::Less,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            });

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
            .map(|(i, m)| {
                let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(&format!("mesh_vb_{i}")),
                    contents: bytemuck::cast_slice(&m.vertices),
                    usage: wgpu::BufferUsages::VERTEX,
                });
                let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(&format!("mesh_ib_{i}")),
                    contents: bytemuck::cast_slice(&m.indices),
                    usage: wgpu::BufferUsages::INDEX,
                });
                GpuMesh {
                    vertex_buffer,
                    index_buffer,
                    index_count: m.indices.len() as u32,
                }
            })
            .collect();

        let instance_buffer = create_instance_buffer(&device, INITIAL_INSTANCE_CAPACITY);
        let zombie_buffer = create_zombie_buffer(&device, INITIAL_ZOMBIE_CAPACITY);
        let xeno_buffer = create_xeno_buffer(&device, INITIAL_XENO_CAPACITY);
        let beast_buffer = create_xeno_buffer(&device, INITIAL_XENO_CAPACITY);
        let hud_buffer = create_hud_buffer(&device, INITIAL_HUD_VERTEX_CAPACITY);

        Self {
            screenshot_request: None,
            last_acquire_ms: 0.0,
            can_capture,
            surface,
            offscreen,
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
            main_bind_group,
            photoreal_bind_group,
            shadow_pipeline,
            main_pipeline,
            photoreal_pipeline,
            zombie_shadow_pipeline,
            zombie_pipeline,
            zombie_photoreal_pipeline,
            xeno_shadow_pipeline,
            xeno_pipeline,
            xeno_photoreal_pipeline,
            beast_shadow_pipeline,
            beast_pipeline,
            beast_photoreal_pipeline,
            bloom_bright_pipeline,
            bloom_blur_h_pipeline,
            bloom_blur_v_pipeline,
            bloom_composite_pipeline,
            hud_pipeline,
            meshes: gpu_meshes,
            pending_instances: std::array::from_fn(|_| Vec::new()),
            shadow_pending: std::array::from_fn(|_| Vec::new()),
            packed_instances: Vec::with_capacity(INITIAL_INSTANCE_CAPACITY),
            draw_batches: Vec::with_capacity(MeshId::ALL_COUNT),
            shadow_batches: Vec::with_capacity(MeshId::ALL_COUNT),
            instance_buffer,
            instance_capacity: INITIAL_INSTANCE_CAPACITY,
            zombie_pending: Vec::with_capacity(INITIAL_ZOMBIE_CAPACITY),
            zombie_shadow_pending: Vec::with_capacity(INITIAL_ZOMBIE_CAPACITY),
            zombie_packed: Vec::with_capacity(INITIAL_ZOMBIE_CAPACITY * 2),
            zombie_buffer,
            zombie_capacity: INITIAL_ZOMBIE_CAPACITY,
            xeno_pending: Vec::with_capacity(INITIAL_XENO_CAPACITY),
            xeno_shadow_pending: Vec::with_capacity(INITIAL_XENO_CAPACITY),
            xeno_packed: Vec::with_capacity(INITIAL_XENO_CAPACITY * 2),
            xeno_buffer,
            xeno_capacity: INITIAL_XENO_CAPACITY,
            beast_pending: std::array::from_fn(|_| Vec::with_capacity(128)),
            beast_shadow_pending: std::array::from_fn(|_| Vec::with_capacity(128)),
            beast_packed: Vec::with_capacity(INITIAL_XENO_CAPACITY * 2),
            beast_buffer,
            beast_capacity: INITIAL_XENO_CAPACITY,
            hud_vertices: Vec::with_capacity(INITIAL_HUD_VERTEX_CAPACITY),
            hud_buffer,
            hud_capacity: INITIAL_HUD_VERTEX_CAPACITY,
            frustum: Frustum::from_view_proj(Mat4::IDENTITY),
            shadow_center: Vec3::ZERO,
            culled_count: 0,
            graphics_mode: GraphicsMode::Toaster,
            clear_color: default_preset.fog_color,
            storm: 0.0,
            lightning: 0.0,
            scene_uniform: initial_uniform,
            lights: [[0.0; 8]; MAX_POINT_LIGHTS],
            light_dist2: [0.0; MAX_POINT_LIGHTS],
            light_len: 0,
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
        self.offscreen = configure_target(self.surface.as_ref(), &self.device, &self.config);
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
        for bucket in &mut self.pending_instances {
            bucket.clear();
        }
        for bucket in &mut self.shadow_pending {
            bucket.clear();
        }
        self.zombie_pending.clear();
        self.zombie_shadow_pending.clear();
        self.xeno_pending.clear();
        self.xeno_shadow_pending.clear();
        for k in 0..BEAST_KINDS {
            self.beast_pending[k].clear();
            self.beast_shadow_pending[k].clear();
        }
        self.hud_vertices.clear();
        self.culled_count = 0;
        self.frustum = frustum;
        self.shadow_center = camera_target;
        self.graphics_mode = graphics_mode;

        let mut preset = lighting_preset(time_of_day, map_id);
        if map_id == MapId::Blackstorm {
            preset = blend_preset(preset, storm_preset(), self.storm.clamp(0.0, 1.0), self.lightning.clamp(0.0, 1.5));
        }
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
            light_count: [0.0; 4],
            point_lights: [[0.0; 4]; MAX_POINT_LIGHTS * 2],
        };
        self.scene_uniform = uniform;
        self.light_len = 0;
    }

    /// Queues a dynamic point light for this frame. Lights outside the view are dropped; when
    /// the budget is full the light farthest from the camera target is replaced.
    pub fn push_point_light(&mut self, pos: Vec3, radius: f32, color: [f32; 3], intensity: f32) {
        if intensity <= 0.0 || !self.frustum.contains_sphere(pos, radius) {
            return;
        }
        let d2 = pos.distance_squared(self.shadow_center);
        let slot = if self.light_len < MAX_POINT_LIGHTS {
            self.light_len += 1;
            self.light_len - 1
        } else {
            let (far, far_d2) = self
                .light_dist2
                .iter()
                .copied()
                .enumerate()
                .fold((0, f32::MIN), |best, (i, d)| if d > best.1 { (i, d) } else { best });
            if d2 >= far_d2 {
                return;
            }
            far
        };
        self.light_dist2[slot] = d2;
        self.lights[slot] = [pos.x, pos.y, pos.z, radius, color[0], color[1], color[2], intensity];
    }

    pub fn submit(&mut self, mesh: MeshId, instance: InstanceRaw, center: Vec3, radius: f32) {
        let mesh_idx = mesh as usize;
        if radius <= 0.0 || self.frustum.contains_sphere(center, radius) {
            self.pending_instances[mesh_idx].push(instance);
        } else {
            self.culled_count += 1;
        }

        if casts_shadow(mesh_idx) {
            let extent = SHADOW_HALF_EXTENT + radius.max(0.0);
            if (center.x - self.shadow_center.x).abs() <= extent
                && (center.z - self.shadow_center.z).abs() <= extent
            {
                self.shadow_pending[mesh_idx].push(instance);
            }
        }
    }

    pub fn submit_uncullable(&mut self, mesh: MeshId, instance: InstanceRaw) {
        let mesh_idx = mesh as usize;
        self.pending_instances[mesh_idx].push(instance);
        if casts_shadow(mesh_idx) {
            self.shadow_pending[mesh_idx].push(instance);
        }
    }

    pub fn submit_zombie(&mut self, inst: ZombieInstanceRaw, center: Vec3, radius: f32) {
        if radius <= 0.0 || self.frustum.contains_sphere(center, radius) {
            self.zombie_pending.push(inst);
        } else {
            self.culled_count += 1;
        }

        let extent = SHADOW_HALF_EXTENT + radius.max(0.0);
        if (center.x - self.shadow_center.x).abs() <= extent
            && (center.z - self.shadow_center.z).abs() <= extent
        {
            self.zombie_shadow_pending.push(inst);
        }
    }

    pub fn submit_xenomorph(&mut self, inst: ZombieInstanceRaw, center: Vec3, radius: f32) {
        if radius <= 0.0 || self.frustum.contains_sphere(center, radius) {
            self.xeno_pending.push(inst);
        } else {
            self.culled_count += 1;
        }

        let extent = SHADOW_HALF_EXTENT + radius.max(0.0);
        if (center.x - self.shadow_center.x).abs() <= extent
            && (center.z - self.shadow_center.z).abs() <= extent
        {
            self.xeno_shadow_pending.push(inst);
        }
    }

    /// Queues a GPU-animated beast rig (`mesh` in `MeshId::Raptor..=MeshId::Walker`).
    pub fn submit_beast(&mut self, mesh: MeshId, inst: ZombieInstanceRaw, center: Vec3, radius: f32) {
        let k = (mesh as usize).wrapping_sub(BEAST_BASE);
        debug_assert!(k < BEAST_KINDS, "not a beast mesh: {mesh:?}");
        if k >= BEAST_KINDS {
            return;
        }
        if radius <= 0.0 || self.frustum.contains_sphere(center, radius) {
            self.beast_pending[k].push(inst);
        } else {
            self.culled_count += 1;
        }
        let extent = SHADOW_HALF_EXTENT + radius.max(0.0);
        if (center.x - self.shadow_center.x).abs() <= extent
            && (center.z - self.shadow_center.z).abs() <= extent
        {
            self.beast_shadow_pending[k].push(inst);
        }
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

        for mesh_idx in 0..MeshId::ALL_COUNT {
            let bucket = &self.pending_instances[mesh_idx];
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

        let zombie_mesh_idx = MeshId::ZombieUnified as usize;
        let has_zombie_mesh = zombie_mesh_idx < self.meshes.len()
            && self.meshes[zombie_mesh_idx].index_count > 0;
        self.zombie_packed.clear();
        let (zombie_main_count, zombie_shadow_count) = if has_zombie_mesh {
            let main_cnt = self.zombie_pending.len() as u32;
            let shadow_cnt = self.zombie_shadow_pending.len() as u32;
            self.zombie_packed.extend_from_slice(&self.zombie_pending);
            self.zombie_packed
                .extend_from_slice(&self.zombie_shadow_pending);
            (main_cnt, shadow_cnt)
        } else {
            (0, 0)
        };
        if !self.zombie_packed.is_empty() {
            self.ensure_zombie_capacity(self.zombie_packed.len());
            self.queue.write_buffer(
                &self.zombie_buffer,
                0,
                bytemuck::cast_slice(&self.zombie_packed),
            );
        }

        let xeno_mesh_idx = MeshId::XenomorphUnified as usize;
        let has_xeno_mesh =
            xeno_mesh_idx < self.meshes.len() && self.meshes[xeno_mesh_idx].index_count > 0;
        self.xeno_packed.clear();
        let (xeno_main_count, xeno_shadow_count) = if has_xeno_mesh {
            let main_cnt = self.xeno_pending.len() as u32;
            let shadow_cnt = self.xeno_shadow_pending.len() as u32;
            self.xeno_packed.extend_from_slice(&self.xeno_pending);
            self.xeno_packed
                .extend_from_slice(&self.xeno_shadow_pending);
            (main_cnt, shadow_cnt)
        } else {
            (0, 0)
        };
        if !self.xeno_packed.is_empty() {
            self.ensure_xeno_capacity(self.xeno_packed.len());
            self.queue.write_buffer(
                &self.xeno_buffer,
                0,
                bytemuck::cast_slice(&self.xeno_packed),
            );
        }

        // Beast rigs: [main ranges per species][shadow ranges per species] in one buffer.
        self.beast_packed.clear();
        let mut beast_main = [(0_u32, 0_u32); BEAST_KINDS];
        let mut beast_shadow = [(0_u32, 0_u32); BEAST_KINDS];
        for k in 0..BEAST_KINDS {
            if self.meshes.get(BEAST_BASE + k).map_or(true, |m| m.index_count == 0) {
                continue;
            }
            let start = self.beast_packed.len() as u32;
            self.beast_packed.extend_from_slice(&self.beast_pending[k]);
            beast_main[k] = (start, self.beast_packed.len() as u32);
        }
        let beast_main_count = self.beast_packed.len() as u32;
        for k in 0..BEAST_KINDS {
            if self.meshes.get(BEAST_BASE + k).map_or(true, |m| m.index_count == 0) {
                continue;
            }
            let start = self.beast_packed.len() as u32;
            self.beast_packed.extend_from_slice(&self.beast_shadow_pending[k]);
            beast_shadow[k] = (start, self.beast_packed.len() as u32);
        }
        let has_beast_shadow = self.beast_packed.len() as u32 > beast_main_count;
        if !self.beast_packed.is_empty() {
            if self.beast_packed.len() > self.beast_capacity {
                let new_cap = self.beast_packed.len().max(self.beast_capacity * 2).next_power_of_two();
                self.beast_buffer = create_xeno_buffer(&self.device, new_cap);
                self.beast_capacity = new_cap;
            }
            self.queue.write_buffer(&self.beast_buffer, 0, bytemuck::cast_slice(&self.beast_packed));
        }

        let hud_vert_count = self.hud_vertices.len();
        if hud_vert_count > 0 {
            self.ensure_hud_capacity(hud_vert_count);
            self.queue.write_buffer(
                &self.hud_buffer,
                0,
                bytemuck::cast_slice(&self.hud_vertices),
            );
        }

        self.scene_uniform.light_count[0] = self.light_len as f32;
        for (i, l) in self.lights[..self.light_len].iter().enumerate() {
            self.scene_uniform.point_lights[i * 2] = [l[0], l[1], l[2], l[3]];
            self.scene_uniform.point_lights[i * 2 + 1] = [l[4], l[5], l[6], l[7]];
        }
        self.queue
            .write_buffer(&self.scene_buffer, 0, bytemuck::bytes_of(&self.scene_uniform));

        let t_acquire = std::time::Instant::now();
        let output = self.surface.as_ref().map(|s| s.get_current_texture()).transpose()?;
        self.last_acquire_ms = t_acquire.elapsed().as_secs_f64() * 1000.0;
        let target = output.as_ref().map(|o| &o.texture)
            .or(self.offscreen.as_ref()).expect("configured render target");
        let color_view = target
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame_encoder"),
            });

        let mut draw_calls = 0_u32;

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

            if !self.shadow_batches.is_empty() || zombie_shadow_count > 0 || xeno_shadow_count > 0 || has_beast_shadow {
                shadow_pass.set_bind_group(0, &self.shadow_bind_group, &[]);
            }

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
                    shadow_pass.draw_indexed(0..mesh.index_count, 0, batch.start..batch.end);
                    draw_calls += 1;
                }
            }

            if zombie_shadow_count > 0 {
                let mesh = &self.meshes[zombie_mesh_idx];
                shadow_pass.set_pipeline(&self.zombie_shadow_pipeline);
                shadow_pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                shadow_pass.set_vertex_buffer(1, self.zombie_buffer.slice(..));
                shadow_pass.set_index_buffer(
                    mesh.index_buffer.slice(..),
                    wgpu::IndexFormat::Uint16,
                );
                let z_start = zombie_main_count;
                let z_end = zombie_main_count + zombie_shadow_count;
                shadow_pass.draw_indexed(0..mesh.index_count, 0, z_start..z_end);
                draw_calls += 1;
            }

            if xeno_shadow_count > 0 {
                let mesh = &self.meshes[xeno_mesh_idx];
                shadow_pass.set_pipeline(&self.xeno_shadow_pipeline);
                shadow_pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                shadow_pass.set_vertex_buffer(1, self.xeno_buffer.slice(..));
                shadow_pass.set_index_buffer(
                    mesh.index_buffer.slice(..),
                    wgpu::IndexFormat::Uint16,
                );
                let x_start = xeno_main_count;
                let x_end = xeno_main_count + xeno_shadow_count;
                shadow_pass.draw_indexed(0..mesh.index_count, 0, x_start..x_end);
                draw_calls += 1;
            }

            if has_beast_shadow {
                shadow_pass.set_pipeline(&self.beast_shadow_pipeline);
                shadow_pass.set_vertex_buffer(1, self.beast_buffer.slice(..));
                for (k, &(start, end)) in beast_shadow.iter().enumerate() {
                    if end > start {
                        let mesh = &self.meshes[BEAST_BASE + k];
                        shadow_pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                        shadow_pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint16);
                        shadow_pass.draw_indexed(0..mesh.index_count, 0, start..end);
                        draw_calls += 1;
                    }
                }
            }
        }

        // Pass 2: Main forward shaded pass (Toaster -> swapchain directly; Photoreal -> offscreen HDR)
        {
            let (pass_label, target_view, scene_bg, scene_pipe, scene_zombie_pipe, scene_xeno_pipe, scene_beast_pipe) =
                match self.graphics_mode {
                    GraphicsMode::Toaster => (
                        "main_pass",
                        &color_view,
                        &self.main_bind_group,
                        &self.main_pipeline,
                        &self.zombie_pipeline,
                        &self.xeno_pipeline,
                        &self.beast_pipeline,
                    ),
                    GraphicsMode::Photoreal => (
                        "photoreal_hdr_pass",
                        &self.bloom.hdr_view,
                        &self.photoreal_bind_group,
                        &self.photoreal_pipeline,
                        &self.zombie_photoreal_pipeline,
                        &self.xeno_photoreal_pipeline,
                        &self.beast_photoreal_pipeline,
                    ),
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

            if !self.draw_batches.is_empty() || zombie_main_count > 0 || xeno_main_count > 0 || beast_main_count > 0 {
                main_pass.set_bind_group(0, scene_bg, &[]);
            }

            if beast_main_count > 0 {
                main_pass.set_pipeline(scene_beast_pipe);
                main_pass.set_vertex_buffer(1, self.beast_buffer.slice(..));
                for (k, &(start, end)) in beast_main.iter().enumerate() {
                    if end > start {
                        let mesh = &self.meshes[BEAST_BASE + k];
                        main_pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                        main_pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint16);
                        main_pass.draw_indexed(0..mesh.index_count, 0, start..end);
                        draw_calls += 1;
                    }
                }
            }

            if zombie_main_count > 0 {
                let mesh = &self.meshes[zombie_mesh_idx];
                main_pass.set_pipeline(scene_zombie_pipe);
                main_pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                main_pass.set_vertex_buffer(1, self.zombie_buffer.slice(..));
                main_pass.set_index_buffer(
                    mesh.index_buffer.slice(..),
                    wgpu::IndexFormat::Uint16,
                );
                main_pass.draw_indexed(0..mesh.index_count, 0, 0..zombie_main_count);
                draw_calls += 1;
            }

            if xeno_main_count > 0 {
                let mesh = &self.meshes[xeno_mesh_idx];
                main_pass.set_pipeline(scene_xeno_pipe);
                main_pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                main_pass.set_vertex_buffer(1, self.xeno_buffer.slice(..));
                main_pass.set_index_buffer(
                    mesh.index_buffer.slice(..),
                    wgpu::IndexFormat::Uint16,
                );
                main_pass.draw_indexed(0..mesh.index_count, 0, 0..xeno_main_count);
                draw_calls += 1;
            }
            // Front-to-back friendly order: animated creatures, then props, terrain LAST.
            // The terrain covers most of the screen; drawing it after everything else lets
            // early-Z reject every ground pixel hidden under props/creatures (no double shading).
            if !self.draw_batches.is_empty() {
                main_pass.set_pipeline(scene_pipe);
                main_pass.set_vertex_buffer(1, self.instance_buffer.slice(..));

                for terrain_pass in [false, true] {
                    for batch in &self.draw_batches {
                        let is_terrain = TERRAIN_MESHES.contains(&batch.mesh_idx);
                        if is_terrain != terrain_pass {
                            continue;
                        }
                        let mesh = &self.meshes[batch.mesh_idx];
                        main_pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                        main_pass.set_index_buffer(
                            mesh.index_buffer.slice(..),
                            wgpu::IndexFormat::Uint16,
                        );
                        main_pass.draw_indexed(0..mesh.index_count, 0, batch.start..batch.end);
                        draw_calls += 1;
                    }
                }
            }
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
                let w = target.width();
                let h = target.height();
                let padded = (w * 4 + 255) & !255;
                let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("screenshot_readback"),
                    size: (padded * h) as u64,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                });
                encoder.copy_texture_to_buffer(
                    target.as_image_copy(),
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

        if let Some(frame) = output {
            frame.present();
        }

        Ok(RenderStats {
            draw_calls,
            total_instances: main_instances as u32 + zombie_main_count + xeno_main_count + beast_main_count,
            culled_instances: self.culled_count,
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

    fn ensure_zombie_capacity(&mut self, required: usize) {
        if required <= self.zombie_capacity {
            return;
        }
        let new_cap = required.max(self.zombie_capacity * 2).next_power_of_two();
        self.zombie_buffer = create_zombie_buffer(&self.device, new_cap);
        self.zombie_capacity = new_cap;
    }

    fn ensure_xeno_capacity(&mut self, required: usize) {
        if required <= self.xeno_capacity {
            return;
        }
        let new_cap = required.max(self.xeno_capacity * 2).next_power_of_two();
        self.xeno_buffer = create_xeno_buffer(&self.device, new_cap);
        self.xeno_capacity = new_cap;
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
fn casts_shadow(mesh_idx: usize) -> bool {
    !TERRAIN_MESHES.contains(&mesh_idx)
        && mesh_idx != MeshId::StormCloud as usize
        && mesh_idx != MeshId::Tracer as usize
        && mesh_idx != MeshId::Particle as usize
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
    surface: Option<&wgpu::Surface<'_>>,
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
                compatible_surface: surface,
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

fn create_zombie_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("zombie_instance_buffer"),
        size: (capacity * std::mem::size_of::<ZombieInstanceRaw>()) as wgpu::BufferAddress,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn create_xeno_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("xeno_instance_buffer"),
        size: (capacity * std::mem::size_of::<ZombieInstanceRaw>()) as wgpu::BufferAddress,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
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

fn configure_target(
    surface: Option<&wgpu::Surface<'_>>,
    device: &wgpu::Device,
    config: &wgpu::SurfaceConfiguration,
) -> Option<wgpu::Texture> {
    if let Some(surface) = surface {
        surface.configure(device, config);
        return None;
    }
    Some(device.create_texture(&wgpu::TextureDescriptor {
        label: Some("sandbox_capture"),
        size: wgpu::Extent3d {
            width: config.width,
            height: config.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: config.format,
        usage: config.usage,
        view_formats: &[],
    }))
}
