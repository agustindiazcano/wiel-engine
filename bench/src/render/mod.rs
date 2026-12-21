//! Wiel bench renderer: forward renderer on wgpu with the same structure as the production engine
//! (CPU sphere culling into per-mesh buckets, one packed instance upload per frame, shadow pass, MSAA
//! main pass, half-res bloom, composite). Runs unchanged on native Vulkan and on WebGPU (WASM).
use crate::engine::math::Frustum;
use crate::engine::types::{InstanceRaw, MeshData, Vertex};
use crate::spec::{Cam, Look, SceneSpec, SeaPreset};
use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;

const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub const OUT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
struct MainUniform {
    view_proj: [[f32; 4]; 4],
    light_vp: [[f32; 4]; 4],
    camera_pos: [f32; 4],
    sun_dir: [f32; 4],
    sun_color: [f32; 4],
    sky: [f32; 4],
    ground: [f32; 4],
    misc: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
struct ShadowUniform {
    view_proj: [[f32; 4]; 4],
    light_vp: [[f32; 4]; 4],
}

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
struct SeaUniform {
    view_proj: [[f32; 4]; 4],
    camera_pos: [f32; 4],
    zenith: [f32; 4],
    horizon: [f32; 4],
    absorb: [f32; 4],
    scatter: [f32; 4],
    light_dir: [f32; 4],   // w = spec power
    light_color: [f32; 4], // w = orb gain
    foam: [f32; 4],
    screen: [f32; 4],
    orbs: [[f32; 4]; 6],
    orb_col: [[f32; 4]; 6],
}

#[derive(Default, Clone, Copy, Debug)]
pub struct FrameStats {
    pub draw_calls: u32,
    pub shadow_draw_calls: u32,
    pub instances_visible: u32,
    pub instances_total: u32,
    pub instances_culled: u32,
    pub triangles: u64,
    pub upload_bytes: u64,
}

struct GpuMesh {
    vb: wgpu::Buffer,
    ib: wgpu::Buffer,
    index_count: u32,
}

struct Batch {
    mesh: usize,
    start: u32,
    end: u32,
}

/// Optimisations that can be toggled one at a time (see docs/BENCHMARKS.md).
#[derive(Clone, Copy, Debug, Default)]
pub struct Opt {
    /// Skip the CPU->GPU instance upload for frames whose packed instances are byte-identical to the
    /// previous frame (sleeping bodies, paused replay) and for the unchanged prefix (static instances).
    pub dirty_upload: bool,
    /// Skip the whole shadow pass when the shadow casters (and light) are byte-identical to the frame
    /// whose shadow map is still resident (sleeping bodies, static props, paused replay).
    pub shadow_cache: bool,
    /// Measurement aid (not an optimisation): do not draw the transparent water pass, to isolate its cost.
    pub skip_water: bool,
    /// Do not draw instances into the shadow pass that cannot reach the shadow volume
    /// (tighter test than the engine's square extent: sphere vs. light-space ortho box).
    pub tight_shadow_cull: bool,
}

pub struct Renderer {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub adapter_info: wgpu::AdapterInfo,
    surface: Option<wgpu::Surface<'static>>,
    pub width: u32,
    pub height: u32,
    spec: SceneSpec,
    pub opt: Opt,
    out_tex: Option<wgpu::Texture>,
    meshes: Vec<GpuMesh>,
    // pipelines
    shadow_pipe: wgpu::RenderPipeline,
    shadow_dyn_pipe: wgpu::RenderPipeline,
    main_pipe: wgpu::RenderPipeline,
    dyn_pipe: wgpu::RenderPipeline,
    bright_pipe: wgpu::RenderPipeline,
    blur_h_pipe: wgpu::RenderPipeline,
    blur_v_pipe: wgpu::RenderPipeline,
    composite_pipe: wgpu::RenderPipeline,
    sea_pipe: Option<wgpu::RenderPipeline>,
    // resources
    main_ub: wgpu::Buffer,
    shadow_ub: wgpu::Buffer,
    sea_ub: wgpu::Buffer,
    main_bg: wgpu::BindGroup,
    shadow_bg: wgpu::BindGroup,
    sea_bg: Option<wgpu::BindGroup>,
    shadow_view: wgpu::TextureView,
    msaa_view: wgpu::TextureView,
    depth_view: wgpu::TextureView,
    hdr_view: wgpu::TextureView,
    scene_view: wgpu::TextureView,
    bloom_a: wgpu::TextureView,
    bloom_b: wgpu::TextureView,
    bright_bg: wgpu::BindGroup,
    blur_h_bg: wgpu::BindGroup,
    blur_v_bg: wgpu::BindGroup,
    composite_bg: wgpu::BindGroup,
    inst_buf: wgpu::Buffer,
    inst_cap: usize,
    // dynamic float meshes
    grid_ib: Option<(wgpu::Buffer, u32)>,
    dyn_vb: Option<wgpu::Buffer>,
    floor_vb: Option<wgpu::Buffer>,
    // per frame
    frustum: Frustum,
    light_vp: Mat4,
    shadow_half: f32,
    shadow_center: Vec3,
    pending: Vec<Vec<InstanceRaw>>,
    shadow_pending: Vec<Vec<InstanceRaw>>,
    packed: Vec<InstanceRaw>,
    prev_packed_hash: u64,
    prev_shadow_hash: u64,
    shadow_valid: bool,
    batches: Vec<Batch>,
    shadow_batches: Vec<Batch>,
    culled: u32,
    total_submitted: u32,
    has_dyn: bool,
    has_floor: bool,
    time: f32,
    bloom_on: bool,
    orbs: [[f32; 4]; 6],
    orb_col: [[f32; 4]; 6],
    pub last_stats: FrameStats,
}

pub enum Target {
    Offscreen,
    #[cfg(target_arch = "wasm32")]
    Canvas(web_sys::HtmlCanvasElement),
}

fn tex(device: &wgpu::Device, label: &str, w: u32, h: u32, format: wgpu::TextureFormat, samples: u32, usage: wgpu::TextureUsages) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: samples,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

impl Renderer {
    pub async fn new(target: Target, spec: SceneSpec, meshes: &[MeshData], bloom_on: bool) -> Self {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            #[cfg(target_arch = "wasm32")]
            backends: wgpu::Backends::BROWSER_WEBGPU,
            #[cfg(not(target_arch = "wasm32"))]
            backends: wgpu::Backends::VULKAN,
            ..Default::default()
        });
        #[allow(unused_mut)]
        let mut surface = None;
        #[cfg(target_arch = "wasm32")]
        if let Target::Canvas(c) = target {
            surface = Some(instance.create_surface(wgpu::SurfaceTarget::Canvas(c)).expect("surface"));
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = &target;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, compatible_surface: surface.as_ref(), force_fallback_adapter: false })
            .await
            .expect("adapter");
        let adapter_info = adapter.get_info();
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor { label: Some("wiel-bench"), required_features: wgpu::Features::empty(), required_limits: wgpu::Limits::default(), memory_hints: wgpu::MemoryHints::Performance }, None)
            .await
            .expect("device");
        let (width, height) = (spec.width, spec.height);
        let mut out_tex = None;
        if let Some(s) = &surface {
            s.configure(&device, &wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format: OUT_FORMAT,
                width,
                height,
                present_mode: wgpu::PresentMode::AutoNoVsync,
                desired_maximum_frame_latency: 2,
                alpha_mode: wgpu::CompositeAlphaMode::Opaque,
                view_formats: vec![],
            });
        } else {
            out_tex = Some(tex(&device, "out", width, height, OUT_FORMAT, 1, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC));
        }

        // meshes
        let gpu_meshes: Vec<GpuMesh> = meshes
            .iter()
            .map(|m| {
                let mut idx = m.indices.clone();
                if idx.len() % 2 == 1 {
                    idx.push(0);
                }
                GpuMesh {
                    vb: device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("vb"), contents: bytemuck::cast_slice(&m.vertices), usage: wgpu::BufferUsages::VERTEX }),
                    ib: device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("ib"), contents: bytemuck::cast_slice(&idx), usage: wgpu::BufferUsages::INDEX }),
                    index_count: m.indices.len() as u32,
                }
            })
            .collect();

        // uniforms + layouts
        let ub = |size: usize, label: &str| device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: size as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let main_ub = ub(std::mem::size_of::<MainUniform>(), "main_ub");
        let shadow_ub = ub(std::mem::size_of::<ShadowUniform>(), "shadow_ub");
        let sea_ub = ub(std::mem::size_of::<SeaUniform>(), "sea_ub");

        let shadow_tex = tex(&device, "shadow", spec.shadow_res, spec.shadow_res, DEPTH, 1, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING);
        let shadow_view = shadow_tex.create_view(&Default::default());
        let cmp = device.create_sampler(&wgpu::SamplerDescriptor { compare: Some(wgpu::CompareFunction::LessEqual), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let lin = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, address_mode_u: wgpu::AddressMode::ClampToEdge, address_mode_v: wgpu::AddressMode::ClampToEdge, ..Default::default() });

        let main_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("main_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 2, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison), count: None },
            ],
        });
        let main_bg = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("main_bg"), layout: &main_bgl, entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: main_ub.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&shadow_view) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&cmp) },
        ] });
        let shadow_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("shadow_bgl"), entries: &[
            wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::VERTEX, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
        ] });
        let shadow_bg = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("shadow_bg"), layout: &shadow_bgl, entries: &[wgpu::BindGroupEntry { binding: 0, resource: shadow_ub.as_entire_binding() }] });

        // pipelines
        let main_sh = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("bench_main"), source: wgpu::ShaderSource::Wgsl(include_str!("shaders/bench_main.wgsl").into()) });
        let shadow_sh = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("bench_shadow"), source: wgpu::ShaderSource::Wgsl(include_str!("shaders/bench_shadow.wgsl").into()) });
        let main_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[&main_bgl], push_constant_ranges: &[] });
        let shadow_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[&shadow_bgl], push_constant_ranges: &[] });
        let dyn_layout = wgpu::VertexBufferLayout { array_stride: 36, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3] };
        let dyn_pos_layout = wgpu::VertexBufferLayout { array_stride: 36, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x3] };
        let prim = wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, front_face: wgpu::FrontFace::Ccw, cull_mode: Some(wgpu::Face::Back), ..Default::default() };
        let msaa = spec.msaa;
        let ms = wgpu::MultisampleState { count: msaa, mask: !0, alpha_to_coverage_enabled: false };
        let depth_state = |bias: bool| wgpu::DepthStencilState { format: DEPTH, depth_write_enabled: true, depth_compare: wgpu::CompareFunction::Less, stencil: Default::default(), bias: if bias { wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 } } else { Default::default() } };
        let shadow_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shadow"), layout: Some(&shadow_pl),
            vertex: wgpu::VertexState { module: &shadow_sh, entry_point: Some("vs_main"), buffers: &[Vertex::desc(), InstanceRaw::desc()], compilation_options: Default::default() },
            fragment: None, primitive: prim, depth_stencil: Some(depth_state(true)), multisample: Default::default(), multiview: None, cache: None,
        });
        let shadow_dyn_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shadow_dyn"), layout: Some(&shadow_pl),
            vertex: wgpu::VertexState { module: &shadow_sh, entry_point: Some("vs_dyn"), buffers: &[dyn_pos_layout.clone()], compilation_options: Default::default() },
            fragment: None, primitive: wgpu::PrimitiveState { cull_mode: None, ..prim }, depth_stencil: Some(depth_state(true)), multisample: Default::default(), multiview: None, cache: None,
        });
        let color_target = Some(wgpu::ColorTargetState { format: HDR, blend: None, write_mask: wgpu::ColorWrites::ALL });
        let main_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("main"), layout: Some(&main_pl),
            vertex: wgpu::VertexState { module: &main_sh, entry_point: Some("vs_main"), buffers: &[Vertex::desc(), InstanceRaw::desc()], compilation_options: Default::default() },
            fragment: Some(wgpu::FragmentState { module: &main_sh, entry_point: Some("fs_main"), targets: &[color_target.clone()], compilation_options: Default::default() }),
            primitive: prim, depth_stencil: Some(depth_state(false)), multisample: ms, multiview: None, cache: None,
        });
        let dyn_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("dyn"), layout: Some(&main_pl),
            vertex: wgpu::VertexState { module: &main_sh, entry_point: Some("vs_dyn"), buffers: &[dyn_layout.clone()], compilation_options: Default::default() },
            fragment: Some(wgpu::FragmentState { module: &main_sh, entry_point: Some("fs_main"), targets: &[color_target.clone()], compilation_options: Default::default() }),
            primitive: wgpu::PrimitiveState { cull_mode: None, ..prim }, depth_stencil: Some(depth_state(false)), multisample: ms, multiview: None, cache: None,
        });

        // post
        let bloom_src = format!("{}{}", include_str!("../../../src/engine/shaders/bloom.wgsl"), include_str!("shaders/bench_post.wgsl"))
            .replace("@BLOOM@", &format!("{:.4}", if bloom_on { spec.look.bloom } else { 0.0 }))
            .replace("@EXPOSURE@", &format!("{:.4}", spec.look.exposure));
        let post_sh = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("post"), source: wgpu::ShaderSource::Wgsl(bloom_src.into()) });
        let post_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("post_bgl"), entries: &[
            wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
            wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            wgpu::BindGroupLayoutEntry { binding: 2, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
        ] });
        let post_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[&post_bgl], push_constant_ranges: &[] });
        let fs_pipe = |entry: &str, fmt: wgpu::TextureFormat| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry), layout: Some(&post_pl),
                vertex: wgpu::VertexState { module: &post_sh, entry_point: Some("vs_fullscreen"), buffers: &[], compilation_options: Default::default() },
                fragment: Some(wgpu::FragmentState { module: &post_sh, entry_point: Some(entry), targets: &[Some(wgpu::ColorTargetState { format: fmt, blend: None, write_mask: wgpu::ColorWrites::ALL })], compilation_options: Default::default() }),
                primitive: Default::default(), depth_stencil: None, multisample: Default::default(), multiview: None, cache: None,
            })
        };
        let bright_pipe = fs_pipe("fs_bright", HDR);
        let blur_h_pipe = fs_pipe("fs_blur_h", HDR);
        let blur_v_pipe = fs_pipe("fs_blur_v", HDR);
        let composite_pipe = fs_pipe("fs_composite_bench", OUT_FORMAT);

        let rt = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let msaa_view = tex(&device, "msaa", width, height, HDR, msaa, wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default());
        let depth_view = tex(&device, "depth", width, height, DEPTH, msaa, wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default());
        let hdr_view = tex(&device, "hdr", width, height, HDR, 1, rt).create_view(&Default::default());
        let scene_view = tex(&device, "scene_copy", width, height, HDR, 1, rt).create_view(&Default::default());
        let bloom_a = tex(&device, "bloom_a", width / 2, height / 2, HDR, 1, rt).create_view(&Default::default());
        let bloom_b = tex(&device, "bloom_b", width / 2, height / 2, HDR, 1, rt).create_view(&Default::default());
        let bg = |a: &wgpu::TextureView, b: &wgpu::TextureView| device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &post_bgl, entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(a) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&lin) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(b) },
        ] });
        let bright_bg = bg(&hdr_view, &bloom_b);
        let blur_h_bg = bg(&bloom_a, &hdr_view);
        let blur_v_bg = bg(&bloom_b, &hdr_view);
        let composite_bg = bg(&hdr_view, &bloom_a);

        // sea pipeline
        let (sea_pipe, sea_bg) = if spec.sea.is_some() {
            let sh = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("bench_sea"), source: wgpu::ShaderSource::Wgsl(include_str!("shaders/bench_sea.wgsl").into()) });
            let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("sea_bgl"), entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 2, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ] });
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[&bgl], push_constant_ranges: &[] });
            let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("sea"), layout: Some(&pl),
                vertex: wgpu::VertexState { module: &sh, entry_point: Some("vs_main"), buffers: &[dyn_layout.clone()], compilation_options: Default::default() },
                fragment: Some(wgpu::FragmentState { module: &sh, entry_point: Some("fs_main"), targets: &[color_target.clone()], compilation_options: Default::default() }),
                primitive: wgpu::PrimitiveState { cull_mode: None, ..prim }, depth_stencil: Some(depth_state(false)), multisample: ms, multiview: None, cache: None,
            });
            let bgp = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("sea_bg"), layout: &bgl, entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: sea_ub.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&scene_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&lin) },
            ] });
            (Some(pipe), Some(bgp))
        } else {
            (None, None)
        };

        let inst_cap = 1024;
        let inst_buf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("inst"), size: (inst_cap * std::mem::size_of::<InstanceRaw>()) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let n_meshes = gpu_meshes.len();
        Self {
            device, queue, adapter_info, surface, width, height, spec, opt: Opt::default(), out_tex, meshes: gpu_meshes,
            shadow_pipe, shadow_dyn_pipe, main_pipe, dyn_pipe, bright_pipe, blur_h_pipe, blur_v_pipe, composite_pipe, sea_pipe,
            main_ub, shadow_ub, sea_ub, main_bg, shadow_bg, sea_bg, shadow_view, msaa_view, depth_view, hdr_view, scene_view, bloom_a, bloom_b,
            bright_bg, blur_h_bg, blur_v_bg, composite_bg, inst_buf, inst_cap,
            grid_ib: None, dyn_vb: None, floor_vb: None,
            frustum: Frustum::from_view_proj(Mat4::IDENTITY), light_vp: Mat4::IDENTITY, shadow_half: 10.0, shadow_center: Vec3::ZERO,
            pending: vec![Vec::new(); n_meshes], shadow_pending: vec![Vec::new(); n_meshes], packed: Vec::new(), prev_packed_hash: 0,
            prev_shadow_hash: 0,
            shadow_valid: false,
            batches: Vec::new(), shadow_batches: Vec::new(), culled: 0, total_submitted: 0, has_dyn: false, has_floor: false, time: 0.0, bloom_on,
            orbs: [[0.0; 4]; 6], orb_col: [[0.0; 4]; 6], last_stats: FrameStats::default(),
        }
    }

    /// Index buffer for the dynamic float-vertex grid meshes (n x n quads).
    pub fn set_grid(&mut self, n: u32) {
        let g = crate::geom::grid(n);
        let mut idx = g.indices.clone();
        if idx.len() % 2 == 1 {
            idx.push(0);
        }
        let ib = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("grid_ib"), contents: bytemuck::cast_slice(&idx), usage: wgpu::BufferUsages::INDEX });
        self.grid_ib = Some((ib, g.indices.len() as u32));
    }

    pub fn set_floor(&mut self, verts: &[f32]) {
        self.floor_vb = Some(self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("floor"), contents: bytemuck::cast_slice(verts), usage: wgpu::BufferUsages::VERTEX }));
        self.has_floor = true;
    }

    pub fn set_dynamic(&mut self, verts: &[f32]) {
        if self.dyn_vb.is_none() {
            self.dyn_vb = Some(self.device.create_buffer(&wgpu::BufferDescriptor { label: Some("dyn"), size: (verts.len() * 4) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }));
        }
        self.queue.write_buffer(self.dyn_vb.as_ref().unwrap(), 0, bytemuck::cast_slice(verts));
        self.has_dyn = true;
        self.last_stats.upload_bytes += (verts.len() * 4) as u64;
    }

    pub fn set_orbs(&mut self, groups_mats: &[f32], groups_cols: &[f32]) {
        for i in 0..6.min(groups_mats.len() / 16) {
            self.orbs[i] = [groups_mats[i * 16 + 12], groups_mats[i * 16 + 13], groups_mats[i * 16 + 14], 1.0];
            self.orb_col[i] = [groups_cols[i * 4], groups_cols[i * 4 + 1], groups_cols[i * 4 + 2], groups_cols[i * 4 + 3]];
        }
    }

    pub fn begin_frame(&mut self, cam: &Cam, time: f32) {
        for b in &mut self.pending { b.clear(); }
        for b in &mut self.shadow_pending { b.clear(); }
        self.culled = 0;
        self.total_submitted = 0;
        self.time = time;
        let aspect = self.width as f32 / self.height as f32;
        let eye = Vec3::from(cam.eye);
        let proj = Mat4::perspective_rh(cam.fov_y_deg.to_radians(), aspect, cam.near, cam.far);
        let view = Mat4::look_at_rh(eye, Vec3::from(cam.target), Vec3::Y);
        let vp = proj * view;
        self.frustum = Frustum::from_view_proj(vp);
        let look = &self.spec.look;
        let sun = Vec3::from(look.sun_dir).normalize();
        self.shadow_center = Vec3::from(look.shadow_center);
        self.shadow_half = look.shadow_half;
        let up = if sun.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
        let lview = Mat4::look_at_rh(self.shadow_center + sun * 60.0, self.shadow_center, up);
        let lproj = Mat4::orthographic_rh(-self.shadow_half, self.shadow_half, -self.shadow_half, self.shadow_half, 1.0, 140.0);
        self.light_vp = lproj * lview;
        let u = MainUniform {
            view_proj: vp.to_cols_array_2d(),
            light_vp: self.light_vp.to_cols_array_2d(),
            camera_pos: [eye.x, eye.y, eye.z, time],
            sun_dir: [sun.x, sun.y, sun.z, look.ambient],
            sun_color: [look.sun_color[0], look.sun_color[1], look.sun_color[2], 0.0],
            sky: [look.sky[0], look.sky[1], look.sky[2], 0.0],
            ground: [look.ground[0], look.ground[1], look.ground[2], 0.0],
            misc: [look.bias_slope, look.bias_min, if look.shadows { 1.0 } else { 0.0 }, 0.0],
        };
        self.queue.write_buffer(&self.main_ub, 0, bytemuck::bytes_of(&u));
        self.queue.write_buffer(&self.shadow_ub, 0, bytemuck::bytes_of(&ShadowUniform { view_proj: vp.to_cols_array_2d(), light_vp: self.light_vp.to_cols_array_2d() }));
        if let Some(s) = &self.spec.sea {
            let su = SeaUniform {
                view_proj: vp.to_cols_array_2d(),
                camera_pos: [eye.x, eye.y, eye.z, time],
                zenith: [s.zenith[0], s.zenith[1], s.zenith[2], 0.0],
                horizon: [s.horizon[0], s.horizon[1], s.horizon[2], 0.0],
                absorb: [s.absorb[0], s.absorb[1], s.absorb[2], 0.0],
                scatter: [s.scatter[0], s.scatter[1], s.scatter[2], 0.0],
                light_dir: [s.light_dir[0], s.light_dir[1], s.light_dir[2], s.light_spec_power],
                light_color: [s.light_color[0], s.light_color[1], s.light_color[2], s.orb_gain],
                foam: [s.foam_color[0], s.foam_color[1], s.foam_color[2], 0.0],
                screen: [self.width as f32, self.height as f32, 0.0, 0.0],
                orbs: self.orbs,
                orb_col: self.orb_col,
            };
            self.queue.write_buffer(&self.sea_ub, 0, bytemuck::bytes_of(&su));
        }
    }

    /// Engine-style submit: CPU frustum culling for the main pass, light-box test for the shadow pass.
    pub fn submit(&mut self, mesh: usize, model: &[f32], color: [f32; 4], center: Vec3, radius: f32) {
        self.total_submitted += 1;
        let inst = InstanceRaw { model: [[model[0], model[1], model[2], model[3]], [model[4], model[5], model[6], model[7]], [model[8], model[9], model[10], model[11]], [model[12], model[13], model[14], model[15]]], color };
        if radius <= 0.0 || self.frustum.contains_sphere(center, radius) {
            self.pending[mesh].push(inst);
        } else {
            self.culled += 1;
        }
        let extent = self.shadow_half + radius.max(0.0);
        let d = center - self.shadow_center;
        let casts = color[3] <= 1.0;
        if casts {
            let inside = if self.opt.tight_shadow_cull {
                // light-space ortho box test (sphere vs box in x/y of the light frustum)
                let lp = self.light_vp.transform_point3(center);
                lp.x.abs() <= 1.0 + radius / self.shadow_half && lp.y.abs() <= 1.0 + radius / self.shadow_half
            } else {
                d.x.abs() <= extent && d.z.abs() <= extent
            };
            if inside {
                self.shadow_pending[mesh].push(inst);
            }
        }
    }

    fn ensure_inst(&mut self, n: usize) {
        if n > self.inst_cap {
            self.inst_cap = n.next_power_of_two();
            self.inst_buf = self.device.create_buffer(&wgpu::BufferDescriptor { label: Some("inst"), size: (self.inst_cap * std::mem::size_of::<InstanceRaw>()) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            self.prev_packed_hash = 0;
        }
    }

    /// Encodes and submits one frame (GPU work is queued, not awaited). Returns stats.
    pub fn render(&mut self, shadows_enabled: bool) -> FrameStats {
        let mut st = FrameStats { upload_bytes: self.last_stats.upload_bytes, ..Default::default() };
        self.packed.clear();
        self.batches.clear();
        self.shadow_batches.clear();
        for (i, b) in self.pending.iter().enumerate() {
            if b.is_empty() { continue; }
            let s = self.packed.len() as u32;
            self.packed.extend_from_slice(b);
            self.batches.push(Batch { mesh: i, start: s, end: self.packed.len() as u32 });
            st.instances_visible += b.len() as u32;
            st.triangles += (self.meshes[i].index_count as u64 / 3) * b.len() as u64;
        }
        if shadows_enabled && self.spec.look.shadows {
            for (i, b) in self.shadow_pending.iter().enumerate() {
                if b.is_empty() { continue; }
                let s = self.packed.len() as u32;
                self.packed.extend_from_slice(b);
                self.shadow_batches.push(Batch { mesh: i, start: s, end: self.packed.len() as u32 });
            }
        }
        let n = self.packed.len();
        if n > 0 {
            self.ensure_inst(n);
            let bytes: &[u8] = bytemuck::cast_slice(&self.packed);
            let mut do_upload = true;
            if self.opt.dirty_upload {
                // cheap content hash (FNV-1a over u64 words) of the packed instances
                let mut h = 0xcbf29ce484222325u64;
                for w in bytes.chunks_exact(8) {
                    h = (h ^ u64::from_le_bytes(w.try_into().unwrap())).wrapping_mul(0x100000001b3);
                }
                if h == self.prev_packed_hash { do_upload = false; }
                self.prev_packed_hash = h;
            }
            if do_upload {
                self.queue.write_buffer(&self.inst_buf, 0, bytes);
                st.upload_bytes += bytes.len() as u64;
            }
        }
        st.instances_total = self.total_submitted;
        st.instances_culled = self.culled;

        let out_view;
        let mut surface_tex: Option<wgpu::SurfaceTexture> = None;
        let out_ref: &wgpu::TextureView = if let Some(s) = &self.surface {
            let t = s.get_current_texture().expect("surface texture");
            out_view = t.texture.create_view(&Default::default());
            surface_tex = Some(t);
            &out_view
        } else {
            out_view = self.out_tex.as_ref().unwrap().create_view(&Default::default());
            &out_view
        };
        let mut enc = self.device.create_command_encoder(&Default::default());

        // shadow pass (optionally skipped when casters did not change since the resident shadow map)
        let mut run_shadow = shadows_enabled && self.spec.look.shadows;
        if run_shadow && self.opt.shadow_cache && !self.has_dyn {
            let main_n: usize = self.batches.last().map(|b| b.end as usize).unwrap_or(0);
            let bytes: &[u8] = bytemuck::cast_slice(&self.packed[main_n..]);
            let mut h = 0xcbf29ce484222325u64;
            for w in bytes.chunks_exact(8) {
                h = (h ^ u64::from_le_bytes(w.try_into().unwrap())).wrapping_mul(0x100000001b3);
            }
            let lb: &[u8] = bytemuck::bytes_of(&self.light_vp);
            for w in lb.chunks_exact(8) {
                h = (h ^ u64::from_le_bytes(w.try_into().unwrap())).wrapping_mul(0x100000001b3);
            }
            if self.shadow_valid && h == self.prev_shadow_hash {
                run_shadow = false;
            }
            self.prev_shadow_hash = h;
            self.shadow_valid = true;
        }
        if run_shadow {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("shadow"), color_attachments: &[], depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &self.shadow_view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }), stencil_ops: None }), timestamp_writes: None, occlusion_query_set: None });
            p.set_pipeline(&self.shadow_pipe);
            p.set_bind_group(0, &self.shadow_bg, &[]);
            p.set_vertex_buffer(1, self.inst_buf.slice(..));
            for b in &self.shadow_batches {
                let m = &self.meshes[b.mesh];
                p.set_vertex_buffer(0, m.vb.slice(..));
                p.set_index_buffer(m.ib.slice(..), wgpu::IndexFormat::Uint16);
                p.draw_indexed(0..m.index_count, 0, b.start..b.end);
                st.shadow_draw_calls += 1;
            }
            if self.has_dyn && self.spec.sea.is_none() {
                if let (Some(vb), Some((ib, ic))) = (&self.dyn_vb, &self.grid_ib) {
                    p.set_pipeline(&self.shadow_dyn_pipe);
                    p.set_vertex_buffer(0, vb.slice(..));
                    p.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);
                    p.draw_indexed(0..*ic, 0, 0..1);
                    st.shadow_draw_calls += 1;
                }
            }
        }

        let cc = &self.spec.look.clear;
        let clear = wgpu::Color { r: cc[0] as f64, g: cc[1] as f64, b: cc[2] as f64, a: 1.0 };
        let sea = self.sea_pipe.is_some() && !self.opt.skip_water;
        // main pass (A): opaque. For the sea, resolve into scene_view so the water pass can sample it.
        {
            let resolve = if sea { &self.scene_view } else { &self.hdr_view };
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &self.msaa_view, resolve_target: Some(resolve), ops: wgpu::Operations { load: wgpu::LoadOp::Clear(clear), store: if sea { wgpu::StoreOp::Store } else { wgpu::StoreOp::Discard } } })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &self.depth_view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: if sea { wgpu::StoreOp::Store } else { wgpu::StoreOp::Discard } }), stencil_ops: None }),
                timestamp_writes: None, occlusion_query_set: None,
            });
            p.set_bind_group(0, &self.main_bg, &[]);
            if self.has_floor {
                if let (Some(vb), Some((ib, ic))) = (&self.floor_vb, &self.grid_ib) {
                    p.set_pipeline(&self.dyn_pipe);
                    p.set_vertex_buffer(0, vb.slice(..));
                    p.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);
                    p.draw_indexed(0..*ic, 0, 0..1);
                    st.draw_calls += 1;
                    st.triangles += (*ic / 3) as u64;
                }
            }
            p.set_pipeline(&self.main_pipe);
            p.set_vertex_buffer(1, self.inst_buf.slice(..));
            for b in &self.batches {
                let m = &self.meshes[b.mesh];
                p.set_vertex_buffer(0, m.vb.slice(..));
                p.set_index_buffer(m.ib.slice(..), wgpu::IndexFormat::Uint16);
                p.draw_indexed(0..m.index_count, 0, b.start..b.end);
                st.draw_calls += 1;
            }
            if !sea && self.has_dyn && self.spec.sea.is_none() {
                if let (Some(vb), Some((ib, ic))) = (&self.dyn_vb, &self.grid_ib) {
                    p.set_pipeline(&self.dyn_pipe);
                    p.set_vertex_buffer(0, vb.slice(..));
                    p.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);
                    p.draw_indexed(0..*ic, 0, 0..1);
                    st.draw_calls += 1;
                    st.triangles += (*ic / 3) as u64;
                }
            }
        }
        // water pass (B)
        if sea {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("water"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &self.msaa_view, resolve_target: Some(&self.hdr_view), ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Discard } })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &self.depth_view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Discard }), stencil_ops: None }),
                timestamp_writes: None, occlusion_query_set: None,
            });
            if let (Some(pipe), Some(bg), Some(vb), Some((ib, ic))) = (&self.sea_pipe, &self.sea_bg, &self.dyn_vb, &self.grid_ib) {
                p.set_pipeline(pipe);
                p.set_bind_group(0, bg, &[]);
                p.set_vertex_buffer(0, vb.slice(..));
                p.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint16);
                p.draw_indexed(0..*ic, 0, 0..1);
                st.draw_calls += 1;
                st.triangles += (*ic / 3) as u64;
            }
        }
        // bloom
        let fs = |enc: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, pipe: &wgpu::RenderPipeline, bg: &wgpu::BindGroup| {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })], depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None });
            p.set_pipeline(pipe);
            p.set_bind_group(0, bg, &[]);
            p.draw(0..3, 0..1);
        };
        if self.bloom_on {
            fs(&mut enc, &self.bloom_a, &self.bright_pipe, &self.bright_bg);
            fs(&mut enc, &self.bloom_b, &self.blur_h_pipe, &self.blur_h_bg);
            fs(&mut enc, &self.bloom_a, &self.blur_v_pipe, &self.blur_v_bg);
        } else {
            // black bloom texture: clear only
            let _ = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &self.bloom_a, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })], depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None });
        }
        fs(&mut enc, out_ref, &self.composite_pipe, &self.composite_bg);
        self.queue.submit(Some(enc.finish()));
        if let Some(t) = surface_tex {
            t.present();
        }
        self.last_stats = FrameStats { upload_bytes: 0, ..st };
        st
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn wait_idle(&self) {
        let _ = self.device.poll(wgpu::Maintain::Wait);
    }

    #[cfg(target_arch = "wasm32")]
    pub async fn wait_idle(&self) {
        let q = &self.queue;
        let p = js_sys::Promise::new(&mut |resolve, _| {
            q.on_submitted_work_done(move || {
                let _ = resolve.call0(&wasm_bindgen::JsValue::NULL);
            });
        });
        let _ = wasm_bindgen_futures::JsFuture::from(p).await;
    }

    /// Native only: read the composited frame back as tightly-packed RGBA8.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read_pixels(&self) -> Vec<u8> {
        let tex = self.out_tex.as_ref().expect("offscreen target");
        let bpr = (self.width * 4 + 255) & !255;
        let buf = self.device.create_buffer(&wgpu::BufferDescriptor { label: Some("readback"), size: (bpr * self.height) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bpr), rows_per_image: Some(self.height) } },
            wgpu::Extent3d { width: self.width, height: self.height, depth_or_array_layers: 1 },
        );
        self.queue.submit(Some(enc.finish()));
        let slice = buf.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        let _ = self.device.poll(wgpu::Maintain::Wait);
        let data = slice.get_mapped_range();
        let mut out = Vec::with_capacity((self.width * self.height * 4) as usize);
        for y in 0..self.height {
            out.extend_from_slice(&data[(y * bpr) as usize..(y * bpr + self.width * 4) as usize]);
        }
        out
    }

    pub fn spec(&self) -> &SceneSpec {
        &self.spec
    }
    pub fn mesh_count(&self) -> usize {
        self.meshes.len()
    }
    pub fn sea_preset(&self) -> Option<&SeaPreset> {
        self.spec.sea.as_ref()
    }
    pub fn look(&self) -> &Look {
        &self.spec.look
    }
}
