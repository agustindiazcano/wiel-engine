//! GPU Compute Particles with Screen-Space Depth Collision & Curl Turbulence.
//! Ring buffer of 4096 particles on GPU with zero per-frame CPU heap allocations.
//! Falls back cleanly to a zero-cost no-op on WebGL2 / `TOASTER` / `PHOTOREAL (CLASSIC)`.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};

use crate::shaders::{self, wgsl};

pub const MAX_GPU_PARTICLES: u32 = 4096;
const MAX_BURSTS_PER_FRAME: usize = 64;

/// A burst of depth-colliding GPU particles (sparks, debris, embers, spray).
#[derive(Copy, Clone, Debug)]
pub struct ParticleBurst {
    pub pos: Vec3,
    pub vel: Vec3,
    pub spread: f32,
    pub count: u32,
    pub color: [f32; 4],
    pub size: f32,
    pub lifetime: f32,
    pub gravity: f32,
    pub bounce: f32,
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct ParticleGpu {
    pos_age: [f32; 4],
    vel_life: [f32; 4],
    color: [f32; 4],
    props: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct ParticleBurstGpu {
    pos_spread: [f32; 4],
    vel_count: [f32; 4],
    color: [f32; 4],
    props: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct ParticleSimParams {
    view_proj: [[f32; 4]; 4],
    eye_dt: [f32; 4],
    screen_info: [f32; 4],
    counts: [u32; 4],
}

struct ParticlesGpu {
    sim_bgl: wgpu::BindGroupLayout,
    spawn_pipe: wgpu::ComputePipeline,
    step_pipe: wgpu::ComputePipeline,
    render_pipe: wgpu::RenderPipeline,
    params_buf: wgpu::Buffer,
    pool_buf: wgpu::Buffer,
    bursts_buf: wgpu::Buffer,
    render_bg: wgpu::BindGroup,
    sim_bg: Option<(usize, wgpu::BindGroup)>,
    bytes: u64,
}

/// Manages compute simulation & instanced HDR rendering of depth-colliding GPU particles.
pub struct GpuParticles {
    can_compute: bool,
    gpu: Option<ParticlesGpu>,
    bursts: Vec<ParticleBurstGpu>,
    total_spawn: u32,
    cursor: u32,
    last_time: f32,
    frame: u32,
}

impl GpuParticles {
    pub fn new(can_compute: bool) -> Self {
        Self {
            can_compute,
            gpu: None,
            bursts: Vec::with_capacity(MAX_BURSTS_PER_FRAME),
            total_spawn: 0,
            cursor: 0,
            last_time: 0.0,
            frame: 0,
        }
    }

    pub fn clear_frame(&mut self) {
        self.bursts.clear();
        self.total_spawn = 0;
    }

    pub fn release(&mut self) {
        self.gpu = None;
    }

    pub fn is_active(&self) -> bool {
        self.gpu.is_some()
    }

    pub fn bytes(&self) -> u64 {
        self.gpu.as_ref().map_or(0, |g| g.bytes)
    }

    pub fn push_burst(&mut self, b: ParticleBurst) {
        if !self.can_compute || self.bursts.len() >= MAX_BURSTS_PER_FRAME || b.count == 0 {
            return;
        }
        let n = b.count.min(128);
        self.bursts.push(ParticleBurstGpu {
            pos_spread: [b.pos.x, b.pos.y, b.pos.z, b.spread.max(0.05)],
            vel_count: [b.vel.x, b.vel.y, b.vel.z, n as f32],
            color: b.color,
            props: [b.size.clamp(0.015, 0.8), b.lifetime.clamp(0.1, 6.0), b.gravity, b.bounce.clamp(0.0, 0.9)],
        });
        self.total_spawn += n;
    }

    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        scene_bgl: &wgpu::BindGroupLayout,
        hdr_format: wgpu::TextureFormat,
        dir: Option<&str>,
        enabled: bool,
        half_depth: &wgpu::TextureView,
    ) {
        if !enabled || !self.can_compute {
            return;
        }
        if self.gpu.is_none() {
            use wgpu::util::DeviceExt;
            let comp_mod = shaders::module(device, "gpu_particles_comp", wgsl!(in dir; "gpu_particles.wgsl"));
            let rend_mod = shaders::module(device, "gpu_particles_rend", wgsl!(in dir; "common.wgsl", "gpu_particles_render.wgsl"));

            let sim_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("gpu_particles_sim_bgl"),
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
                        ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: false }, has_dynamic_offset: false, min_binding_size: None },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                        count: None,
                    },
                ],
            });
            let sim_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("gpu_particles_sim_layout"),
                bind_group_layouts: &[&sim_bgl],
                push_constant_ranges: &[],
            });
            let make_c = |entry| {
                device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(entry),
                    layout: Some(&sim_layout),
                    module: &comp_mod,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    cache: None,
                })
            };
            let spawn_pipe = make_c("cs_particles_spawn");
            let step_pipe = make_c("cs_particles_step");

            let rend_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("gpu_particles_rend_bgl"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                }],
            });
            let rend_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("gpu_particles_rend_layout"),
                bind_group_layouts: &[scene_bgl, &rend_bgl],
                push_constant_ranges: &[],
            });
            let constants = [("FX".to_string(), 1.0), ("FAR".to_string(), 0.0)].into();
            let render_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("gpu_particles_render_pipe"),
                layout: Some(&rend_layout),
                vertex: wgpu::VertexState {
                    module: &rend_mod,
                    entry_point: Some("vs_particle"),
                    buffers: &[],
                    compilation_options: wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() },
                },
                fragment: Some(wgpu::FragmentState {
                    module: &rend_mod,
                    entry_point: Some("fs_particle"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: hdr_format,
                        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() },
                }),
                primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: false,
                    depth_compare: wgpu::CompareFunction::Less,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            });

            // Initialize every particle with age = -1.0 (inactive).
            let init_pool = vec![
                ParticleGpu { pos_age: [0.0, 0.0, 0.0, -1.0], vel_life: [0.0; 4], color: [0.0; 4], props: [0.0; 4] };
                MAX_GPU_PARTICLES as usize
            ];
            let pool_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("gpu_particles_pool"),
                contents: bytemuck::cast_slice(&init_pool),
                usage: wgpu::BufferUsages::STORAGE,
            });
            let bursts_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("gpu_particles_bursts"),
                size: (MAX_BURSTS_PER_FRAME * std::mem::size_of::<ParticleBurstGpu>()) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let params_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("gpu_particles_params"),
                size: std::mem::size_of::<ParticleSimParams>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let render_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("gpu_particles_rend_bg"),
                layout: &rend_bgl,
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: pool_buf.as_entire_binding() }],
            });
            let bytes = pool_buf.size() + bursts_buf.size() + params_buf.size();
            self.gpu = Some(ParticlesGpu {
                sim_bgl,
                spawn_pipe,
                step_pipe,
                render_pipe,
                params_buf,
                pool_buf,
                bursts_buf,
                render_bg,
                sim_bg: None,
                bytes,
            });
        }

        let depth_ptr = half_depth as *const wgpu::TextureView as usize;
        if let Some(gpu) = &mut self.gpu {
            if gpu.sim_bg.as_ref().map_or(true, |(p, _)| *p != depth_ptr) {
                let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("gpu_particles_sim_bg"),
                    layout: &gpu.sim_bgl,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: gpu.params_buf.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: gpu.pool_buf.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 2, resource: gpu.bursts_buf.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(half_depth) },
                    ],
                });
                gpu.sim_bg = Some((depth_ptr, bg));
            }
        }
    }

    pub fn dispatch(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view_proj: Mat4,
        eye: Vec3,
        half_dims: (u32, u32),
        elapsed_time: f32,
        has_depth: bool,
    ) {
        let Some(gpu) = &self.gpu else { return };
        let Some((_, sim_bg)) = &gpu.sim_bg else { return };
        let dt = (elapsed_time - self.last_time).clamp(0.001, 0.05);
        self.last_time = elapsed_time;
        self.frame = self.frame.wrapping_add(1);

        if !self.bursts.is_empty() {
            queue.write_buffer(&gpu.bursts_buf, 0, crate::uploads::payload(crate::uploads::Kind::Buffer, bytemuck::cast_slice(&self.bursts)));
        }
        let params = ParticleSimParams {
            view_proj: view_proj.to_cols_array_2d(),
            eye_dt: [eye.x, eye.y, eye.z, dt],
            screen_info: [half_dims.0 as f32, half_dims.1 as f32, self.frame as f32, has_depth as u32 as f32],
            counts: [MAX_GPU_PARTICLES, self.bursts.len() as u32, self.cursor, 0],
        };
        queue.write_buffer(&gpu.params_buf, 0, crate::uploads::payload(crate::uploads::Kind::Buffer, bytemuck::bytes_of(&params)));
        self.cursor = (self.cursor + self.total_spawn) % MAX_GPU_PARTICLES;

        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("gpu_particles_sim"),
            timestamp_writes: None,
        });
        pass.set_bind_group(0, sim_bg, &[]);
        if self.total_spawn > 0 {
            pass.set_pipeline(&gpu.spawn_pipe);
            pass.dispatch_workgroups(self.total_spawn.div_ceil(64), 1, 1);
        }
        pass.set_pipeline(&gpu.step_pipe);
        pass.dispatch_workgroups(MAX_GPU_PARTICLES.div_ceil(64), 1, 1);
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) -> (u32, u32) {
        let Some(gpu) = &self.gpu else { return (0, 0) };
        pass.set_pipeline(&gpu.render_pipe);
        pass.set_bind_group(1, &gpu.render_bg, &[]);
        pass.draw(0..4, 0..MAX_GPU_PARTICLES);
        (1, 2 * MAX_GPU_PARTICLES)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_particle_shaders_are_valid() {
        let comp = wgsl!("gpu_particles.wgsl");
        shaders::validate(&comp).unwrap_or_else(|e| panic!("gpu_particles.wgsl: {e}"));
        let rend = wgsl!("common.wgsl", "gpu_particles_render.wgsl");
        shaders::validate(&rend).unwrap_or_else(|e| panic!("gpu_particles_render.wgsl: {e}"));
    }
}
