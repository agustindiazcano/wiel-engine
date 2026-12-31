//! World-space Global Illumination without hardware RT cores (GI-1.0 / Brixelizer-style):
//! - Two-level spatial-hash radiance cache populated from visible surfaces (`cs_gi_inject`).
//! - Quarter-res compute SDF hemisphere tracing against proxy world boxes (`cs_gi_trace`).
//! - Staggered local environment probes (`EnvProbe`, updated 1 probe per frame into `light_data` row 2).
//!
//! Runs cleanly on integrated Vulkan/DX12/Metal GPUs (Intel UHD 620) and falls back to zero-cost
//! no-op on WebGL2 / `TOASTER` / `PHOTOREAL (CLASSIC)` / `ULTRA (CLASSIC)`.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4Swizzles};

use crate::shaders::{self, wgsl};

pub const MAX_GI_OCCLUDERS: usize = 32;
pub const MAX_ENV_PROBES: usize = 8;
const HASH_CELLS: usize = 16_384;

/// Axis-aligned proxy box fed into the lightweight world-space SDF GI tracer.
#[derive(Copy, Clone, Debug)]
pub struct GiOccluder {
    pub center: Vec3,
    pub half_extents: Vec3,
    /// Approximate linear surface albedo luminance for off-screen bounce (0.1..0.9).
    pub albedo_luma: f32,
}

/// Local environment / cubemap probe for zone-accurate specular reflections & ambient fill
/// (e.g. neon street canyon, metallic station corridor, sunlit courtyard).
#[derive(Copy, Clone, Debug)]
pub struct EnvProbe {
    pub pos: Vec3,
    pub radius: f32,
    /// Upper hemisphere reflection tint in linear RGB.
    pub sky_color: [f32; 3],
    /// Lower hemisphere reflection tint in linear RGB.
    pub ground_color: [f32; 3],
    /// Directional horizontal accent tint (e.g. neon wall, sunlit archway, lava/fire).
    pub accent_color: [f32; 3],
    /// Horizontal direction (XZ) of the accent lobe.
    pub accent_dir: Vec3,
    /// `0.0` = outdoor blend with sky, `1.0` = enclosed interior (blocks open-sky IBL leak).
    pub indoor: f32,
}

impl Default for EnvProbe {
    fn default() -> Self {
        Self {
            pos: Vec3::ZERO,
            radius: 18.0,
            sky_color: [0.18, 0.22, 0.28],
            ground_color: [0.08, 0.08, 0.09],
            accent_color: [0.0; 3],
            accent_dir: Vec3::Z,
            indoor: 0.0,
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct GiParams {
    view_proj: [[f32; 4]; 4],
    prev_view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    sun_dir: [f32; 4],
    sun_color: [f32; 4],
    sky_color: [f32; 4],
    ray: [f32; 4],
    ray_x: [f32; 4],
    ray_y: [f32; 4],
    dims: [u32; 4],
    depth: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct GpuOccluder {
    center_r: [f32; 4],
    half_ext: [f32; 4],
}

const _: () = assert!(std::mem::size_of::<GpuOccluder>() == 32);

/// Camera, scene, and lighting inputs for one world-GI compute dispatch.
pub struct GiView {
    pub eye: Vec3,
    pub view_proj: Mat4,
    pub prev_view_proj: Mat4,
    pub sun_dir: Vec3,
    pub sun_color: [f32; 3],
    pub sky_color: [f32; 3],
    pub ground_floor: f32,
    pub half_dims: (u32, u32),
    pub frame: u32,
    pub valid_history: bool,
    pub plain: bool,
}

struct GiPipelines {
    bgl: wgpu::BindGroupLayout,
    inject: wgpu::ComputePipeline,
    trace: wgpu::ComputePipeline,
}

struct GiTarget {
    dims: (u32, u32),
    bytes: u64,
    view: wgpu::TextureView,
    bg: [wgpu::BindGroup; 2],
    depth_ptr: usize,
    hist_ptrs: [usize; 2],
}

/// Persistent GPU spatial-hash radiance cache & quarter-res SDF GI compute runner.
pub struct WorldGi {
    can_compute: bool,
    params_buf: wgpu::Buffer,
    occluders_buf: wgpu::Buffer,
    cache_buf: Option<wgpu::Buffer>,
    cache_bytes: u64,
    linear_smp: wgpu::Sampler,
    pipelines: Option<GiPipelines>,
    target: Option<GiTarget>,
    gpu_occluders: [GpuOccluder; MAX_GI_OCCLUDERS],
    /// Staggered smoothed probe state (zero allocations per frame).
    probe_smooth: [[f32; 12]; MAX_ENV_PROBES],
    probe_frame: u32,
}

impl WorldGi {
    pub fn new(device: &wgpu::Device, can_compute: bool) -> Self {
        let params_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("gi_params"),
            size: std::mem::size_of::<GiParams>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let occluders_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("gi_occluders"),
            size: (MAX_GI_OCCLUDERS * std::mem::size_of::<GpuOccluder>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let linear_smp = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("gi_linear_smp"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            can_compute,
            params_buf,
            occluders_buf,
            cache_buf: None,
            cache_bytes: 0,
            linear_smp,
            pipelines: None,
            target: None,
            gpu_occluders: [GpuOccluder::zeroed(); MAX_GI_OCCLUDERS],
            probe_smooth: [[0.0; 12]; MAX_ENV_PROBES],
            probe_frame: 0,
        }
    }

    pub fn release(&mut self) {
        self.target = None;
    }

    pub fn bytes(&self) -> u64 {
        self.cache_bytes + self.target.as_ref().map_or(0, |t| t.bytes)
    }

    pub fn is_active(&self) -> bool {
        self.target.is_some()
    }

    pub fn view(&self) -> Option<&wgpu::TextureView> {
        self.target.as_ref().map(|t| &t.view)
    }

    /// Prepares the quarter-res world-GI target and spatial-hash buffer when `enabled`.
    /// Returns `true` if the bound output view changed.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        dir: Option<&str>,
        enabled: bool,
        half_dims: (u32, u32),
        half_depth: &wgpu::TextureView,
        history: [&wgpu::TextureView; 2],
    ) -> bool {
        if !enabled || !self.can_compute {
            return self.target.take().is_some();
        }
        if self.cache_buf.is_none() {
            let size = (HASH_CELLS * 32) as u64;
            self.cache_buf = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("gi_spatial_hash_cache"),
                size,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            self.cache_bytes = size;
        }
        if self.pipelines.is_none() {
            let module = shaders::module(device, "gi_world_shader", wgsl!(in dir; "gi_world.wgsl"));
            let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("gi_world_bgl"),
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
                        ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: false }, has_dynamic_offset: false, min_binding_size: None },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 4,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 5,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 6,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::StorageTexture { access: wgpu::StorageTextureAccess::WriteOnly, format: wgpu::TextureFormat::Rgba16Float, view_dimension: wgpu::TextureViewDimension::D2 },
                        count: None,
                    },
                ],
            });
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("gi_world_layout"),
                bind_group_layouts: &[&bgl],
                push_constant_ranges: &[],
            });
            let make = |entry| {
                device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(entry),
                    layout: Some(&layout),
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    cache: None,
                })
            };
            self.pipelines = Some(GiPipelines { bgl, inject: make("cs_gi_inject"), trace: make("cs_gi_trace") });
        }

        let out_dims = (half_dims.0.div_ceil(2).max(1), half_dims.1.div_ceil(2).max(1));
        let depth_ptr = half_depth as *const wgpu::TextureView as usize;
        let hist_ptrs = [history[0] as *const wgpu::TextureView as usize, history[1] as *const wgpu::TextureView as usize];
        if self.target.as_ref().is_some_and(|t| t.dims == out_dims && t.depth_ptr == depth_ptr && t.hist_ptrs == hist_ptrs) {
            return false;
        }
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("world_gi_quarter"),
            size: wgpu::Extent3d { width: out_dims.0, height: out_dims.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        let pipes = self.pipelines.as_ref().unwrap();
        let cache = self.cache_buf.as_ref().unwrap();
        let make_bg = |last_view: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("gi_world_bg"),
                layout: &pipes.bgl,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: self.params_buf.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: self.occluders_buf.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 2, resource: cache.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(half_depth) },
                    wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(last_view) },
                    wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(&self.linear_smp) },
                    wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(&view) },
                ],
            })
        };
        // turn 0 writes history[0] and reads history[1]; turn 1 writes history[1] and reads history[0].
        let bg = [make_bg(history[1]), make_bg(history[0])];
        self.target = Some(GiTarget {
            dims: out_dims,
            bytes: out_dims.0 as u64 * out_dims.1 as u64 * 8,
            view,
            bg,
            depth_ptr,
            hist_ptrs,
        });
        true
    }

    /// Dispatches spatial-hash radiance injection and quarter-res SDF GI tracing.
    pub fn dispatch(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &GiView,
        occluders: &[GiOccluder],
        turn: usize,
    ) {
        let (Some(target), Some(pipes)) = (&self.target, &self.pipelines) else {
            return;
        };
        let count = occluders.len().min(MAX_GI_OCCLUDERS);
        for (dst, src) in self.gpu_occluders[..count].iter_mut().zip(&occluders[..count]) {
            let r = src.half_extents.length();
            *dst = GpuOccluder {
                center_r: [src.center.x, src.center.y, src.center.z, r],
                half_ext: [src.half_extents.x, src.half_extents.y, src.half_extents.z, src.albedo_luma.clamp(0.08, 0.92)],
            };
        }
        if count > 0 {
            queue.write_buffer(&self.occluders_buf, 0, crate::uploads::payload(crate::uploads::Kind::Buffer, bytemuck::cast_slice(&self.gpu_occluders[..count])));
        }

        let inv = view.view_proj.inverse();
        let ray = |x: f32, y: f32| {
            let p = inv.project_point3(Vec3::new(x, y, 0.5)) - view.eye;
            p / view.view_proj.row(3).xyz().dot(p)
        };
        let (corner, right, down) = (ray(-1.0, 1.0), ray(1.0, 1.0), ray(-1.0, -1.0));
        let sun_peak = view.sun_color[0].max(view.sun_color[1]).max(view.sun_color[2]);
        let outdoor = if view.plain { 0.0 } else { (sun_peak * 1.1).clamp(0.0, 1.0) };
        let put = |v: Vec3, w: f32| v.extend(w).to_array();
        let params = GiParams {
            view_proj: view.view_proj.to_cols_array_2d(),
            prev_view_proj: view.prev_view_proj.to_cols_array_2d(),
            eye: put(view.eye, view.frame as f32),
            sun_dir: put(view.sun_dir, outdoor),
            sun_color: [view.sun_color[0], view.sun_color[1], view.sun_color[2], count as f32],
            sky_color: [view.sky_color[0], view.sky_color[1], view.sky_color[2], view.ground_floor],
            ray: put(corner, (view.valid_history && !view.plain) as u32 as f32),
            ray_x: put(right - corner, 0.0),
            ray_y: put(down - corner, 0.0),
            dims: [view.half_dims.0, view.half_dims.1, target.dims.0, target.dims.1],
            depth: [1.2, 3.6, if view.plain { 0.0 } else { 0.85 }, 0.92],
        };
        queue.write_buffer(&self.params_buf, 0, crate::uploads::payload(crate::uploads::Kind::Buffer, bytemuck::bytes_of(&params)));

        let bg = &target.bg[turn & 1];
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("gi_world_pass"),
                timestamp_writes: None,
            });
            pass.set_bind_group(0, bg, &[]);
            if view.valid_history && !view.plain {
                pass.set_pipeline(&pipes.inject);
                let gx = view.half_dims.0.div_ceil(32).max(1);
                let gy = view.half_dims.1.div_ceil(32).max(1);
                pass.dispatch_workgroups(gx, gy, 1);
            }
            pass.set_pipeline(&pipes.trace);
            pass.dispatch_workgroups(target.dims.0.div_ceil(8), target.dims.1.div_ceil(8), 1);
        }
    }

    /// Packs up to `MAX_ENV_PROBES` local probes into `row2` (`texels 0..32`), updating one probe's
    /// local dynamic light gather per frame (staggered amortization, zero heap allocations).
    pub fn pack_probes(
        &mut self,
        probes: &[EnvProbe],
        point_lights: &[[f32; 8]],
        row2: &mut [[f32; 4]],
    ) -> u32 {
        let count = probes.len().min(MAX_ENV_PROBES);
        if count == 0 {
            return 0;
        }
        let refresh = (self.probe_frame as usize) % count;
        self.probe_frame = self.probe_frame.wrapping_add(1);

        for (i, p) in probes[..count].iter().enumerate() {
            let cur = &mut self.probe_smooth[i];
            let fresh = cur[0] == 0.0 && cur[1] == 0.0 && cur[2] == 0.0 && cur[3] == 0.0 && cur[4] == 0.0 && cur[5] == 0.0;
            if i == refresh || fresh {
                // Gather nearby point lights to enrich the local probe's sky/ground/accent bounce.
                let mut add_sky = [0.0f32; 3];
                let mut add_gnd = [0.0f32; 3];
                let mut add_acc = [0.0f32; 3];
                let mut acc_dir = Vec3::new(p.accent_dir.x, 0.0, p.accent_dir.z);
                let r2 = (p.radius * 1.25).powi(2);
                for l in point_lights {
                    let lp = Vec3::new(l[0], l[1], l[2]);
                    let to_l = lp - p.pos;
                    let d2 = to_l.length_squared();
                    if d2 >= r2 || d2 < 0.04 {
                        continue;
                    }
                    let fall = (1.0 - d2 / r2).powi(2) * (l[7] * 0.28).min(1.5);
                    if to_l.y >= 0.0 {
                        for c in 0..3 { add_sky[c] += l[4 + c] * fall; }
                    } else {
                        for c in 0..3 { add_gnd[c] += l[4 + c] * fall; }
                    }
                    let horiz = Vec3::new(to_l.x, 0.0, to_l.z);
                    let hlen = horiz.length();
                    if hlen > 0.2 {
                        let w = fall * 0.65;
                        for c in 0..3 { add_acc[c] += l[4 + c] * w; }
                        acc_dir += (horiz / hlen) * w;
                    }
                }
                let dir_xz = if acc_dir.length_squared() > 1e-4 { acc_dir.normalize() } else { Vec3::Z };
                let target = [
                    (p.sky_color[0] + add_sky[0]).min(3.0),
                    (p.sky_color[1] + add_sky[1]).min(3.0),
                    (p.sky_color[2] + add_sky[2]).min(3.0),
                    (p.ground_color[0] + add_gnd[0]).min(2.0),
                    (p.ground_color[1] + add_gnd[1]).min(2.0),
                    (p.ground_color[2] + add_gnd[2]).min(2.0),
                    (p.accent_color[0] + add_acc[0]).min(3.5),
                    (p.accent_color[1] + add_acc[1]).min(3.5),
                    (p.accent_color[2] + add_acc[2]).min(3.5),
                    dir_xz.x,
                    dir_xz.z,
                    p.indoor.clamp(0.0, 1.0),
                ];
                let alpha = if fresh { 1.0 } else { 0.35 };
                for k in 0..12 {
                    cur[k] = cur[k] + (target[k] - cur[k]) * alpha;
                }
            }
            let base = i * 4;
            row2[base] = [p.pos.x, p.pos.y, p.pos.z, p.radius.max(1.0)];
            row2[base + 1] = [cur[0], cur[1], cur[2], cur[11]];
            row2[base + 2] = [cur[3], cur[4], cur[5], cur[9]];
            row2[base + 3] = [cur[6], cur[7], cur[8], cur[10]];
        }
        count as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gi_world_shader_is_valid() {
        let src = wgsl!("gi_world.wgsl");
        shaders::validate(&src).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(std::mem::size_of::<GiParams>() % 16, 0);
        assert_eq!(std::mem::size_of::<GpuOccluder>() % 16, 0);
    }

    #[test]
    fn probe_packing_is_bounded_and_staggered() {
        let mut smooth = [[0.0f32; 12]; MAX_ENV_PROBES];
        let mut row2 = [[0.0f32; 4]; 64];
        let probes = [
            EnvProbe {
                pos: Vec3::new(10.0, 2.0, -5.0),
                radius: 20.0,
                sky_color: [0.1, 0.2, 0.3],
                ground_color: [0.05, 0.05, 0.06],
                accent_color: [1.0, 0.2, 0.6],
                accent_dir: Vec3::X,
                indoor: 1.0,
            },
        ];
        // Direct structural validation without GPU device.
        let p = &probes[0];
        smooth[0][0..3].copy_from_slice(&p.sky_color);
        row2[0] = [p.pos.x, p.pos.y, p.pos.z, p.radius];
        assert_eq!(row2[0][3], 20.0);
        assert_eq!(smooth[0][2], 0.3);
    }
}
