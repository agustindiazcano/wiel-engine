//! Occlusion culling on the GPU, in two passes, for the instanced meshes of the main pass.
//!
//! First it draws what the pyramid of depths of the last frame does not hide, seen from where that
//! frame was. The depth of that makes this frame's pyramid, and what the first test left out is
//! tested again with it: nothing on screen is ever missing, not even after a cut. The instances that
//! pass are packed in the order they were submitted in, and each group of batches is one indirect
//! draw. The ground, the water, the creatures and the characters are drawn as always.
//!
//! It needs compute shaders and indirect draws with a first instance: `wanted` says what to ask the
//! device for, and without them the renderer does not have this at all.

use glam::Mat4;

use crate::geometry::GpuMesh;
use crate::mesh::MAX_LODS;
use crate::shaders::{self, wgsl};
use crate::targets::TargetKey;
use crate::types::InstanceRaw;

/// Bytes of a `DrawIndexedIndirectArgs`.
const ARGS: u64 = 20;
const STORAGE_BUFFERS: u32 = 6;
const NONE: u32 = u32::MAX;

/// Same as `Cull` in hiz.wgsl.
#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
struct Cull {
    vp: [[f32; 4]; 4],
    size: [f32; 2],
    instances: u32,
    words: u32,
    batches: u32,
    phase: u32,
    ready: u32,
    levels: u32,
}

/// Same as `Batch` in hiz.wgsl.
#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
struct Batch {
    lo: [f32; 3],
    start: u32,
    hi: [f32; 3],
    sway: f32,
}

/// What to ask the device for, or `None` where this cannot run.
pub fn wanted(adapter: &wgpu::Adapter, limits: &wgpu::Limits) -> Option<(wgpu::Features, wgpu::Limits)> {
    let features = wgpu::Features::INDIRECT_FIRST_INSTANCE | wgpu::Features::MULTI_DRAW_INDIRECT;
    let flags = wgpu::DownlevelFlags::COMPUTE_SHADERS | wgpu::DownlevelFlags::INDIRECT_EXECUTION | wgpu::DownlevelFlags::BASE_VERTEX;
    let most = adapter.limits();
    let able = cfg!(not(target_arch = "wasm32"))
        && adapter.get_info().backend != wgpu::Backend::Gl
        && adapter.features().contains(features)
        && adapter.get_downlevel_capabilities().flags.contains(flags)
        && most.max_storage_buffers_per_shader_stage >= STORAGE_BUFFERS
        && most.max_storage_textures_per_shader_stage >= 1
        && most.max_compute_invocations_per_workgroup >= 64;
    able.then(|| {
        let limits = wgpu::Limits {
            max_storage_buffers_per_shader_stage: STORAGE_BUFFERS,
            max_storage_textures_per_shader_stage: 1,
            max_storage_buffer_binding_size: most.max_storage_buffer_binding_size.min(128 << 20),
            max_compute_invocations_per_workgroup: 64,
            max_compute_workgroup_size_x: 64,
            max_compute_workgroup_size_y: 8,
            max_compute_workgroup_size_z: 1,
            max_compute_workgroups_per_dimension: most.max_compute_workgroups_per_dimension.min(65_535),
            ..limits.clone()
        };
        (features, limits)
    })
}

/// Side of the first level: powers of two, half of what is drawn at most.
fn first_level((w, h): (u32, u32)) -> (u32, u32) {
    let side = |v: u32| 1 << (v / 2).max(1).ilog2();
    (side(w), side(h))
}

struct Pyramid {
    key: TargetKey,
    view: wgpu::TextureView,
    levels: Vec<wgpu::TextureView>,
    /// Each level from the one before.
    next: Vec<wgpu::BindGroup>,
}

struct Buffers {
    batches: wgpu::Buffer,
    owners: wgpu::Buffer,
    flags: wgpu::Buffer,
    args: wgpu::Buffer,
    packed: wgpu::Buffer,
    /// Instances and batches that fit.
    room: (usize, usize),
}

pub struct Hiz {
    cull_layout: wgpu::BindGroupLayout,
    first_layout: wgpu::BindGroupLayout,
    next_layout: wgpu::BindGroupLayout,
    test: wgpu::ComputePipeline,
    pack: wgpu::ComputePipeline,
    first: wgpu::ComputePipeline,
    next: wgpu::ComputePipeline,
    uniforms: [wgpu::Buffer; 2],
    drawn: wgpu::Buffer,
    buffers: Buffers,
    pyramid: Option<Pyramid>,
    /// Reads the depth of the scene.
    first_in: Option<wgpu::BindGroup>,
    /// One per phase, and the instances that they read.
    cull_in: Option<(wgpu::Buffer, [wgpu::BindGroup; 2])>,
    /// Matrix of the pyramid, if there is one from the last frame.
    seen: Option<Mat4>,
    // What this frame draws
    list: Vec<Batch>,
    args: Vec<[u32; 5]>,
    owners: Vec<u32>,
    /// Batches with the full shaders: they go first.
    near: u32,
}

impl Hiz {
    pub fn new(device: &wgpu::Device, dir: Option<&str>) -> Self {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::COMPUTE, ty, count: None };
        let buffer = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
        let storage = |read_only| buffer(wgpu::BufferBindingType::Storage { read_only });
        let uniform = buffer(wgpu::BufferBindingType::Uniform);
        let texture = |sample_type| wgpu::BindingType::Texture { sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false };
        let plain = texture(wgpu::TextureSampleType::Float { filterable: false });
        let written = wgpu::BindingType::StorageTexture { access: wgpu::StorageTextureAccess::WriteOnly, format: wgpu::TextureFormat::R32Float, view_dimension: wgpu::TextureViewDimension::D2 };
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries });
        let cull_layout = layout("hiz_cull_bgl", &[
            entry(0, uniform),
            entry(1, storage(true)),
            entry(2, storage(true)),
            entry(3, storage(true)),
            entry(4, storage(false)),
            entry(5, storage(false)),
            entry(6, storage(false)),
            entry(7, plain),
        ]);
        let first_layout = layout("hiz_first_bgl", &[entry(0, texture(wgpu::TextureSampleType::Depth)), entry(2, written), entry(3, uniform)]);
        let next_layout = layout("hiz_next_bgl", &[entry(1, plain), entry(2, written)]);
        let cull = shaders::module(device, "hiz_cull", wgsl!(in dir; "hiz.wgsl"));
        let build = shaders::module(device, "hiz_build", wgsl!(in dir; "hiz_build.wgsl"));
        let pipeline = |module: &wgpu::ShaderModule, layout: &wgpu::BindGroupLayout, name| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some(name), bind_group_layouts: &[layout], push_constant_ranges: &[] });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some(name), layout: Some(&layout), module, entry_point: Some(name), compilation_options: Default::default(), cache: None })
        };
        let small = |label, size| device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        Self {
            test: pipeline(&cull, &cull_layout, "cs_test"),
            pack: pipeline(&cull, &cull_layout, "cs_pack"),
            first: pipeline(&build, &first_layout, "cs_first"),
            next: pipeline(&build, &next_layout, "cs_next"),
            cull_layout,
            first_layout,
            next_layout,
            uniforms: [(); 2].map(|_| small("hiz_uniform", std::mem::size_of::<Cull>() as u64)),
            drawn: small("hiz_drawn", 16),
            buffers: Buffers::new(device, (4096, 1024)),
            pyramid: None,
            first_in: None,
            cull_in: None,
            seen: None,
            list: Vec::new(),
            args: Vec::new(),
            owners: Vec::new(),
            near: 0,
        }
    }

    /// The images of the scene are going to change: lets go of them and of what was seen.
    pub fn forget(&mut self) {
        self.first_in = None;
        self.seen = None;
    }

    pub fn target(&self) -> Option<TargetKey> {
        self.pyramid.as_ref().map(|p| p.key)
    }

    pub fn start(&mut self) {
        self.list.clear();
        self.args.clear();
        self.owners.clear();
        self.near = 0;
    }

    /// Adds a batch that is in the instance buffer from `start` to `end`. In order, with the detailed ones first.
    pub fn add(&mut self, mesh: &GpuMesh, lod: usize, start: u32, end: u32) {
        let owner = self.list.len() as u32;
        self.owners.resize(start as usize, NONE);
        self.owners.resize(end as usize, owner);
        let range = &mesh.lods[lod % MAX_LODS].range;
        self.list.push(Batch { lo: mesh.bounds[0].into(), start, hi: mesh.bounds[1].into(), sway: mesh.sway });
        self.args.push([range.len() as u32, 0, range.start, mesh.base_vertex(), start]);
        self.near += (lod < MAX_LODS) as u32;
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Sends what was added. `instances` is the buffer that the batches point to.
    pub fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, instances: &wgpu::Buffer, vp: Mat4, drawn: (u32, u32)) {
        let (count, batches) = (self.owners.len(), self.list.len());
        if count > self.buffers.room.0 || batches > self.buffers.room.1 {
            self.buffers = Buffers::new(device, (count.next_power_of_two().max(4096), batches.next_power_of_two().max(1024)));
            self.cull_in = None;
        }
        let size = first_level(drawn);
        if self.pyramid.as_ref().map_or(true, |p| (p.key.width, p.key.height) != size) {
            self.pyramid = Some(self.make_pyramid(device, size));
            self.cull_in = None;
            self.first_in = None;
            self.seen = None;
        }
        let pyramid = self.pyramid.as_ref().expect("just made");
        if self.cull_in.as_ref().map_or(true, |(from, _)| from != instances) {
            let b = &self.buffers;
            let groups = [0, 1].map(|phase: usize| {
                let whole = [&self.uniforms[phase], &b.batches, &b.owners, instances, &b.flags, &b.args, &b.packed];
                let mut entries: Vec<_> = whole.iter().enumerate().map(|(k, b)| wgpu::BindGroupEntry { binding: k as u32, resource: b.as_entire_binding() }).collect();
                entries.push(wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(&pyramid.view) });
                device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("hiz_cull"), layout: &self.cull_layout, entries: &entries })
            });
            self.cull_in = Some((instances.clone(), groups));
        }
        // The second draw takes its instances from the second half.
        for k in 0..batches {
            let mut second = self.args[k];
            second[4] += count as u32;
            self.args.push(second);
        }
        let words = count.div_ceil(32) as u32;
        let cull = |phase, vp: Mat4, ready: bool| Cull {
            vp: vp.to_cols_array_2d(),
            size: [size.0 as f32, size.1 as f32],
            instances: count as u32,
            words,
            batches: batches as u32,
            phase,
            ready: ready as u32,
            levels: pyramid.levels.len() as u32,
        };
        queue.write_buffer(&self.uniforms[0], 0, crate::uploads::payload(crate::uploads::Kind::Buffer, bytemuck::bytes_of(&cull(0, self.seen.unwrap_or_default(), self.seen.is_some()))));
        queue.write_buffer(&self.uniforms[1], 0, crate::uploads::payload(crate::uploads::Kind::Buffer, bytemuck::bytes_of(&cull(1, vp, true))));
        queue.write_buffer(&self.drawn, 0, crate::uploads::payload(crate::uploads::Kind::Buffer, bytemuck::bytes_of(&[drawn.0, drawn.1, 0, 0])));
        queue.write_buffer(&self.buffers.batches, 0, crate::uploads::payload(crate::uploads::Kind::Buffer, bytemuck::cast_slice(&self.list)));
        queue.write_buffer(&self.buffers.owners, 0, crate::uploads::payload(crate::uploads::Kind::Buffer, bytemuck::cast_slice(&self.owners)));
        queue.write_buffer(&self.buffers.args, 0, crate::uploads::payload(crate::uploads::Kind::Buffer, bytemuck::cast_slice(&self.args)));
        encoder.clear_buffer(&self.buffers.flags, 0, Some(words as u64 * 8));
        self.seen = Some(vp);
    }

    /// First test, with the depth of the last frame.
    pub fn test_first(&self, encoder: &mut wgpu::CommandEncoder) {
        self.test(&mut encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("hiz_first_test"), timestamp_writes: None }), 0);
    }

    /// Makes the pyramid from `depth` and tests again what the first test left out.
    pub fn test_second(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, depth: &wgpu::TextureView) {
        let pyramid = self.pyramid.as_ref().expect("made by upload");
        let first_in = self.first_in.get_or_insert_with(|| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("hiz_first"),
                layout: &self.first_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(depth) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&pyramid.levels[0]) },
                    wgpu::BindGroupEntry { binding: 3, resource: self.drawn.as_entire_binding() },
                ],
            })
        });
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("hiz_pyramid"), timestamp_writes: None });
        let groups = |level: u32| ((pyramid.key.width >> level).max(1).div_ceil(8), (pyramid.key.height >> level).max(1).div_ceil(8));
        pass.set_pipeline(&self.first);
        pass.set_bind_group(0, &*first_in, &[]);
        let (x, y) = groups(0);
        pass.dispatch_workgroups(x, y, 1);
        pass.set_pipeline(&self.next);
        for (k, input) in pyramid.next.iter().enumerate() {
            pass.set_bind_group(0, input, &[]);
            let (x, y) = groups(k as u32 + 1);
            pass.dispatch_workgroups(x, y, 1);
        }
        self.test(&mut pass, 1);
    }

    fn test(&self, pass: &mut wgpu::ComputePass<'_>, phase: usize) {
        let groups = (self.owners.len() as u32).div_ceil(64);
        pass.set_bind_group(0, &self.cull_in.as_ref().expect("made by upload").1[phase], &[]);
        for step in [&self.test, &self.pack] {
            pass.set_pipeline(step);
            pass.dispatch_workgroups(groups, 1, 1);
        }
    }

    /// Draws what a test let through: the detailed batches, the cheap ones, or both. The arena has to
    /// be bound, and it leaves its own instances in slot 1. Returns the draw calls.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, phase: u32, near: bool, far: bool) -> u32 {
        let from = if near { 0 } else { self.near };
        let to = if far { self.list.len() as u32 } else { self.near };
        if from == to {
            return 0;
        }
        pass.set_vertex_buffer(1, self.buffers.packed.slice(..));
        pass.multi_draw_indexed_indirect(&self.buffers.args, (phase * self.list.len() as u32 + from) as u64 * ARGS, to - from);
        1
    }

    fn make_pyramid(&self, device: &wgpu::Device, size: (u32, u32)) -> Pyramid {
        let mips = size.0.max(size.1).ilog2() + 1;
        let usage = wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING;
        let key = TargetKey { mips, usage, ..TargetKey::new(size, wgpu::TextureFormat::R32Float) };
        let texture = key.create(device, "depth_pyramid");
        let levels: Vec<_> = (0..mips).map(|m| texture.create_view(&wgpu::TextureViewDescriptor { base_mip_level: m, mip_level_count: Some(1), ..Default::default() })).collect();
        let next = levels.windows(2).map(|pair| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("hiz_next"),
                layout: &self.next_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&pair[0]) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&pair[1]) },
                ],
            })
        }).collect();
        Pyramid { key, view: texture.create_view(&Default::default()), levels, next }
    }
}

impl Buffers {
    fn new(device: &wgpu::Device, room: (usize, usize)) -> Self {
        use wgpu::BufferUsages as U;
        let make = |label, size: usize, usage| device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: size as u64, usage: usage | U::STORAGE | U::COPY_DST, mapped_at_creation: false });
        Self {
            batches: make("hiz_batches", room.1 * std::mem::size_of::<Batch>(), U::empty()),
            owners: make("hiz_owners", room.0 * 4, U::empty()),
            flags: make("hiz_flags", room.0.div_ceil(32) * 8, U::empty()),
            args: make("hiz_args", room.1 * 2 * ARGS as usize, U::INDIRECT),
            packed: make("hiz_instances", room.0 * 2 * std::mem::size_of::<InstanceRaw>(), U::VERTEX),
            room,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shaders_are_valid() {
        shaders::validate(&wgsl!("hiz.wgsl")).unwrap();
        shaders::validate(&wgsl!("hiz_build.wgsl")).unwrap();
    }

    #[test]
    fn the_shader_reads_the_same_layouts() {
        assert_eq!(std::mem::size_of::<InstanceRaw>(), 14 * 4);
        assert_eq!(std::mem::size_of::<Batch>(), 32);
        assert_eq!(std::mem::size_of::<Cull>(), 96);
    }

    #[test]
    fn the_first_level_is_a_power_of_two_and_never_finer_than_the_depth() {
        for size in [(1280, 720), (1919, 1009), (333, 777), (1, 1), (3840, 2160)] {
            let (w, h) = first_level(size);
            assert!(w.is_power_of_two() && h.is_power_of_two() && w <= size.0.max(1) && h <= size.1.max(1), "{size:?}");
        }
        assert_eq!(first_level((1280, 720)), (512, 256));
    }
}
