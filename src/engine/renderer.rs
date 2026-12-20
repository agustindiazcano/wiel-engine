use std::sync::Arc;

use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;
use winit::window::Window;

use crate::engine::math::Frustum;
use crate::engine::types::{
    HudVertex, InstanceRaw, MeshData, MeshId, RenderStats, SceneUniform, Vertex, ZombieInstanceRaw,
};

const SHADOW_MAP_SIZE: u32 = 1024;
const SHADOW_HALF_EXTENT: f32 = 42.0;
const SHADOW_DIST: f32 = 65.0;
const SHADOW_NEAR: f32 = 1.0;
const SHADOW_FAR: f32 = 140.0;

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const INITIAL_INSTANCE_CAPACITY: usize = 1024;
const INITIAL_ZOMBIE_CAPACITY: usize = 512;
const INITIAL_HUD_VERTEX_CAPACITY: usize = 1024;

const SUN_COLOR: [f32; 3] = [1.0, 0.92, 0.78];
const AMBIENT_STRENGTH: f32 = 0.42;
const FOG_COLOR: [f32; 3] = [0.58, 0.64, 0.70];
const FOG_START: f32 = 45.0;
const FOG_END: f32 = 145.0;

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
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    size: (u32, u32),

    // Depth & shadow resources
    depth_view: wgpu::TextureView,
    shadow_view: wgpu::TextureView,

    // Shared uniform & bind groups
    scene_buffer: wgpu::Buffer,
    shadow_bind_group: wgpu::BindGroup,
    main_bind_group: wgpu::BindGroup,

    // Pipelines
    shadow_pipeline: wgpu::RenderPipeline,
    main_pipeline: wgpu::RenderPipeline,
    zombie_shadow_pipeline: wgpu::RenderPipeline,
    zombie_pipeline: wgpu::RenderPipeline,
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

    // Dynamic 2D HUD batching
    hud_vertices: Vec<HudVertex>,
    hud_buffer: wgpu::Buffer,
    hud_capacity: usize,

    // Per-frame culling state
    frustum: Frustum,
    shadow_center: Vec3,
    culled_count: u32,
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
                    required_features: wgpu::Features::empty(),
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

        let present_mode = if surface_caps
            .present_modes
            .contains(&wgpu::PresentMode::Fifo)
        {
            wgpu::PresentMode::Fifo
        } else {
            surface_caps.present_modes[0]
        };

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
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

        let initial_uniform = SceneUniform {
            view_proj: Mat4::IDENTITY.to_cols_array_2d(),
            light_view_proj: Mat4::IDENTITY.to_cols_array_2d(),
            camera_pos: [0.0, 10.0, 10.0, 1.0],
            sun_dir: [0.55, 0.78, 0.30, AMBIENT_STRENGTH],
            sun_color: [SUN_COLOR[0], SUN_COLOR[1], SUN_COLOR[2], FOG_START],
            fog_color: [FOG_COLOR[0], FOG_COLOR[1], FOG_COLOR[2], FOG_END],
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

        // Shaders
        let shadow_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shadow_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/shadow.wgsl").into()),
        });
        let main_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("main_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/main.wgsl").into()),
        });
        let zombie_shadow_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("zombie_shadow_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/zombie_shadow.wgsl").into()),
        });
        let zombie_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("zombie_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/zombie.wgsl").into()),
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
        let hud_buffer = create_hud_buffer(&device, INITIAL_HUD_VERTEX_CAPACITY);

        Self {
            surface,
            device,
            queue,
            config,
            size: (width, height),
            depth_view,
            shadow_view,
            scene_buffer,
            shadow_bind_group,
            main_bind_group,
            shadow_pipeline,
            main_pipeline,
            zombie_shadow_pipeline,
            zombie_pipeline,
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
            hud_vertices: Vec::with_capacity(INITIAL_HUD_VERTEX_CAPACITY),
            hud_buffer,
            hud_capacity: INITIAL_HUD_VERTEX_CAPACITY,
            frustum: Frustum::from_view_proj(Mat4::IDENTITY),
            shadow_center: Vec3::ZERO,
            culled_count: 0,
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
    }

    pub fn begin_frame(
        &mut self,
        camera_pos: Vec3,
        camera_target: Vec3,
        view_proj: Mat4,
        frustum: Frustum,
    ) {
        for bucket in &mut self.pending_instances {
            bucket.clear();
        }
        for bucket in &mut self.shadow_pending {
            bucket.clear();
        }
        self.zombie_pending.clear();
        self.zombie_shadow_pending.clear();
        self.hud_vertices.clear();
        self.culled_count = 0;
        self.frustum = frustum;
        self.shadow_center = camera_target;

        // Warm afternoon sun direction (normalized vector TO the sun)
        let sun_dir = Vec3::new(0.55, 0.78, 0.30).normalize();
        let light_view_proj = compute_snapped_light_view_proj(camera_target, sun_dir);

        let uniform = SceneUniform {
            view_proj: view_proj.to_cols_array_2d(),
            light_view_proj: light_view_proj.to_cols_array_2d(),
            camera_pos: [camera_pos.x, camera_pos.y, camera_pos.z, 1.0],
            sun_dir: [sun_dir.x, sun_dir.y, sun_dir.z, AMBIENT_STRENGTH],
            sun_color: [SUN_COLOR[0], SUN_COLOR[1], SUN_COLOR[2], FOG_START],
            fog_color: [FOG_COLOR[0], FOG_COLOR[1], FOG_COLOR[2], FOG_END],
        };
        self.queue
            .write_buffer(&self.scene_buffer, 0, bytemuck::bytes_of(&uniform));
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

        let hud_vert_count = self.hud_vertices.len();
        if hud_vert_count > 0 {
            self.ensure_hud_capacity(hud_vert_count);
            self.queue.write_buffer(
                &self.hud_buffer,
                0,
                bytemuck::cast_slice(&self.hud_vertices),
            );
        }

        let output = self.surface.get_current_texture()?;
        let color_view = output
            .texture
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

            if !self.shadow_batches.is_empty() || zombie_shadow_count > 0 {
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
        }

        // Pass 2: Main forward shaded pass
        {
            let mut main_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &color_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: FOG_COLOR[0] as f64,
                            g: FOG_COLOR[1] as f64,
                            b: FOG_COLOR[2] as f64,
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

            if !self.draw_batches.is_empty() || zombie_main_count > 0 {
                main_pass.set_bind_group(0, &self.main_bind_group, &[]);
            }

            if !self.draw_batches.is_empty() {
                main_pass.set_pipeline(&self.main_pipeline);
                main_pass.set_vertex_buffer(1, self.instance_buffer.slice(..));

                for batch in &self.draw_batches {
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

            if zombie_main_count > 0 {
                let mesh = &self.meshes[zombie_mesh_idx];
                main_pass.set_pipeline(&self.zombie_pipeline);
                main_pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                main_pass.set_vertex_buffer(1, self.zombie_buffer.slice(..));
                main_pass.set_index_buffer(
                    mesh.index_buffer.slice(..),
                    wgpu::IndexFormat::Uint16,
                );
                main_pass.draw_indexed(0..mesh.index_count, 0, 0..zombie_main_count);
                draw_calls += 1;
            }
        }

        // Pass 3: 2D HUD overlay pass (1 draw call for all rects)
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

        self.queue.submit(std::iter::once(encoder.finish()));
        output.present();

        Ok(RenderStats {
            draw_calls,
            total_instances: main_instances as u32 + zombie_main_count,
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
    mesh_idx != MeshId::Terrain as usize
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

fn create_hud_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("hud_vertex_buffer"),
        size: (capacity * std::mem::size_of::<HudVertex>()) as wgpu::BufferAddress,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
