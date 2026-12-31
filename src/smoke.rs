//! Smoke sheets: explosions and fires simulated beforehand, played as pictures that face the camera.
//! A sheet has the light that arrives from six sides, the opacity, the heat and the motion of each
//! frame, so a few frames play smoothly under any sun. One quad replaces dozens of soft puffs.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;

use crate::bc7;
use crate::shaders::{self, wgsl};

pub const MAX_PLUMES: usize = 160;
/// Most frames of a sheet, in rows of 8.
pub const FRAMES: usize = 192;
const ACROSS: usize = 8;
const MAGIC: &[u8; 4] = b"WSM2";
const HEADER: usize = 20;

/// A sheet as `tools/smoke-lab` of the game writes it. After `WSM2` come the width of the pictures, the
/// width of the motion, the mips and the rows of 8 frames (`u32`), two `vec4` per frame, the light and the heat in BC7 with
/// their mips, and the motion in two bytes per pixel.
#[derive(Clone, Copy)]
pub struct SmokeSheet<'a> {
    size: usize,
    motion: usize,
    mips: usize,
    rows: usize,
    frames: &'a [u8],
    pictures: [&'a [u8]; 2],
    moves: &'a [u8],
}

impl<'a> SmokeSheet<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, &'static str> {
        if data.len() < HEADER || &data[..4] != MAGIC {
            return Err("not a smoke sheet");
        }
        let word = |k: usize| u32::from_le_bytes(data[k * 4..k * 4 + 4].try_into().unwrap()) as usize;
        let (size, motion, mips, rows) = (word(1), word(2), word(3), word(4));
        if !size.is_power_of_two() || !(256..=8192).contains(&size) || !motion.is_power_of_two() || motion < ACROSS || motion > size || !(1..=9).contains(&mips) || size >> (mips - 1) < 4 * ACROSS || !(1..=FRAMES / ACROSS).contains(&rows) {
            return Err("wrong size of a smoke sheet");
        }
        // A cell is at least one block in every mip, so each row takes its share of a square.
        let picture: usize = (0..mips).map(|m| bc7::image_bytes(size >> m) / ACROSS * rows).sum();
        let sizes = [ACROSS * rows * 32, picture, picture, motion * motion / ACROSS * rows * 2];
        if data.len() != HEADER + sizes.iter().sum::<usize>() {
            return Err("a smoke sheet is cut short");
        }
        let mut rest = &data[HEADER..];
        let [frames, a, b, moves] = sizes.map(|n| {
            let (head, tail) = rest.split_at(n);
            rest = tail;
            head
        });
        Ok(Self { size, motion, mips, rows, frames, pictures: [a, b], moves })
    }
}

impl SmokeSheet<'_> {
    /// Frames that it has.
    pub fn len(&self) -> usize {
        self.rows * ACROSS
    }

    pub fn is_empty(&self) -> bool {
        self.rows == 0
    }

    fn high(&self, wide: usize) -> usize {
        wide / ACROSS * self.rows
    }
}

/// One plume of a frame.
#[derive(Copy, Clone, Debug)]
pub struct Plume {
    /// Where it stands on the ground.
    pub pos: Vec3,
    /// 1 is the size it was simulated at.
    pub scale: f32,
    /// Frame of the sheet with its fraction, and the one that comes after it.
    pub frame: f32,
    pub next: u32,
    /// Seen in a mirror, so two of them differ.
    pub mirror: bool,
    /// Color of the smoke and opacity.
    pub color: [u8; 4],
    pub heat: f32,
    /// 0 whole, 1 torn apart by the wind.
    pub erosion: f32,
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct PlumeGpu {
    pos: [f32; 3],
    /// Negative in a mirror.
    scale: f32,
    color: [u8; 4],
    /// Frame, next one, heat and erosion.
    play: [f32; 4],
}

const _: () = assert!(std::mem::size_of::<PlumeGpu>() == 36);

struct Gpu {
    pipeline: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
    instances: wgpu::Buffer,
    bytes: u64,
}

pub struct SmokeRenderer {
    sheet: Option<SmokeSheet<'static>>,
    pending: Vec<Plume>,
    packed: Vec<PlumeGpu>,
    gpu: Option<Gpu>,
}

impl SmokeRenderer {
    pub(crate) fn new() -> Self {
        Self { sheet: None, pending: Vec::with_capacity(MAX_PLUMES), packed: Vec::with_capacity(MAX_PLUMES), gpu: None }
    }

    pub(crate) fn set_sheet(&mut self, sheet: SmokeSheet<'static>) {
        self.sheet = Some(sheet);
        self.gpu = None;
    }

    pub(crate) fn has_sheet(&self) -> bool {
        self.sheet.is_some()
    }

    pub(crate) fn clear(&mut self) {
        self.pending.clear();
    }

    pub(crate) fn push(&mut self, plume: Plume) {
        if self.pending.len() < MAX_PLUMES {
            self.pending.push(plume);
        }
    }

    pub(crate) fn plumes(&self) -> &[Plume] {
        &self.pending
    }

    pub(crate) fn bytes(&self) -> u64 {
        self.gpu.as_ref().map_or(0, |g| g.bytes)
    }

    /// Farthest first, like the soft puffs they are mixed with.
    pub(crate) fn sort(&mut self, eye: Vec3) {
        self.pending.sort_unstable_by(|a, b| b.pos.distance_squared(eye).total_cmp(&a.pos.distance_squared(eye)));
        self.packed.clear();
        self.packed.extend(self.pending.iter().map(|p| PlumeGpu {
            pos: p.pos.to_array(),
            scale: if p.mirror { -p.scale } else { p.scale },
            color: p.color,
            play: [p.frame, p.next as f32, p.heat, p.erosion],
        }));
    }

    pub(crate) fn upload(&self, queue: &wgpu::Queue) {
        if let Some(g) = self.gpu.as_ref().filter(|_| !self.packed.is_empty()) {
            queue.write_buffer(&g.instances, 0, crate::uploads::payload(crate::uploads::Kind::Buffer, bytemuck::cast_slice(&self.packed)));
        }
    }

    /// Whether there is something to draw and all it needs.
    pub(crate) fn ready(&self) -> bool {
        self.gpu.is_some() && !self.packed.is_empty()
    }

    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, which: std::ops::Range<u32>) {
        let Some(g) = &self.gpu else { return };
        pass.set_pipeline(&g.pipeline);
        pass.set_bind_group(1, &g.group, &[]);
        pass.set_vertex_buffer(0, g.instances.slice(..));
        pass.draw(0..4, which);
    }

    pub(crate) fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, scene: &wgpu::BindGroupLayout, format: wgpu::TextureFormat, dir: Option<&str>) {
        let Some(sheet) = self.sheet.filter(|_| self.gpu.is_none()) else { return };
        use wgpu::util::DeviceExt;
        let compressed = device.features().contains(wgpu::Features::TEXTURE_COMPRESSION_BC);
        let mut bytes = 0;
        let pictures = sheet.pictures.map(|p| picture(device, queue, &sheet, p, compressed, &mut bytes));
        let moves = device.create_texture_with_data(
            queue,
            &texture("smoke_motion", [sheet.motion, sheet.high(sheet.motion)], 1, wgpu::TextureFormat::Rg8Unorm),
            wgpu::util::TextureDataOrder::LayerMajor,
            sheet.moves,
        );
        let mut table = [0u8; FRAMES * 32];
        table[..sheet.frames.len()].copy_from_slice(sheet.frames);
        let frames = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("smoke_frames"), contents: &table, usage: wgpu::BufferUsages::UNIFORM });
        let instances = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("smoke_instances"),
            size: (MAX_PLUMES * std::mem::size_of::<PlumeGpu>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        bytes += sheet.moves.len() as u64 + frames.size() + instances.size();
        let image = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("smoke_layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                image(1),
                image(2),
                image(3),
                wgpu::BindGroupLayoutEntry { binding: 4, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("smoke_sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let views = [&pictures[0], &pictures[1], &moves].map(|t| t.create_view(&Default::default()));
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("smoke_group"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: frames.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&views[0]) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&views[1]) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&views[2]) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });
        let module = shaders::module(device, "smoke_shader", wgsl!(in dir; "common.wgsl", "smoke.wgsl"));
        let constants = [("FX".to_string(), 1.0), ("FAR".to_string(), 0.0), ("SMOKE_ROWS".to_string(), sheet.rows as f64)].into();
        let options = || wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("smoke_pipeline"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("smoke_layout"), bind_group_layouts: &[scene, &layout], push_constant_ranges: &[] })),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_smoke"),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<PlumeGpu>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Unorm8x4, 2 => Float32x4],
                }],
                compilation_options: options(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_smoke"),
                targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
                compilation_options: options(),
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
        self.gpu = Some(Gpu { pipeline, group, instances, bytes });
    }
}

fn texture(label: &'static str, [wide, high]: [usize; 2], mips: usize, format: wgpu::TextureFormat) -> wgpu::TextureDescriptor<'static> {
    wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: wide as u32, height: high as u32, depth_or_array_layers: 1 },
        mip_level_count: mips as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    }
}

/// A picture with its mips. Where BC7 cannot be read it is opened, at half the size.
fn picture(device: &wgpu::Device, queue: &wgpu::Queue, sheet: &SmokeSheet<'_>, data: &[u8], compressed: bool, bytes: &mut u64) -> wgpu::Texture {
    use wgpu::util::DeviceExt;
    let order = wgpu::util::TextureDataOrder::LayerMajor;
    if compressed {
        *bytes += data.len() as u64;
        return device.create_texture_with_data(queue, &texture("smoke_picture", [sheet.size, sheet.high(sheet.size)], sheet.mips, wgpu::TextureFormat::Bc7RgbaUnorm), order, data);
    }
    let skip = usize::from(sheet.mips > 1);
    let bytes_of = |m: usize| bc7::image_bytes(sheet.size >> m) / ACROSS * sheet.rows;
    let mut at = (0..skip).map(bytes_of).sum::<usize>();
    let mut open = Vec::new();
    for m in skip..sheet.mips {
        // The decoder takes squares: whatever is short is filled and cut again.
        let (n, side) = (bytes_of(m), sheet.size >> m);
        for square in data[at..at + n].chunks(bc7::image_bytes(side)) {
            let mut whole = square.to_vec();
            whole.resize(bc7::image_bytes(side), 0);
            let pixels = bc7::decode(&whole, side);
            open.extend_from_slice(&pixels[..side * side * 4 * square.len() / whole.len()]);
        }
        at += n;
    }
    *bytes += open.len() as u64;
    device.create_texture_with_data(queue, &texture("smoke_picture", [sheet.size >> skip, sheet.high(sheet.size >> skip)], sheet.mips - skip, wgpu::TextureFormat::Rgba8Unorm), order, &open)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoke_shader_is_valid() {
        shaders::validate(&wgsl!("common.wgsl", "smoke.wgsl")).unwrap_or_else(|e| panic!("smoke.wgsl: {e}"));
    }

    #[test]
    fn a_sheet_is_read_whole_or_not_at_all() {
        let mips = 2;
        for rows in [8usize, 24, 3] {
            let picture = (bc7::image_bytes(256) + bc7::image_bytes(128)) / 8 * rows;
            let mut data = MAGIC.to_vec();
            for n in [256u32, 64, mips, rows as u32] {
                data.extend_from_slice(&n.to_le_bytes());
            }
            data.resize(HEADER + rows * 8 * 32 + picture * 2 + 64 * 8 * rows * 2, 7);
            let sheet = SmokeSheet::parse(&data).expect("a whole sheet");
            assert_eq!((sheet.size, sheet.motion, sheet.mips, sheet.len()), (256, 64, 2, rows * 8));
            assert_eq!((sheet.frames.len(), sheet.pictures[1].len(), sheet.moves.len()), (rows * 8 * 32, picture, 64 * 8 * rows * 2));
            assert!(SmokeSheet::parse(&data[..data.len() - 1]).is_err());
            data[16] = 25;
            assert!(SmokeSheet::parse(&data).is_err(), "more rows than there can be");
        }
        assert!(SmokeSheet::parse(b"WSM0").is_err());
    }

    #[test]
    fn plumes_go_from_far_to_near() {
        let mut s = SmokeRenderer::new();
        for x in [4.0, 90.0, 20.0] {
            s.push(Plume { pos: Vec3::X * x, scale: 1.0, frame: 0.0, next: 1, mirror: false, color: [255; 4], heat: 1.0, erosion: 0.0 });
        }
        s.sort(Vec3::ZERO);
        assert_eq!(s.plumes().iter().map(|p| p.pos.x).collect::<Vec<_>>(), [90.0, 20.0, 4.0]);
        assert_eq!(s.packed[0].pos[0], 90.0);
    }
}
