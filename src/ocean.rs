//! Multi-scale GPU JONSWAP & TMA FFT Ocean simulation (3 cascades x 64x64) with Jacobian
//! folding whitecaps (`det(J) < 0`), temporal foam persistence, and coastal shoaling.
//!
//! Runs via compute shaders on Vulkan/DX12/Metal/WebGPU when `Quality::fft_ocean` is active;
//! `TOASTER`, `PHOTOREAL (CLASSIC)`, `ULTRA (CLASSIC)`, `WATER LAB` (`Optics::Golden`/`Sapito`),
//! and WebGL2 fall back cleanly to the classic analytic water shader with zero GPU overhead.

use std::f32::consts::{PI, TAU};

use bytemuck::{Pod, Zeroable};

use crate::shaders::{self, wgsl};

const N: usize = 64;
const CASCADES: usize = 3;
const GRAVITY: f32 = 9.81;
const PATCH_SIZES: [f32; CASCADES] = [140.0, 34.0, 9.0];

/// Optical properties of water. Colors are linear RGB and extinction is in inverse meters.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct WaterPalette {
    pub extinction: [f32; 3],
    pub scatter: [f32; 3],
    pub sss: [f32; 3],
    pub foam_tint: [f32; 3],
    pub turbidity: f32,
    pub refraction: f32,
    pub reflection: f32,
}

impl WaterPalette {
    pub const LEGACY: Self = Self::new(
        [0.290, 0.066, 0.050], [0.010, 0.115, 0.170], [0.004, 0.060, 0.055], [1.0; 3], 0.0, 0.0,
    );
    pub const CLEAR: Self = Self::new([0.24, 0.05, 0.03], [0.012, 0.180, 0.220], [0.06, 0.50, 0.55], [0.98, 0.99, 1.00], 0.03, 0.055);
    pub const TROPICAL: Self = Self::new([0.38, 0.06, 0.04], [0.008, 0.140, 0.190], [0.05, 0.45, 0.42], [0.96, 0.99, 1.00], 0.05, 0.055);
    pub const ATLANTIC: Self = Self::new([0.48, 0.19, 0.16], [0.014, 0.042, 0.052], [0.03, 0.14, 0.16], [0.88, 0.92, 0.93], 0.30, 0.045);
    pub const TURBID: Self = Self::new([0.95, 0.55, 0.85], [0.025, 0.075, 0.032], [0.08, 0.22, 0.06], [0.82, 0.85, 0.74], 0.72, 0.030);
    pub const GLACIAL: Self = Self::new([0.32, 0.09, 0.05], [0.010, 0.065, 0.115], [0.04, 0.28, 0.38], [0.92, 0.96, 1.00], 0.12, 0.050);
    pub const MINERAL: Self = Self::new([0.65, 0.18, 0.55], [0.022, 0.110, 0.085], [0.12, 0.55, 0.32], [0.82, 0.98, 0.90], 0.25, 0.050);
    pub const AMAZON: Self = Self::new([0.85, 0.72, 1.35], [0.068, 0.052, 0.018], [0.16, 0.13, 0.04], [0.88, 0.84, 0.72], 0.78, 0.025);
    pub const DARK_RIVER: Self = Self::new([1.15, 0.95, 1.10], [0.016, 0.022, 0.020], [0.04, 0.06, 0.05], [0.84, 0.86, 0.84], 0.62, 0.032);
    pub const LIGHT_CLAY: Self = Self::new([0.68, 0.82, 1.28], [0.220, 0.175, 0.105], [0.38, 0.31, 0.18], [0.95, 0.92, 0.86], 0.88, 0.020);
    pub const ABYSSAL: Self = Self::new([0.72, 0.32, 0.18], [0.002, 0.008, 0.022], [0.006, 0.024, 0.058], [0.80, 0.88, 0.96], 0.18, 0.048);

    pub const fn new(extinction: [f32; 3], scatter: [f32; 3], sss: [f32; 3], foam_tint: [f32; 3], turbidity: f32, refraction: f32) -> Self {
        Self { extinction, scatter, sss, foam_tint, turbidity, refraction, reflection: 1.0 }
    }

    /// Blends the optical palette toward a free full-spectrum RGB color (`[0.5, 0.5, 0.5]` = neutral preset).
    pub fn with_rgb_tint(mut self, rgb: [f32; 3]) -> Self {
        let rgb = rgb.map(|c| c.clamp(0.0, 1.0));
        let dev = rgb.into_iter().map(|c| (c - 0.5).abs()).fold(0.0f32, f32::max);
        if dev < 1e-3 {
            return self;
        }
        let blend = (dev * 2.0).clamp(0.0, 1.0);
        let lin = rgb.map(|c| c.powf(2.2));
        for k in 0..3 {
            let target_scatter = lin[k] * 0.28;
            let target_sss = lin[k] * 0.55;
            let target_ext = 0.16 + (1.0 - lin[k]) * 1.15;
            let target_foam = 0.72 + 0.28 * rgb[k];
            self.scatter[k] += (target_scatter - self.scatter[k]) * blend;
            self.sss[k] += (target_sss - self.sss[k]) * blend;
            self.extinction[k] += (target_ext - self.extinction[k]) * blend;
            self.foam_tint[k] += (target_foam - self.foam_tint[k]) * (blend * 0.45);
        }
        self
    }

    /// Applies independent clarity (0..1, 0.5 = preset), reflection (0..2, 1 = preset)
    /// and refraction (0..2, 1 = preset) controls on top of a base optical palette.
    pub fn with_controls(mut self, clarity: f32, reflection: f32, refraction: f32) -> Self {
        let clarity = clarity.clamp(0.0, 1.0);
        let ext_scale = 2.0f32.powf((0.5 - clarity) * 3.2);
        self.extinction = self.extinction.map(|e| (e * ext_scale).clamp(0.015, 6.0));
        self.turbidity = if clarity >= 0.5 {
            self.turbidity * (1.0 - (clarity - 0.5) * 1.7).clamp(0.0, 1.0)
        } else {
            let t = ((0.5 - clarity) * 1.7).clamp(0.0, 1.0);
            self.turbidity + (0.95 - self.turbidity) * t
        };
        self.reflection = reflection.clamp(0.0, 2.0);
        self.refraction = (self.refraction * refraction.clamp(0.0, 2.0)).clamp(0.0, 0.14);
        self
    }

    pub(crate) fn lanes(self, custom: bool) -> [[f32; 4]; 4] {
        let lane = |[r, g, b]: [f32; 3], w| [r, g, b, w];
        [
            lane(self.extinction, self.turbidity.clamp(0.0, 1.0)),
            lane(self.scatter, self.refraction.max(0.0)),
            lane(self.sss, u8::from(custom) as f32),
            lane(self.foam_tint, self.reflection.clamp(0.0, 2.0)),
        ]
    }
}

impl Default for WaterPalette {
    fn default() -> Self {
        Self::LEGACY
    }
}

/// Bounded water with a flat surface and circular horizontal footprint.
#[derive(Copy, Clone, Debug)]
pub struct WaterBody {
    pub center: glam::Vec3,
    pub radius: f32,
    pub palette: WaterPalette,
}

pub const MAX_WATER_BODIES: usize = 128;

/// Recent high-water mark for one shoreline. Update with simulation time.
#[derive(Clone, Copy, Debug, Default)]
pub struct ShoreWetness {
    peak: Option<(f32, f32)>,
}

impl ShoreWetness {
    /// Return the retained water level and its wetness, from zero to one.
    pub fn sample(&mut self, level: f32, time: f32) -> (f32, f32) {
        const HOLD: f32 = 0.8;
        const DRY: f32 = 5.0;
        let (peak, last_wet) = self.peak.unwrap_or((level, time));
        let age = time - last_wet;
        if level >= peak || !(0.0..HOLD + DRY).contains(&age) {
            self.peak = Some((level, time));
            return (level, 1.0);
        }
        (peak, 1.0 - ((age - HOLD) / DRY).clamp(0.0, 1.0))
    }
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(crate) struct WaterBodyUniform {
    pub bounds: [f32; 4],
    pub optics: [[f32; 4]; 4],
    pub shore: [f32; 4],
}

impl From<WaterBody> for WaterBodyUniform {
    fn from(body: WaterBody) -> Self {
        Self {
            bounds: [body.center.x, body.center.y, body.center.z, body.radius],
            optics: body.palette.lanes(true),
            shore: [0.0, 0.0, 1.0, 1.0],
        }
    }
}

const _: () = assert!(std::mem::size_of::<WaterBodyUniform>() == 96);

/// Physical oceanographic parameters for the JONSWAP / TMA FFT spectrum.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct OceanConfig {
    /// Wind speed at 10 m height in m/s (`5.0` calm, `11.0` open ocean, `15.0` rough storm).
    pub wind_speed: f32,
    /// Wind direction in radians (`0.0` = +X, `PI/2` = +Z).
    pub wind_dir: f32,
    /// Fetch distance in km (`15.0` coastal, `120.0` open sea).
    pub fetch_km: f32,
    /// Water depth in meters (`>= 80.0` deep JONSWAP; `4.0..18.0` TMA coastal shoaling).
    pub water_depth: f32,
    /// Horizontal choppy displacement factor (`0.4..1.25`) driving Jacobian crest folding.
    pub choppiness: f32,
    /// Foam multiplier for Jacobian whitecaps and depth-buffer shoreline foam.
    pub foam_scale: f32,
    /// Chromatic RGB underwater caustic strength (`0.0..2.0`).
    pub caustic_strength: f32,
    pub palette: WaterPalette,
}

impl Default for OceanConfig {
    fn default() -> Self {
        Self::open_sea()
    }
}

impl OceanConfig {
    /// Deep-water JONSWAP ocean swells (e.g. `OPEN SEA`).
    pub fn open_sea() -> Self {
        Self {
            wind_speed: 11.5,
            wind_dir: 0.42,
            fetch_km: 140.0,
            water_depth: 120.0,
            choppiness: 1.05,
            foam_scale: 1.0,
            caustic_strength: 1.0,
            palette: WaterPalette::LEGACY,
        }
    }

    /// Shallow-water TMA coastal shoaling with steep breaking crests (e.g. `OMAHA BEACH`).
    pub fn coastal_shoaling() -> Self {
        Self {
            wind_speed: 12.8,
            wind_dir: 1.38,
            fetch_km: 48.0,
            water_depth: 7.5,
            choppiness: 1.22,
            foam_scale: 1.25,
            caustic_strength: 0.85,
            palette: WaterPalette::LEGACY,
        }
    }

    /// Gentle coastal bay waves with clear RGB caustics (e.g. `BIG CITY` beach / `GRAPHICS LAB`).
    pub fn calm_beach() -> Self {
        Self {
            wind_speed: 7.2,
            wind_dir: 0.65,
            fetch_km: 26.0,
            water_depth: 11.0,
            choppiness: 0.72,
            foam_scale: 0.90,
            caustic_strength: 1.25,
            palette: WaterPalette::LEGACY,
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct OceanComputeUniform {
    params: [f32; 4],
    patch_sizes: [f32; 4],
    extra: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct OceanRenderUniform {
    patch_sizes: [f32; 4],
    params: [f32; 4],
    optics: [[f32; 4]; 4],
}

const _: () = assert!(std::mem::size_of::<OceanRenderUniform>() == 96);

struct OceanGpu {
    rows_pipe: wgpu::ComputePipeline,
    cols_pipe: wgpu::ComputePipeline,
    compute_buf: wgpu::Buffer,
    render_buf: wgpu::Buffer,
    h0_tex: wgpu::Texture,
    rows_bg: wgpu::BindGroup,
    cols_bg: [wgpu::BindGroup; 2],
    render_bg: [wgpu::BindGroup; 2],
    bytes: u64,
}

/// Manages the 3-cascade JONSWAP/TMA GPU FFT ocean textures and pipelines.
pub struct OceanFft {
    can_compute: bool,
    pub render_bgl: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    gpu: Option<OceanGpu>,
    config: OceanConfig,
    uploaded_spectrum: Option<[f32; 4]>,
    turn: usize,
    last_time: f32,
}

impl OceanFft {
    pub fn new(device: &wgpu::Device, can_compute: bool) -> Self {
        let render_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ocean_render_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ocean_fft_sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        Self {
            can_compute,
            render_bgl,
            sampler,
            gpu: None,
            config: OceanConfig::default(),
            uploaded_spectrum: None,
            turn: 0,
            last_time: 0.0,
        }
    }

    pub fn set_config(&mut self, config: OceanConfig) {
        self.config = config;
    }

    pub fn config(&self) -> OceanConfig {
        self.config
    }

    pub fn is_active(&self) -> bool {
        self.gpu.is_some()
    }

    pub fn release(&mut self) {
        self.gpu = None;
        self.uploaded_spectrum = None;
    }

    pub fn bytes(&self) -> u64 {
        self.gpu.as_ref().map_or(0, |g| g.bytes)
    }

    /// Current render bind group (`@group(1)` for `water_fft.wgsl`).
    pub fn render_bind_group(&self) -> Option<&wgpu::BindGroup> {
        self.gpu.as_ref().map(|g| &g.render_bg[self.turn & 1])
    }

    /// Lazily initializes GPU resources and uploads H0(k) spectrum whenever `OceanConfig` changes.
    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, dir: Option<&str>, enabled: bool) {
        if !enabled || !self.can_compute {
            return;
        }
        if self.gpu.is_none() {
            let module = shaders::module(device, "ocean_fft_shader", wgsl!(in dir; "ocean_fft.wgsl"));
            let rows_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("ocean_fft_rows_bgl"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::StorageTexture { access: wgpu::StorageTextureAccess::WriteOnly, format: wgpu::TextureFormat::Rgba16Float, view_dimension: wgpu::TextureViewDimension::D2Array },
                        count: None,
                    },
                ],
            });
            let cols_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("ocean_fft_cols_bgl"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 4,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 5,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::StorageTexture { access: wgpu::StorageTextureAccess::WriteOnly, format: wgpu::TextureFormat::Rgba16Float, view_dimension: wgpu::TextureViewDimension::D2Array },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 6,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::StorageTexture { access: wgpu::StorageTextureAccess::WriteOnly, format: wgpu::TextureFormat::Rgba16Float, view_dimension: wgpu::TextureViewDimension::D2Array },
                        count: None,
                    },
                ],
            });
            let rows_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("ocean_fft_rows_layout"),
                bind_group_layouts: &[&rows_bgl],
                push_constant_ranges: &[],
            });
            let cols_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("ocean_fft_cols_layout"),
                bind_group_layouts: &[&cols_bgl],
                push_constant_ranges: &[],
            });
            let rows_pipe = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("cs_ocean_rows"),
                layout: Some(&rows_layout),
                module: &module,
                entry_point: Some("cs_ocean_rows"),
                compilation_options: Default::default(),
                cache: None,
            });
            let cols_pipe = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("cs_ocean_cols"),
                layout: Some(&cols_layout),
                module: &module,
                entry_point: Some("cs_ocean_cols"),
                compilation_options: Default::default(),
                cache: None,
            });

            let compute_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("ocean_compute_uniform"),
                size: std::mem::size_of::<OceanComputeUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let render_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("ocean_render_uniform"),
                size: std::mem::size_of::<OceanRenderUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });

            let make_tex = |label, layers: u32, format, usage| {
                device.create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: layers },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                })
            };
            let view_arr = |t: &wgpu::Texture| {
                t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() })
            };
            let rw = wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING;
            let h0_tex = make_tex("ocean_h0", CASCADES as u32, wgpu::TextureFormat::Rgba32Float, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
            let h0_view = view_arr(&h0_tex);
            let inter_tex = make_tex("ocean_inter", (CASCADES * 2) as u32, wgpu::TextureFormat::Rgba16Float, rw);
            let inter_view = view_arr(&inter_tex);
            let disp0 = make_tex("ocean_disp_0", CASCADES as u32, wgpu::TextureFormat::Rgba16Float, rw);
            let disp1 = make_tex("ocean_disp_1", CASCADES as u32, wgpu::TextureFormat::Rgba16Float, rw);
            let disp_views = [view_arr(&disp0), view_arr(&disp1)];
            let grad_tex = make_tex("ocean_grad", CASCADES as u32, wgpu::TextureFormat::Rgba16Float, rw);
            let grad_view = view_arr(&grad_tex);

            let rows_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ocean_rows_bg"),
                layout: &rows_bgl,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: compute_buf.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&h0_view) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&inter_view) },
                ],
            });
            let make_cols_bg = |prev: &wgpu::TextureView, dst: &wgpu::TextureView| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("ocean_cols_bg"),
                    layout: &cols_bgl,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: compute_buf.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&inter_view) },
                        wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(prev) },
                        wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(dst) },
                        wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(&grad_view) },
                    ],
                })
            };
            let cols_bg = [make_cols_bg(&disp_views[1], &disp_views[0]), make_cols_bg(&disp_views[0], &disp_views[1])];
            let make_render_bg = |disp: &wgpu::TextureView| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("ocean_render_bg"),
                    layout: &self.render_bgl,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: render_buf.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(disp) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&grad_view) },
                        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                    ],
                })
            };
            let render_bg = [make_render_bg(&disp_views[0]), make_render_bg(&disp_views[1])];
            let bytes = (N * N * CASCADES * 16) as u64 + (N * N * (CASCADES * 5) * 8) as u64;
            self.gpu = Some(OceanGpu {
                rows_pipe,
                cols_pipe,
                compute_buf,
                render_buf,
                h0_tex,
                rows_bg,
                cols_bg,
                render_bg,
                bytes,
            });
            self.uploaded_spectrum = None;
        }

        let c = self.config;
        let spectrum = [c.wind_speed, c.wind_dir, c.fetch_km, c.water_depth];
        if self.uploaded_spectrum != Some(spectrum) {
            if let Some(gpu) = &self.gpu {
                let h0_data = build_jonswap_tma_h0(&self.config);
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &gpu.h0_tex,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    crate::uploads::payload(crate::uploads::Kind::Texture, bytemuck::cast_slice(&h0_data)),
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some((N * 16) as u32),
                        rows_per_image: Some(N as u32),
                    },
                    wgpu::Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: CASCADES as u32 },
                );
                self.uploaded_spectrum = Some(spectrum);
            }
        }
    }

    /// Advances the 3-cascade JONSWAP/TMA FFT ocean to `elapsed_time` (zero CPU heap allocations).
    pub fn dispatch(&mut self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, elapsed_time: f32) {
        let palette = self.config.palette;
        self.dispatch_with_optics(queue, encoder, elapsed_time, palette.lanes(palette != WaterPalette::LEGACY));
    }

    pub(crate) fn dispatch_with_optics(&mut self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, elapsed_time: f32, optics: [[f32; 4]; 4]) {
        let Some(gpu) = &self.gpu else { return };
        self.turn ^= 1;
        let dt = (elapsed_time - self.last_time).clamp(0.0, 0.1);
        self.last_time = elapsed_time;
        let foam_decay = (-dt * 0.85).exp();
        let c = &self.config;
        let cu = OceanComputeUniform {
            params: [elapsed_time, c.choppiness.clamp(0.0, 1.5), c.water_depth.max(1.5), foam_decay],
            patch_sizes: [PATCH_SIZES[0], PATCH_SIZES[1], PATCH_SIZES[2], c.foam_scale.clamp(0.0, 2.0)],
            extra: [c.caustic_strength.clamp(0.0, 2.0), c.wind_speed, c.wind_dir, 1.0],
        };
        let ru = OceanRenderUniform {
            patch_sizes: [PATCH_SIZES[0], PATCH_SIZES[1], PATCH_SIZES[2], c.foam_scale.clamp(0.0, 2.0)],
            params: [c.choppiness.clamp(0.0, 1.5), c.water_depth.max(1.5), c.caustic_strength.clamp(0.0, 2.0), 1.0],
            optics,
        };
        queue.write_buffer(&gpu.compute_buf, 0, crate::uploads::payload(crate::uploads::Kind::Buffer, bytemuck::bytes_of(&cu)));
        queue.write_buffer(&gpu.render_buf, 0, crate::uploads::payload(crate::uploads::Kind::Buffer, bytemuck::bytes_of(&ru)));

        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("ocean_fft_pass"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&gpu.rows_pipe);
        pass.set_bind_group(0, &gpu.rows_bg, &[]);
        pass.dispatch_workgroups(1, N as u32, CASCADES as u32);

        pass.set_pipeline(&gpu.cols_pipe);
        pass.set_bind_group(0, &gpu.cols_bg[self.turn & 1], &[]);
        pass.dispatch_workgroups(N as u32, 1, CASCADES as u32);
    }
}

/// Deterministic Box-Muller Gaussian pair from `(x, y, cascade)`.
fn gaussian_pair(x: usize, y: usize, c: usize) -> (f32, f32) {
    let mut s = ((x as u64).wrapping_mul(73856093) ^ (y as u64).wrapping_mul(19349663) ^ (c as u64).wrapping_mul(83492791)).wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut next = || {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let u = ((s >> 40) as f32) * (1.0 / 16777216.0);
        u.clamp(1e-6, 0.999999)
    };
    let u1 = next();
    let u2 = next();
    let r = (-2.0 * u1.ln()).sqrt();
    let a = TAU * u2;
    (r * a.cos(), r * a.sin())
}

/// Evaluates the JONSWAP + TMA finite-depth directional energy spectrum `S(k)` for wavevector `(kx, kz)`.
fn jonswap_tma_spectrum(kx: f32, kz: f32, cfg: &OceanConfig) -> f32 {
    let k = (kx * kx + kz * kz).sqrt();
    if k < 1e-4 {
        return 0.0;
    }
    let u = cfg.wind_speed.max(1.5);
    let fetch = (cfg.fetch_km * 1000.0).max(500.0);
    let depth = cfg.water_depth.max(1.5);

    let kh = (k * depth).min(20.0);
    let th = kh.tanh();
    let omega = (GRAVITY * k * th).sqrt();
    if omega < 1e-4 {
        return 0.0;
    }

    // JONSWAP parameters (Hasselmann et al. 1973).
    let dim_fetch = (GRAVITY * fetch / (u * u)).max(10.0);
    let alpha = 0.076 * dim_fetch.powf(-0.22);
    let omega_p = 22.0 * (GRAVITY * GRAVITY / (u * fetch)).powf(1.0 / 3.0);
    let sigma = if omega <= omega_p { 0.07 } else { 0.09 };
    let r = (-0.5 * ((omega - omega_p) / (sigma * omega_p)).powi(2)).exp();
    let gamma = 3.3f32.powf(r);
    let jonswap = (alpha * GRAVITY * GRAVITY / omega.powi(5)) * (-1.25 * (omega_p / omega).powi(4)).exp() * gamma;

    // TMA shallow-water attenuation factor (Kitaigorodskii / Bouws et al. 1985).
    let wh = omega * (depth / GRAVITY).sqrt();
    let tma = if wh <= 1.0 {
        0.5 * wh * wh
    } else if wh < 2.0 {
        1.0 - 0.5 * (2.0 - wh).powi(2)
    } else {
        1.0
    };

    // d(omega)/d(k) Jacobian converting S(omega) -> S(k) in 2D wavevector space.
    let sech2 = 1.0 - th * th;
    let d_omega_dk = GRAVITY * (th + kh * sech2) / (2.0 * omega);

    // Directional spreading (Hasselmann cosine-2s aligned with wind heading).
    let wind = (cfg.wind_dir.cos(), cfg.wind_dir.sin());
    let cos_theta = (kx * wind.0 + kz * wind.1) / k;
    let dir_spread = if cos_theta > 0.0 {
        0.22 + 0.78 * cos_theta.powi(4)
    } else {
        0.04 * (1.0 + cos_theta).max(0.0)
    };

    // Capillary / grid Nyquist smooth cutoff.
    let small_cut = (-k * k * 0.0025).exp();
    (jonswap * tma * d_omega_dk / (k * PI) * dir_spread * small_cut).max(0.0)
}

/// Builds the 3-cascade initial complex spectrum texture `[H0(k).re, H0(k).im, H0*(-k).re, H0*(-k).im]`.
fn build_jonswap_tma_h0(cfg: &OceanConfig) -> Vec<[f32; 4]> {
    let mut out = vec![[0.0f32; 4]; N * N * CASCADES];
    let half = (N / 2) as i32;
    let cutoffs = [
        (0.005f32, 0.35f32),
        (0.32f32, 1.55f32),
        (1.45f32, 8.50f32),
    ];

    for c in 0..CASCADES {
        let l = PATCH_SIZES[c];
        let dk = TAU / l;
        let (k_min, k_max) = cutoffs[c];
        let mut h0 = vec![[0.0f32; 2]; N * N];
        for y in 0..N {
            for x in 0..N {
                let kx = (x as i32 - half) as f32 * dk;
                let kz = (y as i32 - half) as f32 * dk;
                let k = (kx * kx + kz * kz).sqrt();
                if k < k_min || k > k_max {
                    continue;
                }
                // Smooth band-split across cascades so energy never double-counts.
                let band_w = smoothstep(k_min, k_min * 1.25, k) * (1.0 - smoothstep(k_max * 0.80, k_max, k));
                let s = jonswap_tma_spectrum(kx, kz, cfg) * dk * dk * band_w;
                let amp = (0.5 * s).sqrt() * (N as f32) * 0.85;
                let (g0, g1) = gaussian_pair(x, y, c);
                h0[y * N + x] = [g0 * amp, g1 * amp];
            }
        }
        let base = c * N * N;
        for y in 0..N {
            let my = (N - y) % N;
            for x in 0..N {
                let mx = (N - x) % N;
                let p = h0[y * N + x];
                let q = h0[my * N + mx];
                // Pack H0(k) and H0*(-k).
                out[base + y * N + x] = [p[0], p[1], q[0], -q[1]];
            }
        }
    }
    out
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a).max(1e-5)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_retreating_shore_holds_then_drains_its_high_water_mark() {
        let mut shore = super::ShoreWetness::default();
        assert_eq!(shore.sample(9.0, 0.0), (9.0, 1.0));
        assert_eq!(shore.sample(10.0, 1.0), (10.0, 1.0));
        assert_eq!(shore.sample(9.0, 1.5), (10.0, 1.0));
        let (peak, wet) = shore.sample(9.0, 3.0);
        assert_eq!(peak, 10.0);
        assert!((wet - 0.76).abs() < 1e-5);
        assert_eq!(shore.sample(9.0, 7.0), (9.0, 1.0));
    }

    use super::*;

    #[test]
    fn ocean_shaders_are_valid() {
        let comp = wgsl!("ocean_fft.wgsl");
        shaders::validate(&comp).unwrap_or_else(|e| panic!("ocean_fft.wgsl: {e}"));
        let surf = wgsl!("common.wgsl", "fs_photoreal.wgsl", "water_fft.wgsl");
        shaders::validate(&surf).unwrap_or_else(|e| panic!("water_fft.wgsl: {e}"));
        assert_eq!(std::mem::size_of::<OceanComputeUniform>() % 16, 0);
        assert_eq!(std::mem::size_of::<OceanRenderUniform>() % 16, 0);
    }

    #[test]
    fn jonswap_and_tma_spectra_are_finite_and_depth_attenuated() {
        let deep = OceanConfig::open_sea();
        let shallow = OceanConfig { water_depth: 4.0, ..deep };
        let s_deep = jonswap_tma_spectrum(0.12, 0.05, &deep);
        let s_shallow = jonswap_tma_spectrum(0.12, 0.05, &shallow);
        assert!(s_deep.is_finite() && s_deep > 0.0);
        assert!(s_shallow.is_finite() && s_shallow > 0.0);
        assert!(s_shallow < s_deep, "TMA shoaling should attenuate long low-k energy in shallow water");
        let h0 = build_jonswap_tma_h0(&OceanConfig::coastal_shoaling());
        assert_eq!(h0.len(), N * N * CASCADES);
        assert!(h0.iter().all(|v| v.iter().all(|x| x.is_finite())));
    }
}
