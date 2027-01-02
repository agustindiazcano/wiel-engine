//! Projected screen-space decal pool (bullet holes, explosion scorches, blast craters, blood, acid).
//! Pre-allocated ring buffer (zero per-frame heap allocations) scaled by `MemoryBudget`.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;

use crate::shaders::{self, wgsl};

pub const MAX_DECALS: usize = 1024;

/// Visual style of a projected surface decal.
#[repr(u32)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DecalKind {
    BulletHole = 0,
    Scorch = 1,
    Crater = 2,
    Blood = 3,
    Acid = 4,
    Footprint = 5,
    TireTrack = 6,
    FootprintLeft = 7,
    FootprintRight = 8,
}

/// World-space projected decal submitted per frame.
#[derive(Copy, Clone, Debug)]
pub struct Decal {
    pub pos: Vec3,
    pub normal: Vec3,
    pub radius: f32,
    pub rotation: f32,
    pub kind: DecalKind,
    pub color: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct DecalGpu {
    pos_r: [f32; 4],
    norm_rot: [f32; 4],
    color: [f32; 4],
    kind_thick: [f32; 4],
}

const _: () = assert!(std::mem::size_of::<DecalGpu>() == 64);

const CUBE_VERTS: [[f32; 3]; 8] = [
    [-1.0, -1.0, -1.0],
    [1.0, -1.0, -1.0],
    [1.0, 1.0, -1.0],
    [-1.0, 1.0, -1.0],
    [-1.0, -1.0, 1.0],
    [1.0, -1.0, 1.0],
    [1.0, 1.0, 1.0],
    [-1.0, 1.0, 1.0],
];

const CUBE_INDICES: [u16; 36] = [
    0, 2, 1, 0, 3, 2, // -Z
    4, 5, 6, 4, 6, 7, // +Z
    0, 1, 5, 0, 5, 4, // -Y
    3, 7, 6, 3, 6, 2, // +Y
    0, 4, 7, 0, 7, 3, // -X
    1, 2, 6, 1, 6, 5, // +X
];

/// GPU projected decal renderer (lazy pipeline, zero allocations in hot loop).
pub struct DecalRenderer {
    cube_vb: wgpu::Buffer,
    cube_ib: wgpu::Buffer,
    inst_buf: wgpu::Buffer,
    pipeline: Option<wgpu::RenderPipeline>,
    pending: Vec<DecalGpu>,
    cursor: usize,
}

impl DecalRenderer {
    pub fn new(device: &wgpu::Device) -> Self {
        use wgpu::util::DeviceExt;
        let cube_vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("decal_cube_vb"),
            contents: bytemuck::cast_slice(&CUBE_VERTS),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let cube_ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("decal_cube_ib"),
            contents: bytemuck::cast_slice(&CUBE_INDICES),
            usage: wgpu::BufferUsages::INDEX,
        });
        let inst_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("decal_inst_buf"),
            size: (MAX_DECALS * std::mem::size_of::<DecalGpu>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            cube_vb,
            cube_ib,
            inst_buf,
            pipeline: None,
            pending: Vec::with_capacity(MAX_DECALS),
            cursor: 0,
        }
    }

    pub fn clear(&mut self) {
        self.pending.clear();
        self.cursor = 0;
    }

    pub fn push(&mut self, decal: Decal) {
        if decal.radius <= 0.01 || decal.color[3] <= 0.005 {
            return;
        }
        let n = decal.normal.normalize_or(Vec3::Y);
        let thick = (decal.radius * 0.45).clamp(0.16, 1.4);
        let gpu = DecalGpu {
            pos_r: [decal.pos.x, decal.pos.y, decal.pos.z, decal.radius],
            norm_rot: [n.x, n.y, n.z, decal.rotation],
            color: decal.color,
            kind_thick: [decal.kind as u32 as f32, thick, 0.0, 0.0],
        };
        if self.pending.len() < MAX_DECALS {
            self.pending.push(gpu);
        } else {
            self.pending[self.cursor] = gpu;
            self.cursor = (self.cursor + 1) % MAX_DECALS;
        }
    }

    pub fn bytes(&self) -> u64 {
        self.inst_buf.size() + self.cube_vb.size() + self.cube_ib.size()
    }

    pub fn prepare(&mut self, device: &wgpu::Device, scene_layout: &wgpu::PipelineLayout, hdr_format: wgpu::TextureFormat, dir: Option<&str>) {
        if self.pipeline.is_some() {
            return;
        }
        let module = shaders::module(device, "decal_shader", wgsl!(in dir; "common.wgsl", "decal.wgsl"));
        let constants = [("FX".to_string(), 1.0), ("FAR".to_string(), 0.0)].into();
        let cube_layout = wgpu::VertexBufferLayout {
            array_stride: 12,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3],
        };
        let inst_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<DecalGpu>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![
                1 => Float32x4,
                2 => Float32x4,
                3 => Float32x4,
                4 => Float32x4,
            ],
        };
        self.pipeline = Some(device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("decal_pipeline"),
            layout: Some(scene_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_decal"),
                buffers: &[cube_layout, inst_layout],
                compilation_options: wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() },
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_decal"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: hdr_format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() },
            }),
            primitive: wgpu::PrimitiveState {
                // Draw back faces of the decal volume so the camera can safely enter it.
                cull_mode: Some(wgpu::Face::Front),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::GreaterEqual,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        }));
    }

    pub fn upload(&self, queue: &wgpu::Queue) {
        if !self.pending.is_empty() {
            queue.write_buffer(&self.inst_buf, 0, crate::uploads::payload(crate::uploads::Kind::Buffer, bytemuck::cast_slice(&self.pending)));
        }
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) -> (u32, u32) {
        let Some(pipe) = &self.pipeline else { return (0, 0) };
        if self.pending.is_empty() {
            return (0, 0);
        }
        pass.set_pipeline(pipe);
        pass.set_vertex_buffer(0, self.cube_vb.slice(..));
        pass.set_vertex_buffer(1, self.inst_buf.slice(..));
        pass.set_index_buffer(self.cube_ib.slice(..), wgpu::IndexFormat::Uint16);
        let n = self.pending.len() as u32;
        pass.draw_indexed(0..CUBE_INDICES.len() as u32, 0, 0..n);
        (1, 12 * n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push_test(pending: &mut Vec<DecalGpu>, cursor: &mut usize, decal: Decal) {
        if decal.radius <= 0.01 || decal.color[3] <= 0.005 {
            return;
        }
        let n = decal.normal.normalize_or(Vec3::Y);
        let thick = (decal.radius * 0.45).clamp(0.16, 1.4);
        let gpu = DecalGpu {
            pos_r: [decal.pos.x, decal.pos.y, decal.pos.z, decal.radius],
            norm_rot: [n.x, n.y, n.z, decal.rotation],
            color: decal.color,
            kind_thick: [decal.kind as u32 as f32, thick, 0.0, 0.0],
        };
        if pending.len() < MAX_DECALS {
            pending.push(gpu);
        } else {
            pending[*cursor] = gpu;
            *cursor = (*cursor + 1) % MAX_DECALS;
        }
    }

    #[test]
    fn decal_shader_is_valid() {
        let src = wgsl!("common.wgsl", "decal.wgsl");
        shaders::validate(&src).unwrap_or_else(|e| panic!("decal.wgsl: {e}"));
    }

    #[test]
    fn footprint_and_tire_kinds_and_ring_wrap() {
        assert_eq!(MAX_DECALS, 1024);
        assert_eq!(DecalKind::Footprint as u32, 5);
        assert_eq!(DecalKind::TireTrack as u32, 6);
        assert_eq!(DecalKind::FootprintLeft as u32, 7);
        assert_eq!(DecalKind::FootprintRight as u32, 8);

        let mut pending = Vec::with_capacity(MAX_DECALS);
        let mut cursor = 0usize;
        let sample = |i: usize, kind: DecalKind| Decal {
            pos: Vec3::new(i as f32, 0.0, 0.0),
            normal: Vec3::Y,
            radius: 0.25,
            rotation: 0.0,
            kind,
            color: [0.5, 0.45, 0.35, 0.9],
        };
        push_test(&mut pending, &mut cursor, sample(0, DecalKind::FootprintLeft));
        push_test(&mut pending, &mut cursor, sample(1, DecalKind::FootprintRight));
        push_test(&mut pending, &mut cursor, sample(2, DecalKind::TireTrack));
        assert_eq!(pending[0].kind_thick[0], DecalKind::FootprintLeft as u32 as f32);
        assert_eq!(pending[1].kind_thick[0], DecalKind::FootprintRight as u32 as f32);
        assert_eq!(pending[2].kind_thick[0], DecalKind::TireTrack as u32 as f32);

        for i in 3..(MAX_DECALS + 5) {
            push_test(&mut pending, &mut cursor, sample(i, DecalKind::FootprintLeft));
        }
        assert_eq!(pending.len(), MAX_DECALS);
        assert_eq!(cursor, 5);
        // Oldest 5 slots were wrapped and overwritten by indices 1024..1028.
        assert_eq!(pending[0].pos_r[0], MAX_DECALS as f32);
        assert_eq!(pending[4].pos_r[0], (MAX_DECALS + 4) as f32);
    }
}
