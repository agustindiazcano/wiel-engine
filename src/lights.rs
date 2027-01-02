//! Scalable local lighting: 16x16 Stochastic Tile-Based Lighting (SRS), 64x64 LTC Area Lights,
//! and exponential-depth Froxel Volumetric Fog + Spotlights with 6-neighbor variance clipping.
//!
//! Runs via compute shaders on Vulkan/DX12/Metal/WebGPU when the advanced renderer is active;
//! plain `TOASTER`, `PHOTOREAL (CLASSIC)`, `ULTRA (CLASSIC)`, and WebGL2 fall back cleanly to
//! 1x1 dummy textures with zero per-frame GPU cost.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4Swizzles};
use wgpu::util::DeviceExt;

use crate::quality::FroxelMode;
use crate::shaders::{self, wgsl};

pub const MAX_LOCAL_POINT_LIGHTS: usize = 128;
pub const MAX_AREA_LIGHTS: usize = 24;
pub const MAX_SPOT_LIGHTS: usize = 16;
pub const TILE_SIZE: u32 = 16;
pub const LIGHT_DATA_W: u32 = 256;
pub const LIGHT_DATA_H: u32 = 3;
pub const LIGHT_DATA_TEXELS: usize = (LIGHT_DATA_W * LIGHT_DATA_H) as usize;
const LTC_SIZE: u32 = 64;

/// Rectangular or tube emissive area light shaded with Linearly Transformed Cosines (LTC).
#[derive(Copy, Clone, Debug)]
pub struct AreaLight {
    pub center: Vec3,
    /// Unit vector along the rectangle's width.
    pub right: Vec3,
    /// Unit vector along the rectangle's height.
    pub up: Vec3,
    /// Half-width and half-height in meters.
    pub half_size: [f32; 2],
    /// Linear RGB color.
    pub color: [f32; 3],
    pub intensity: f32,
    /// Influence culling radius in meters.
    pub radius: f32,
    /// Emits from both faces (e.g. hanging sign) instead of only `+cross(right, up)`.
    pub two_sided: bool,
}

/// Directional local spotlight shaded on surfaces (GGX) and injected into froxel volumetric fog.
#[derive(Copy, Clone, Debug)]
pub struct SpotLight {
    pub pos: Vec3,
    /// Unit direction the spotlight points toward.
    pub dir: Vec3,
    pub range: f32,
    /// Cosine of the inner full-brightness half-angle (e.g. `12deg.cos()`).
    pub inner_cos: f32,
    /// Cosine of the outer cutoff half-angle (e.g. `28deg.cos()`, `< inner_cos`).
    pub outer_cos: f32,
    /// Linear RGB color.
    pub color: [f32; 3],
    pub intensity: f32,
    /// Volumetric fog scattering strength (`0.0` = surface only, `1.0` = crisp cone in mist).
    pub volumetric: f32,
}

/// Matches `LocalLights` header uniform in `common.wgsl`, `lights_tile.wgsl`, and `froxel.wgsl`.
/// Packed light payloads live in the `256x3` `Rgba32Float` `light_data` texture (row 0 = up to 128
/// point lights, row 1 = up to 24 LTC area lights + 16 spotlights, row 2 = up to 8 local env probes
/// + 16 translucent smoke shadow volumes) so integrated GPUs read them through the L1 texture cache
/// without uniform-array register spills. 80 bytes.
#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct LocalLightsUniform {
    /// `[point_count, area_count, spot_count, srs_budget]`
    pub counts: [u32; 4],
    /// `[froxel_near, froxel_far, fog_density, froxel_active]`
    pub params: [f32; 4],
    /// `[tile_cols, tile_rows, froxel_w, froxel_h]`
    pub tiles: [u32; 4],
    /// `[froxel_d, has_tiles, has_area, has_spot]`
    pub grid: [u32; 4],
    /// `[env_probe_count, smoke_shadow_count, feature_flags, bits of the snow cover]`
    pub extra: [u32; 4],
}

const _: () = assert!(std::mem::size_of::<LocalLightsUniform>() == 80);

/// Matches `TileParams` in `lights_tile.wgsl`.
#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct TileParams {
    view_proj: [[f32; 4]; 4],
    inv_view_proj: [[f32; 4]; 4],
    camera_pos: [f32; 4],
    screen_size: [f32; 4],
    tiles: [u32; 4],
}

/// Matches `FroxelParams` in `froxel.wgsl`.
#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct FroxelParams {
    view_proj: [[f32; 4]; 4],
    prev_view_proj: [[f32; 4]; 4],
    light_view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    sun_dir: [f32; 4],
    sun_color: [f32; 4],
    ray: [f32; 4],
    ray_x: [f32; 4],
    ray_y: [f32; 4],
    flash_pos: [f32; 4],
    flash_dir: [f32; 4],
    dims: [u32; 4],
    fog_color: [f32; 4],
    mist_params: [f32; 4],
}

/// Camera and lighting frame inputs for froxel volumetric injection.
pub struct FroxelView {
    pub eye: Vec3,
    pub view_proj: Mat4,
    pub prev_view_proj: Mat4,
    pub light_view_proj: Mat4,
    pub sun_dir: Vec3,
    pub sun_color: [f32; 3],
    pub fog_color: [f32; 3],
    pub fog_density: f32,
    pub mist_speed: f32,
    pub mist_height: f32,
    pub wind: [f32; 2],
    pub flash_pos: [f32; 4],
    pub flash_dir: [f32; 4],
    pub time: f32,
    pub frame: u32,
    pub valid_history: bool,
    pub plain: bool,
}

/// Returns whether the adapter can run the tiled lighting, froxel, world GI, FFT ocean, and GPU particle compute passes.
pub fn compute_capable(adapter: &wgpu::Adapter) -> bool {
    let most = adapter.limits();
    cfg!(not(target_arch = "wasm32"))
        && adapter.get_info().backend != wgpu::Backend::Gl
        && adapter.get_downlevel_capabilities().flags.contains(wgpu::DownlevelFlags::COMPUTE_SHADERS)
        && most.max_storage_textures_per_shader_stage >= 2
        && most.max_storage_buffers_per_shader_stage >= 2
        && most.max_compute_workgroup_storage_size >= 4096
        && most.max_compute_invocations_per_workgroup >= 64
        && most.max_compute_workgroup_size_x >= 8
        && most.max_compute_workgroup_size_y >= 8
}

/// Merges compute and shader-stage limits needed by Phase 3A/3B passes into `limits`.
pub fn merge_limits(adapter: &wgpu::Adapter, limits: wgpu::Limits) -> wgpu::Limits {
    if !compute_capable(adapter) {
        return limits;
    }
    let most = adapter.limits();
    wgpu::Limits {
        max_sampled_textures_per_shader_stage: limits.max_sampled_textures_per_shader_stage.max(most.max_sampled_textures_per_shader_stage.min(32)),
        max_storage_textures_per_shader_stage: limits.max_storage_textures_per_shader_stage.max(most.max_storage_textures_per_shader_stage.min(4)),
        max_storage_buffers_per_shader_stage: limits.max_storage_buffers_per_shader_stage.max(most.max_storage_buffers_per_shader_stage.min(4)),
        max_storage_buffer_binding_size: limits.max_storage_buffer_binding_size.max(most.max_storage_buffer_binding_size.min(128 * 1024 * 1024)),
        max_compute_workgroup_storage_size: limits.max_compute_workgroup_storage_size.max(most.max_compute_workgroup_storage_size.min(16_384)),
        max_compute_invocations_per_workgroup: limits.max_compute_invocations_per_workgroup.max(64),
        max_compute_workgroup_size_x: limits.max_compute_workgroup_size_x.max(64),
        max_compute_workgroup_size_y: limits.max_compute_workgroup_size_y.max(64),
        max_compute_workgroup_size_z: limits.max_compute_workgroup_size_z.max(1),
        max_compute_workgroups_per_dimension: limits.max_compute_workgroups_per_dimension.max(most.max_compute_workgroups_per_dimension.min(65_535)),
        ..limits
    }
}

struct TileTarget {
    dims: (u32, u32),
    bytes: u64,
    view: wgpu::TextureView,
    bg: wgpu::BindGroup,
    depth_ptr: usize,
}

struct FroxelTarget {
    dims: (u32, u32, u32),
    bytes: u64,
    integrated_view: wgpu::TextureView,
    inject_bg: wgpu::BindGroup,
    temporal_bg: [wgpu::BindGroup; 2],
    integrate_bg: [wgpu::BindGroup; 2],
    shadow_ptr: usize,
    tile_ptr: usize,
}

struct ComputePipelines {
    tile_bgl: wgpu::BindGroupLayout,
    tile_pipe: wgpu::ComputePipeline,
    froxel_bgl: wgpu::BindGroupLayout,
    froxel_inject: wgpu::ComputePipeline,
    froxel_temporal: wgpu::ComputePipeline,
    froxel_integrate: wgpu::ComputePipeline,
}

/// Manages local point lights, LTC area lights, volumetric spotlights, the 64x64 LTC LUT,
/// 16x16 tiled light culling, and the 3D froxel volumetric fog volume.
pub struct LocalLights {
    pub buffer: wgpu::Buffer,
    data_tex: wgpu::Texture,
    pub data_view: wgpu::TextureView,
    tile_params_buf: wgpu::Buffer,
    froxel_params_buf: wgpu::Buffer,
    /// 1x1x2 zero `Rgba32Uint` dummy texture for plain modes / WebGL2.
    pub dummy_tiles: wgpu::TextureView,
    /// 1x1x2 dummy `Rgba16Float` LTC texture for plain modes before advanced init.
    pub dummy_ltc: wgpu::TextureView,
    /// 1x1x1 zero `Rgba16Float` 3D texture when froxels are off.
    pub dummy_froxel: wgpu::TextureView,
    /// Lazily generated 64x64x2 `Rgba16Float` GGX LTC LUT.
    ltc_lut: Option<wgpu::TextureView>,
    ltc_bytes: u64,
    can_compute: bool,
    pipelines: Option<ComputePipelines>,
    tiles: Option<TileTarget>,
    froxel: Option<FroxelTarget>,
    linear_sampler: wgpu::Sampler,
    shadow_sampler: wgpu::Sampler,
    froxel_turn: usize,
    froxel_history_valid: bool,
}

impl LocalLights {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, can_compute: bool) -> Self {
        let uniform = |label, size| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let dummy_tiles = device
            .create_texture_with_data(
                queue,
                &wgpu::TextureDescriptor {
                    label: Some("dummy_tile_lights"),
                    size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 2 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba32Uint,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                &[0u8; 32],
            )
            .create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        let dummy_ltc = device
            .create_texture_with_data(
                queue,
                &wgpu::TextureDescriptor {
                    label: Some("dummy_ltc_lut"),
                    size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 2 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba16Float,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                &[0u8; 16],
            )
            .create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        let dummy_froxel = device
            .create_texture_with_data(
                queue,
                &wgpu::TextureDescriptor {
                    label: Some("dummy_froxel_vol"),
                    size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D3,
                    format: wgpu::TextureFormat::Rgba16Float,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                &[0u8; 8],
            )
            .create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D3), ..Default::default() });

        let linear_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("froxel_linear_sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("froxel_shadow_sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });

        let data_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("local_light_data"),
            size: wgpu::Extent3d { width: LIGHT_DATA_W, height: LIGHT_DATA_H, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let data_view = data_tex.create_view(&wgpu::TextureViewDescriptor::default());

        Self {
            buffer: uniform("local_lights_uniform", std::mem::size_of::<LocalLightsUniform>()),
            data_tex,
            data_view,
            tile_params_buf: uniform("tile_params_uniform", std::mem::size_of::<TileParams>()),
            froxel_params_buf: uniform("froxel_params_uniform", std::mem::size_of::<FroxelParams>()),
            dummy_tiles,
            dummy_ltc,
            dummy_froxel,
            ltc_lut: None,
            ltc_bytes: 0,
            can_compute,
            pipelines: None,
            tiles: None,
            froxel: None,
            linear_sampler,
            shadow_sampler,
            froxel_turn: 0,
            froxel_history_valid: false,
        }
    }

    pub fn release(&mut self) {
        self.tiles = None;
        self.froxel = None;
        self.froxel_history_valid = false;
    }

    pub fn bytes(&self) -> u64 {
        (LIGHT_DATA_TEXELS * 16) as u64
            + self.ltc_bytes
            + self.tiles.as_ref().map_or(0, |t| t.bytes)
            + self.froxel.as_ref().map_or(0, |f| f.bytes)
    }

    /// Uploads the packed local light payload (`rows`: 1 = point lights, 2 = +area/spot, 3 = +probes/smoke).
    pub fn upload_data(&self, queue: &wgpu::Queue, data: &[[f32; 4]; LIGHT_DATA_TEXELS], rows: u32) {
        let rows = rows.clamp(1, LIGHT_DATA_H);
        let texels = (LIGHT_DATA_W * rows) as usize;
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.data_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            crate::uploads::payload(crate::uploads::Kind::Texture, bytemuck::cast_slice(&data[..texels])),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(LIGHT_DATA_W * 16),
                rows_per_image: Some(rows),
            },
            wgpu::Extent3d { width: LIGHT_DATA_W, height: rows, depth_or_array_layers: 1 },
        );
    }

    pub fn tile_view(&self) -> &wgpu::TextureView {
        self.tiles.as_ref().map_or(&self.dummy_tiles, |t| &t.view)
    }

    pub fn ltc_view(&self) -> &wgpu::TextureView {
        self.ltc_lut.as_ref().unwrap_or(&self.dummy_ltc)
    }

    pub fn froxel_view(&self) -> &wgpu::TextureView {
        self.froxel.as_ref().map_or(&self.dummy_froxel, |f| &f.integrated_view)
    }

    pub fn has_tiles(&self) -> bool {
        self.tiles.is_some()
    }

    pub fn has_froxel(&self) -> bool {
        self.froxel.is_some()
    }

    pub fn froxel_dims(&self) -> (u32, u32, u32) {
        self.froxel.as_ref().map_or((1, 1, 1), |f| f.dims)
    }

    /// Prepares LTC LUT, 16x16 tile bitmask target, and 3D froxel targets for the advanced renderer.
    /// Returns `true` if any bound texture view changed (requiring scene bind group rebuild).
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        dir: Option<&str>,
        drawn: (u32, u32),
        area_lights: bool,
        froxel_mode: FroxelMode,
        half_depth: &wgpu::TextureView,
        shadow: &wgpu::TextureView,
    ) -> bool {
        let mut changed = false;
        if area_lights && self.ltc_lut.is_none() {
            let data = generate_ltc_lut_bytes();
            let tex = device.create_texture_with_data(
                queue,
                &wgpu::TextureDescriptor {
                    label: Some("ltc_lut_64x64"),
                    size: wgpu::Extent3d { width: LTC_SIZE, height: LTC_SIZE, depth_or_array_layers: 2 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba16Float,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                &data,
            );
            self.ltc_bytes = data.len() as u64;
            self.ltc_lut = Some(tex.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            }));
            changed = true;
        }

        if !self.can_compute {
            return changed;
        }
        if self.pipelines.is_none() {
            self.pipelines = Some(build_compute_pipelines(device, dir));
        }
        let pipes = self.pipelines.as_ref().unwrap();

        let tile_dims = (drawn.0.div_ceil(TILE_SIZE).max(1), drawn.1.div_ceil(TILE_SIZE).max(1));
        let depth_ptr = half_depth as *const wgpu::TextureView as usize;
        if self.tiles.as_ref().map_or(true, |t| t.dims != tile_dims || t.depth_ptr != depth_ptr) {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("tile_lights_mask"),
                size: wgpu::Extent3d { width: tile_dims.0, height: tile_dims.1, depth_or_array_layers: 2 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba32Uint,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = tex.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            });
            let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("tile_lights_bg"),
                layout: &pipes.tile_bgl,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: self.tile_params_buf.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: self.buffer.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(half_depth) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&view) },
                    wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&self.data_view) },
                ],
            });
            self.tiles = Some(TileTarget {
                dims: tile_dims,
                bytes: tile_dims.0 as u64 * tile_dims.1 as u64 * 2 * 16,
                view,
                bg,
                depth_ptr,
            });
            changed = true;
        }

        let want_froxel = match froxel_mode {
            FroxelMode::Off => None,
            FroxelMode::Low => Some((80u32, 45u32, 32u32)),
            FroxelMode::High => Some((160u32, 90u32, 64u32)),
        };
        let shadow_ptr = shadow as *const wgpu::TextureView as usize;
        let tile_view_ref = self.tiles.as_ref().map_or(&self.dummy_tiles, |t| &t.view);
        let tile_ptr = tile_view_ref as *const wgpu::TextureView as usize;
        match want_froxel {
            None => {
                if self.froxel.take().is_some() {
                    self.froxel_history_valid = false;
                    changed = true;
                }
            }
            Some(dims) => {
                if self.froxel.as_ref().map_or(true, |f| f.dims != dims || f.shadow_ptr != shadow_ptr || f.tile_ptr != tile_ptr) {
                    let make_3d = |label| {
                        device
                            .create_texture(&wgpu::TextureDescriptor {
                                label: Some(label),
                                size: wgpu::Extent3d { width: dims.0, height: dims.1, depth_or_array_layers: dims.2 },
                                mip_level_count: 1,
                                sample_count: 1,
                                dimension: wgpu::TextureDimension::D3,
                                format: wgpu::TextureFormat::Rgba16Float,
                                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                                view_formats: &[],
                            })
                            .create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D3), ..Default::default() })
                    };
                    let raw = make_3d("froxel_raw");
                    let hist = [make_3d("froxel_hist_0"), make_3d("froxel_hist_1")];
                    let integrated = make_3d("froxel_integrated");
                    let make_bg = |label, in_a: &wgpu::TextureView, in_b: &wgpu::TextureView, out: &wgpu::TextureView| {
                        device.create_bind_group(&wgpu::BindGroupDescriptor {
                            label: Some(label),
                            layout: &pipes.froxel_bgl,
                            entries: &[
                                wgpu::BindGroupEntry { binding: 0, resource: self.froxel_params_buf.as_entire_binding() },
                                wgpu::BindGroupEntry { binding: 1, resource: self.buffer.as_entire_binding() },
                                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(shadow) },
                                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.shadow_sampler) },
                                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&self.linear_sampler) },
                                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(in_a) },
                                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(in_b) },
                                wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(out) },
                                wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::TextureView(tile_view_ref) },
                                wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::TextureView(&self.data_view) },
                            ],
                        })
                    };
                    let inject_bg = make_bg("froxel_inject_bg", &self.dummy_froxel, &self.dummy_froxel, &raw);
                    let temporal_bg = [
                        make_bg("froxel_temporal_0", &raw, &hist[1], &hist[0]),
                        make_bg("froxel_temporal_1", &raw, &hist[0], &hist[1]),
                    ];
                    let integrate_bg = [
                        make_bg("froxel_integrate_0", &hist[0], &self.dummy_froxel, &integrated),
                        make_bg("froxel_integrate_1", &hist[1], &self.dummy_froxel, &integrated),
                    ];
                    let bytes = dims.0 as u64 * dims.1 as u64 * dims.2 as u64 * 8 * 4;
                    self.froxel = Some(FroxelTarget {
                        dims,
                        bytes,
                        integrated_view: integrated,
                        inject_bg,
                        temporal_bg,
                        integrate_bg,
                        shadow_ptr,
                        tile_ptr,
                    });
                    self.froxel_history_valid = false;
                    changed = true;
                }
            }
        }
        changed
    }

    /// Dispatches 16x16 tiled light culling (point + LTC area + spotlights).
    #[allow(clippy::too_many_arguments)]
    pub fn dispatch_tiles(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view_proj: Mat4,
        camera_pos: Vec3,
        drawn: (u32, u32),
        has_depth: bool,
    ) {
        let (Some(pipes), Some(tiles)) = (&self.pipelines, &self.tiles) else { return };
        let half_w = drawn.0.div_ceil(2).max(1) as f32;
        let half_h = drawn.1.div_ceil(2).max(1) as f32;
        let params = TileParams {
            view_proj: view_proj.to_cols_array_2d(),
            inv_view_proj: view_proj.inverse().to_cols_array_2d(),
            camera_pos: [camera_pos.x, camera_pos.y, camera_pos.z, has_depth as u32 as f32],
            screen_size: [drawn.0 as f32, drawn.1 as f32, half_w, half_h],
            tiles: [tiles.dims.0, tiles.dims.1, 0, 0],
        };
        queue.write_buffer(&self.tile_params_buf, 0, crate::uploads::payload(crate::uploads::Kind::Buffer, bytemuck::bytes_of(&params)));
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("lights_tile_cull"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&pipes.tile_pipe);
        pass.set_bind_group(0, &tiles.bg, &[]);
        pass.dispatch_workgroups(tiles.dims.0, tiles.dims.1, 1);
    }

    /// Dispatches froxel volumetric fog injection, 6-neighbor variance-clipped temporal filter,
    /// and front-to-back Beer-Lambert integration.
    pub fn dispatch_froxels(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        v: &FroxelView,
        near: f32,
        far: f32,
    ) {
        let (Some(pipes), Some(frox)) = (&self.pipelines, &self.froxel) else { return };
        let inverse = v.view_proj.inverse();
        let ray = |x: f32, y: f32| {
            let p = inverse.project_point3(Vec3::new(x, y, 0.5)) - v.eye;
            p / v.view_proj.row(3).xyz().dot(p)
        };
        let (corner, right, down) = (ray(-1.0, 1.0), ray(1.0, 1.0), ray(-1.0, -1.0));
        let put = |vec: Vec3, w: f32| vec.extend(w).to_array();
        let valid = v.valid_history && self.froxel_history_valid;
        let params = FroxelParams {
            view_proj: v.view_proj.to_cols_array_2d(),
            prev_view_proj: v.prev_view_proj.to_cols_array_2d(),
            light_view_proj: v.light_view_proj.to_cols_array_2d(),
            eye: put(v.eye, v.time),
            sun_dir: put(v.sun_dir, v.fog_density),
            sun_color: [v.sun_color[0], v.sun_color[1], v.sun_color[2], valid as u32 as f32],
            ray: put(corner, near),
            ray_x: put(right - corner, far),
            ray_y: put(down - corner, (v.frame % 64) as f32),
            flash_pos: v.flash_pos,
            flash_dir: v.flash_dir,
            dims: [frox.dims.0, frox.dims.1, frox.dims.2, v.plain as u32],
            fog_color: [v.fog_color[0], v.fog_color[1], v.fog_color[2], 1.0 / v.mist_height.max(0.5)],
            mist_params: [v.mist_speed.max(0.0), v.mist_height.clamp(0.5, 40.0), v.wind[0], v.wind[1]],
        };
        queue.write_buffer(&self.froxel_params_buf, 0, crate::uploads::payload(crate::uploads::Kind::Buffer, bytemuck::bytes_of(&params)));

        let turn = self.froxel_turn & 1;
        let gx = frox.dims.0.div_ceil(8);
        let gy = frox.dims.1.div_ceil(8);
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("froxel_volumetrics"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&pipes.froxel_inject);
        pass.set_bind_group(0, &frox.inject_bg, &[]);
        pass.dispatch_workgroups(gx, gy, frox.dims.2);

        pass.set_pipeline(&pipes.froxel_temporal);
        pass.set_bind_group(0, &frox.temporal_bg[turn], &[]);
        pass.dispatch_workgroups(gx, gy, frox.dims.2);

        pass.set_pipeline(&pipes.froxel_integrate);
        pass.set_bind_group(0, &frox.integrate_bg[turn], &[]);
        pass.dispatch_workgroups(gx, gy, 1);

        self.froxel_turn ^= 1;
        self.froxel_history_valid = true;
    }
}

fn build_compute_pipelines(device: &wgpu::Device, dir: Option<&str>) -> ComputePipelines {
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::COMPUTE, ty, count: None };
    let uniform = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None };
    let tex2d_unfiltered = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: false },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    let tile_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("lights_tile_bgl"),
        entries: &[
            entry(0, uniform),
            entry(1, uniform),
            entry(2, tex2d_unfiltered),
            entry(3, wgpu::BindingType::StorageTexture { access: wgpu::StorageTextureAccess::WriteOnly, format: wgpu::TextureFormat::Rgba32Uint, view_dimension: wgpu::TextureViewDimension::D2Array }),
            entry(4, tex2d_unfiltered),
        ],
    });
    let tile_mod = shaders::module(device, "lights_tile", wgsl!(in dir; "lights_tile.wgsl"));
    let tile_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("lights_tile_layout"),
        bind_group_layouts: &[&tile_bgl],
        push_constant_ranges: &[],
    });
    let tile_pipe = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("cs_tile_cull"),
        layout: Some(&tile_layout),
        module: &tile_mod,
        entry_point: Some("cs_tile_cull"),
        compilation_options: Default::default(),
        cache: None,
    });

    let tex3d = wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D3, multisampled: false };
    let froxel_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("froxel_bgl"),
        entries: &[
            entry(0, uniform),
            entry(1, uniform),
            entry(2, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }),
            entry(3, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison)),
            entry(4, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            entry(5, tex3d),
            entry(6, tex3d),
            entry(7, wgpu::BindingType::StorageTexture { access: wgpu::StorageTextureAccess::WriteOnly, format: wgpu::TextureFormat::Rgba16Float, view_dimension: wgpu::TextureViewDimension::D3 }),
            entry(8, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Uint, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false }),
            entry(9, tex2d_unfiltered),
        ],
    });
    let froxel_mod = shaders::module(device, "froxel_volumetrics", wgsl!(in dir; "froxel.wgsl"));
    let froxel_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("froxel_layout"),
        bind_group_layouts: &[&froxel_bgl],
        push_constant_ranges: &[],
    });
    let make_frox = |name| {
        device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(name),
            layout: Some(&froxel_layout),
            module: &froxel_mod,
            entry_point: Some(name),
            compilation_options: Default::default(),
            cache: None,
        })
    };
    ComputePipelines {
        tile_bgl,
        tile_pipe,
        froxel_bgl,
        froxel_inject: make_frox("cs_froxel_inject"),
        froxel_temporal: make_frox("cs_froxel_temporal"),
        froxel_integrate: make_frox("cs_froxel_integrate"),
    }
}

/// Evaluates the inverse LTC matrix entries `(m00, m02, m20, m22)` and Karis GGX energy `(mag, fresnel)`
/// for a given perceptual `roughness` in `[0.04, 1.0]` and view elevation `cos_theta` in `[0.001, 1.0]`.
pub(crate) fn ltc_sample(roughness: f32, cos_theta: f32) -> ([f32; 4], [f32; 4]) {
    let r = roughness.clamp(0.04, 1.0);
    let alpha = (r * r).clamp(0.008, 1.0);
    let ct = cos_theta.clamp(0.001, 1.0);
    let st = (1.0 - ct * ct).max(0.0).sqrt();

    // GGX dominant specular direction in tangent frame (T1 along V projected, N = +Z).
    // Reflection of V = (st, 0, ct) across N = (0, 0, 1) is R = (-st, 0, ct).
    let smoothness = 1.0 - alpha;
    let dom_t = smoothness * (smoothness.sqrt() + alpha);
    let rx = -st * dom_t;
    let rz = ct * dom_t + (1.0 - dom_t);
    let r_len = (rx * rx + rz * rz).sqrt().max(1e-6);
    let sx = -rx / r_len; // >= 0
    let cz = rz / r_len;  // >= 0

    // Anisotropic grazing stretch of the GGX lobe in the incidence plane.
    let wv = alpha.clamp(0.035, 1.0);
    let wu = (alpha * (1.0 + 0.35 * st * (1.0 - alpha))).clamp(0.035, 1.0);

    // Exact inverse of M = [u*wu, v*wv, d] scaled by wv so m11 == 1 and all entries stay in [-1, 1].
    let m00 = cz * (wv / wu);
    let m02 = sx * (wv / wu);
    let m20 = -sx * wv;
    let m22 = cz * wv;

    // Karis analytic split-sum GGX BRDF integral for energy-conserving magnitude & Fresnel term.
    let c0 = [-1.0f32, -0.0275, -0.572, 0.022];
    let c1 = [1.0f32, 0.0425, 1.04, -0.04];
    let r4 = [r * c0[0] + c1[0], r * c0[1] + c1[1], r * c0[2] + c1[2], r * c0[3] + c1[3]];
    let a004 = (r4[0] * r4[0]).min((-9.28 * ct).exp2()) * r4[0] + r4[1];
    let scale = (-1.04 * a004 + r4[2]).clamp(0.0, 1.0);
    let bias = (1.04 * a004 + r4[3]).clamp(0.0, 1.0);
    // In Heitz LTC: F = F0 * mag + (1 - F0) * fresnel == F0 * (mag - fresnel) + fresnel == F0 * scale + bias.
    let mag = (scale + bias).clamp(0.0, 1.0);
    let fresnel = bias;

    ([m00, m02, m20, m22], [mag, fresnel, 0.0, 1.0])
}

/// Generates the 2-layer 64x64 `Rgba16Float` LTC LUT bytes (layer 0 = inverse matrix, layer 1 = GGX norm/Fresnel).
fn generate_ltc_lut_bytes() -> Vec<u8> {
    let n = LTC_SIZE as usize;
    let mut out = vec![0u8; n * n * 2 * 8];
    let layer_stride = n * n * 8;
    for y in 0..n {
        let roughness = (y as f32 + 0.5) / n as f32;
        for x in 0..n {
            // U = sqrt(1 - cos_theta), matching Heitz et al. 2016 LUT parameterization.
            let u = (x as f32 + 0.5) / n as f32;
            let cos_theta = (1.0 - u * u).clamp(0.001, 1.0);
            let (m, nf) = ltc_sample(roughness, cos_theta);
            let off0 = (y * n + x) * 8;
            let off1 = layer_stride + off0;
            for (k, &v) in m.iter().enumerate() {
                out[off0 + k * 2..off0 + k * 2 + 2].copy_from_slice(&f32_to_f16(v).to_le_bytes());
            }
            for (k, &v) in nf.iter().enumerate() {
                out[off1 + k * 2..off1 + k * 2 + 2].copy_from_slice(&f32_to_f16(v).to_le_bytes());
            }
        }
    }
    out
}

#[inline]
fn f32_to_f16(v: f32) -> u16 {
    let bits = v.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let abs = bits & 0x7fff_ffff;
    let half = if abs > 0x7f80_0000 {
        0x7e00
    } else if abs >= 0x4780_0000 {
        0x7c00
    } else if abs < 0x3880_0000 {
        (f32::from_bits(abs) * 16_777_216.0).round_ties_even() as u16
    } else {
        ((abs - 0x3800_0000 + 0x0fff + ((abs >> 13) & 1)) >> 13) as u16
    };
    sign | half
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compute_shaders_are_valid() {
        shaders::validate(&wgsl!("lights_tile.wgsl")).unwrap_or_else(|e| panic!("{e}"));
        shaders::validate(&wgsl!("froxel.wgsl")).unwrap_or_else(|e| panic!("{e}"));
    }

    #[test]
    fn ltc_lut_is_identity_at_diffuse_and_bounded_everywhere() {
        let (m_diff, nf_diff) = ltc_sample(1.0, 1.0);
        assert!((m_diff[0] - 1.0).abs() < 1e-4 && m_diff[1].abs() < 1e-4 && m_diff[2].abs() < 1e-4 && (m_diff[3] - 1.0).abs() < 1e-4);
        assert!(nf_diff[0] > 0.3 && nf_diff[0] <= 1.0);
        let (_, nf_spec) = ltc_sample(0.05, 1.0);
        assert!(nf_spec[0] > 0.9 && nf_spec[0] <= 1.0);

        for iy in 0..64 {
            let r = (iy as f32 + 0.5) / 64.0;
            for ix in 0..64 {
                let u = (ix as f32 + 0.5) / 64.0;
                let ct = (1.0 - u * u).clamp(0.001, 1.0);
                let (m, nf) = ltc_sample(r, ct);
                for v in m.into_iter().chain(nf) {
                    assert!(v.is_finite() && v >= -1.01 && v <= 1.01, "r={r} ct={ct} v={v}");
                }
            }
        }
        assert_eq!(generate_ltc_lut_bytes().len(), 64 * 64 * 2 * 8);
    }
}
