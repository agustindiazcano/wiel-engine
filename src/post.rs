//! Images and full-screen passes of the advanced renderer (`shaders/post.wgsl`). Everything is a
//! fragment pass: integrated GPUs do them faster than compute, and they also run on the web.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4Swizzles};

use crate::gpu_timer::GpuTimer;
use crate::quality::{AaMode, FroxelMode, GiMode, Quality};
use crate::shaders::{self, wgsl};
use crate::targets::{TargetInfo, TargetKey, TargetPool, TargetRequest, WHOLE_FRAME};

/// Side of the image of the sky. `fs_sky_image` in sky.wgsl has the same number.
const SKY_SIZE: u32 = 128;
const SKY_MIPS: u32 = 6;
/// Frames that the image of the sky lasts when the light does not change: its clouds drift slowly.
const SKY_FRAMES: u32 = 24;
const MAX_BLOOM: usize = 6;
/// Mip levels of `history` when Rough SSR is active (1 when off).
const HISTORY_MIPS: u32 = 5;
/// Images joined before the pattern repeats.
const JITTERS: u32 = 16;

/// Matches `Post` in post.wgsl.
#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct Uniform {
    view_proj: [[f32; 4]; 4],
    prev_view_proj: [[f32; 4]; 4],
    light_view_proj: [[f32; 4]; 4],
    far_light_view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    sun: [f32; 4],
    sun_color: [f32; 4],
    ray: [f32; 4],
    ray_x: [f32; 4],
    ray_y: [f32; 4],
    size: [f32; 4],
    texel: [f32; 4],
    depth: [f32; 4],
    jitter: [f32; 4],
    q0: [f32; 4],
    q1: [f32; 4],
    q2: [f32; 4],
    q3: [f32; 4],
    q4: [f32; 4],
    q5: [f32; 4],
    flash_pos: [f32; 4],
    flash_dir: [f32; 4],
    heat: [[f32; 4]; 4],
}

/// Camera and light of a frame.
pub struct View {
    pub eye: Vec3,
    pub view_proj: Mat4,
    pub light_view_proj: Mat4,
    pub far_light_view_proj: Option<Mat4>,
    pub sun_dir: Vec3,
    pub sun_color: [f32; 3],
    pub flash_pos: [f32; 4],
    pub flash_dir: [f32; 4],
    pub heat: [[f32; 4]; 4],
    pub time: f32,
    /// Changes when the scene is another one.
    pub scene: u32,
    /// Seen through goggles: no shafts of light.
    pub plain: bool,
}

/// Depth of the buffer to meters: `y / (depth - x)`.
fn depth_to_meters(vp: Mat4) -> [f32; 2] {
    let (z, w) = (vp.row(2), vp.row(3));
    let a = z.xyz().dot(w.xyz()) / w.xyz().length_squared().max(1e-12);
    [a, z.w - a * w.w]
}

fn halton(mut i: u32, base: u32) -> f32 {
    let (mut f, mut r) = (1.0, 0.0);
    while i > 0 {
        f /= base as f32;
        r += f * (i % base) as f32;
        i /= base;
    }
    r
}

/// Passes of a frame, in the order they are recorded, for the lives of the images.
mod step {
    pub const DEPTH: u8 = 0;
    pub const HALF_DEPTH: u8 = 1;
    pub const OCCLUSION: u8 = 2;
    pub const OCCLUSION_BLUR: u8 = 3;
    pub const SCENE: u8 = 4;
    pub const VELOCITY: u8 = 5;
    pub const SHAFTS: u8 = 6;
    pub const SHAFTS_BLUR: u8 = 7;
    pub const RESOLVE: u8 = 8;
    pub const BLOOM: u8 = 9;
    pub const COMPOSITE: u8 = 10;
}

/// Format of the per-object screen-space velocity delta target (`obj_old_uv - cam_old_uv`).
pub const VELOCITY_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;

/// What decides which images a frame needs.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct Needs {
    screen: (u32, u32),
    /// Largest image that is drawn.
    drawn: (u32, u32),
    half_depth: bool,
    light: bool,
    gi: bool,
    velocity: bool,
    shafts: bool,
    /// Whether the finished image is kept for the next frame.
    history: bool,
    /// Mip levels of `history` (>1 for Rough SSR mip-chain).
    history_mips: u32,
    /// Whether the image being written also reads the last one.
    joined: bool,
    bloom: usize,
}

impl Needs {
    fn new(q: &Quality, screen: (u32, u32), drawn: (u32, u32)) -> Self {
        Self {
            screen,
            drawn,
            half_depth: q.reads_screen(),
            light: q.ao_taps > 0 || q.contact_shadows || q.gi_mode != GiMode::Off || q.world_gi || q.skylighting,
            gi: q.uses_ssgi(),
            velocity: q.uses_velocity(),
            shafts: q.light_shafts > 0 && q.volumetric_fog == FroxelMode::Off,
            history: q.keeps_history(),
            history_mips: if q.uses_rough_ssr() { HISTORY_MIPS } else { 1 },
            joined: q.uses_taa(),
            bloom: q.bloom_levels.min(MAX_BLOOM as u32) as usize,
        }
    }
}

/// `R32Float`: half floats step 6 cm at 100 m, more than the contact shadows and the normals taken
/// from this depth can bear.
const HALF_DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;

/// One value per image of a frame: first what to ask for, then the texture or its view.
struct Set<T> {
    depth: T,
    hdr: T,
    half_depth: Option<T>,
    /// Before and after the blur.
    light: Option<[T; 2]>,
    gi: Option<[T; 2]>,
    velocity: Option<T>,
    shafts: Option<[T; 2]>,
    /// Two that take turns if each frame reads the last one, or one that is written over.
    history: Vec<T>,
    bloom: Vec<T>,
}

impl<T> Set<T> {
    fn map<U>(self, mut f: impl FnMut(T) -> U) -> Set<U> {
        Set {
            depth: f(self.depth),
            hdr: f(self.hdr),
            half_depth: self.half_depth.map(&mut f),
            light: self.light.map(|a| a.map(&mut f)),
            gi: self.gi.map(|a| a.map(&mut f)),
            velocity: self.velocity.map(&mut f),
            shafts: self.shafts.map(|a| a.map(&mut f)),
            history: self.history.into_iter().map(&mut f).collect(),
            bloom: self.bloom.into_iter().map(&mut f).collect(),
        }
    }
}

impl Set<TargetRequest> {
    fn wanted(n: &Needs, hdr_format: wgpu::TextureFormat) -> Self {
        let image = |label, size, format, life| TargetRequest { label, key: TargetKey::new(size, format), life };
        let small = half(n.drawn);
        let after_scene = if n.history { step::RESOLVE } else { step::COMPOSITE };
        // Few levels start at a quarter of the screen, where they are almost free.
        let first = if n.bloom <= 4 { 2 } else { 1 };
        // The two largest are rounded up, as `half` does, to fit in textures of the passes before them.
        let side = |v: u32, i: usize| if i < 2 { v.div_ceil(1 << (first + i)) } else { v >> (first + i) };
        let level = |i: usize| (side(n.screen.0, i), side(n.screen.1, i));
        let mut hdr = image("scene_hdr", n.drawn, hdr_format, step::SCENE..=after_scene);
        hdr.key.usage |= wgpu::TextureUsages::COPY_SRC;
        Self {
            depth: image("scene_depth", n.drawn, wgpu::TextureFormat::Depth32Float, step::DEPTH..=step::COMPOSITE),
            hdr,
            half_depth: n.half_depth.then(|| image("half_depth", small, HALF_DEPTH_FORMAT, step::HALF_DEPTH..=step::SHAFTS_BLUR)),
            light: n.light.then(|| {
                [step::OCCLUSION..=step::OCCLUSION_BLUR, step::OCCLUSION_BLUR..=step::SCENE].map(|life| image("screen_light", small, LIGHT_FORMAT, life))
            }),
            gi: n.gi.then(|| [step::OCCLUSION..=step::OCCLUSION_BLUR, step::OCCLUSION_BLUR..=step::SCENE].map(|life| image("screen_gi", small, hdr_format, life))),
            velocity: n.velocity.then(|| image("scene_velocity", n.drawn, VELOCITY_FORMAT, step::VELOCITY..=step::COMPOSITE)),
            shafts: n.shafts.then(|| {
                [step::SHAFTS..=step::SHAFTS_BLUR, step::SHAFTS_BLUR..=step::COMPOSITE].map(|life| image("light_shafts", half(small), hdr_format, life))
            }),
            history: (0..if !n.history { 0 } else if n.joined { 2 } else { 1 })
                .map(|_| TargetRequest {
                    label: "history",
                    key: TargetKey { mips: n.history_mips, ..TargetKey::new(n.screen, HISTORY_FORMAT) },
                    life: WHOLE_FRAME,
                })
                .collect(),
            bloom: (0..n.bloom).map(|i| image("bloom", level(i), hdr_format, step::BLOOM..=step::COMPOSITE)).collect(),
        }
    }

    /// In the order that `map` walks them.
    fn list(&self) -> Vec<TargetRequest> {
        let mut all = vec![self.depth.clone(), self.hdr.clone()];
        all.extend(self.half_depth.clone());
        for pair in [&self.light, &self.gi].into_iter().flatten() {
            all.extend(pair.iter().cloned());
        }
        all.extend(self.velocity.clone());
        for pair in [&self.shafts].into_iter().flatten() {
            all.extend(pair.iter().cloned());
        }
        all.extend(self.history.iter().chain(&self.bloom).cloned());
        all
    }
}

struct Images {
    needs: Needs,
    views: Set<wgpu::TextureView>,
    hdr_texture: wgpu::Texture,
    half_depth_in: Option<wgpu::BindGroup>,
    /// Reads `history[old]` for SSILVB indirect color bounce (`tex_a`) + `half_depth` (`tex_raw`).
    occlusion_in: [wgpu::BindGroup; 2],
    occlusion_blur_in: Option<wgpu::BindGroup>,
    shafts_in: wgpu::BindGroup,
    shafts_blur_in: Option<wgpu::BindGroup>,
    /// Writes `history[i]`.
    resolve_in: [wgpu::BindGroup; 2],
    /// Single-mip views for rendering into `history[i]` mip 0 and downsampling mips 1..N (Rough SSR).
    history_mips: Vec<Vec<wgpu::TextureView>>,
    history_down_in: Vec<Vec<wgpu::BindGroup>>,
    /// From `history[i]`, or from `hdr` at 2.
    first_in: [wgpu::BindGroup; 3],
    composite_in: [wgpu::BindGroup; 3],
    down_in: Vec<wgpu::BindGroup>,
    up_in: Vec<wgpu::BindGroup>,
}

impl Images {
    fn history(&self, turn: usize) -> Option<&wgpu::TextureView> {
        let all = &self.views.history;
        all.get(turn.min(all.len().saturating_sub(1)))
    }
}

/// Image of the sky around the scene, and how it was drawn.
struct Sky {
    view: wgpu::TextureView,
    mips: Vec<wgpu::TextureView>,
    inputs: Vec<wgpu::BindGroup>,
    /// Light that it was drawn with, and its age.
    key: [u32; 20],
    age: u32,
}

impl Sky {
    /// Whether it has to be drawn again for this light.
    fn is_old(&mut self, light: &[[f32; 4]; 5]) -> bool {
        self.age += 1;
        let key: [u32; 20] = bytemuck::cast(*light);
        if key == self.key && self.age < SKY_FRAMES {
            return false;
        }
        self.key = key;
        self.age = 0;
        true
    }
}

struct Pipelines {
    module: wgpu::ShaderModule,
    layout: wgpu::PipelineLayout,
    half_depth: wgpu::RenderPipeline,
    /// Occlusion and its blur, without and with the light of the screen. Made when first used.
    occlusion: [Option<[wgpu::RenderPipeline; 2]>; 2],
    shafts: wgpu::RenderPipeline,
    shafts_blur: wgpu::RenderPipeline,
    resolve: wgpu::RenderPipeline,
    history_down: wgpu::RenderPipeline,
    first_quarter: wgpu::RenderPipeline,
    first_half: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    composite: wgpu::RenderPipeline,
    sky_blur: wgpu::RenderPipeline,
}

pub struct Post {
    layout: wgpu::BindGroupLayout,
    buffer: wgpu::Buffer,
    pub sampler: wgpu::Sampler,
    compare: wgpu::Sampler,
    /// White, for what is off.
    pub blank: wgpu::TextureView,
    /// Black, for disabled additive buffers (`screen_gi`).
    pub black: wgpu::TextureView,
    /// Zero velocity delta (`Rg16Float`), used when per-object velocity is disabled.
    pub zero_vel: wgpu::TextureView,
    pub blank_depth: wgpu::TextureView,
    hdr_format: wgpu::TextureFormat,
    pipelines: Option<Pipelines>,
    images: Option<Images>,
    /// `None` until `prepare`, and after `release`.
    sky: Option<Sky>,
    frame: u32,
    prev: Option<(Mat4, Vec3, u32)>,
    pub jitter: [f32; 2],
    /// Pixels drawn this frame, never more than `Images::drawn`.
    pub drawn: (u32, u32),
    screen: (u32, u32),
    /// Whether `history` holds the last frame.
    valid: bool,
}

const LIGHT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Each frame adds 4 % to it: the 6 bits of `Rg11b10Ufloat` would lose steps that small and leave
/// trails and bands.
const HISTORY_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

fn sky_key(format: wgpu::TextureFormat) -> TargetKey {
    TargetKey { mips: SKY_MIPS, ..TargetKey::new((SKY_SIZE, SKY_SIZE), format) }
}

fn half((w, h): (u32, u32)) -> (u32, u32) {
    (w.div_ceil(2), h.div_ceil(2))
}

/// Side in pixels of a part of the screen, always even so that half of it is exact.
fn scaled((w, h): (u32, u32), scale: f32) -> (u32, u32) {
    let side = |v: u32| (((v as f32 * scale) as u32).max(16) + 1) & !1;
    (side(w), side(h))
}

impl Post {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, hdr_format: wgpu::TextureFormat) -> Self {
        let texture = |binding, filterable| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
            count: None,
        };
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post_bgl"),
            entries: &[
                entry(0, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }),
                texture(1, true),
                texture(2, true),
                texture(3, false),
                entry(4, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
                entry(5, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }),
                entry(6, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison)),
                texture(7, true),
                texture(8, false),
                entry(9, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }),
            ],
        });
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("post_uniform"),
            size: std::mem::size_of::<Uniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let linear = wgpu::SamplerDescriptor {
            label: Some("post_sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        };
        let sampler = device.create_sampler(&linear);
        let compare = device.create_sampler(&wgpu::SamplerDescriptor { compare: Some(wgpu::CompareFunction::LessEqual), mipmap_filter: wgpu::FilterMode::Nearest, ..linear });
        use wgpu::util::DeviceExt;
        let white = wgpu::TextureDescriptor {
            label: Some("blank"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: LIGHT_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        };
        let blank = device.create_texture_with_data(queue, &white, Default::default(), &[255; 4]).create_view(&Default::default());
        let black = device.create_texture_with_data(queue, &wgpu::TextureDescriptor { label: Some("black"), ..white }, Default::default(), &[0; 4]).create_view(&Default::default());
        let zero_vel = device
            .create_texture_with_data(
                queue,
                &wgpu::TextureDescriptor { label: Some("zero_vel"), format: VELOCITY_FORMAT, ..white },
                Default::default(),
                &[0; 4],
            )
            .create_view(&Default::default());
        let blank_depth = TargetKey::new((1, 1), wgpu::TextureFormat::Depth16Unorm).create(device, "blank_depth").create_view(&Default::default());
        Self {
            layout,
            buffer,
            sampler,
            compare,
            blank,
            black,
            zero_vel,
            blank_depth,
            hdr_format,
            pipelines: None,
            images: None,
            sky: None,
            frame: 0,
            prev: None,
            jitter: [0.0; 2],
            drawn: (1, 1),
            screen: (1, 1),
            valid: false,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn input(&self, device: &wgpu::Device, a: &wgpu::TextureView, b: &wgpu::TextureView, raw: &wgpu::TextureView, shadow: &wgpu::TextureView, c: &wgpu::TextureView, vel: &wgpu::TextureView, far_shadow: &wgpu::TextureView) -> wgpu::BindGroup {
        let entry = |binding, view| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) };
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("post_input"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.buffer.as_entire_binding() },
                entry(1, a),
                entry(2, b),
                entry(3, raw),
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                entry(5, shadow),
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(&self.compare) },
                entry(7, c),
                entry(8, vel),
                entry(9, far_shadow),
            ],
        })
    }

    fn build_pipelines(&mut self, device: &wgpu::Device, dir: Option<&str>, screen_format: wgpu::TextureFormat) {
        let module = shaders::module(device, "post_shader", wgsl!(in dir; "post.wgsl"));
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("post_layout"), bind_group_layouts: &[&self.layout], push_constant_ranges: &[] });
        let add = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add };
        let make = |entry: &str, format, blend| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&layout),
                vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_full"), buffers: &[], compilation_options: Default::default() },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview: None,
                cache: None,
            })
        };
        let hdr = self.hdr_format;
        self.pipelines = Some(Pipelines {
            half_depth: make("fs_half_depth", HALF_DEPTH_FORMAT, None),
            occlusion: [None, None],
            shafts: make("fs_shafts", hdr, None),
            shafts_blur: make("fs_shafts_blur", hdr, None),
            resolve: make("fs_resolve", HISTORY_FORMAT, None),
            history_down: make("fs_history_down", HISTORY_FORMAT, None),
            first_quarter: make("fs_first_quarter", hdr, None),
            first_half: make("fs_first_half", hdr, None),
            down: make("fs_down", hdr, None),
            up: make("fs_up", hdr, Some(wgpu::BlendState { color: add, alpha: add })),
            composite: make("fs_composite", screen_format, None),
            sky_blur: make("fs_sky_blur", hdr, None),
            module,
            layout,
        });
    }
    /// The two passes of the occlusion. Without `gi` they only write the first target.
    fn build_occlusion(&mut self, device: &wgpu::Device, gi: bool) {
        let formats = [LIGHT_FORMAT, self.hdr_format];
        let p = self.pipelines.as_mut().expect("made before");
        if p.occlusion[gi as usize].is_some() {
            return;
        }
        let targets = formats.map(|format| Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL }));
        p.occlusion[gi as usize] = Some(["fs_occlusion", "fs_occlusion_blur"].map(|entry| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&p.layout),
                vertex: wgpu::VertexState { module: &p.module, entry_point: Some("vs_full"), buffers: &[], compilation_options: Default::default() },
                fragment: Some(wgpu::FragmentState {
                    module: &p.module,
                    entry_point: Some(entry),
                    targets: &targets[..1 + gi as usize],
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview: None,
                cache: None,
            })
        }));
    }

    fn make_sky(&self, device: &wgpu::Device) -> Sky {
        let sky = sky_key(self.hdr_format).create(device, "sky_image");
        let mips: Vec<_> = (0..SKY_MIPS).map(|m| sky.create_view(&wgpu::TextureViewDescriptor { base_mip_level: m, mip_level_count: Some(1), ..Default::default() })).collect();
        let inputs = mips[..SKY_MIPS as usize - 1].iter().map(|m| self.input(device, m, &self.blank, &self.blank, &self.blank_depth, &self.blank, &self.zero_vel, &self.blank_depth)).collect();
        Sky { view: sky.create_view(&Default::default()), mips, inputs, key: [0; 20], age: SKY_FRAMES }
    }

    /// Lets go of every image. The shaders stay, so coming back costs no compilation.
    pub fn release(&mut self) {
        self.images = None;
        self.sky = None;
        self.forget();
    }

    /// Image of the sky that is resident, for telemetry.
    pub fn sky_target(&self) -> Option<TargetInfo> {
        self.sky.as_ref().map(|_| TargetInfo { label: "sky_image", key: sky_key(self.hdr_format), images: 1 })
    }

    /// Side of the image that is drawn, over that of the screen.
    fn scale(device: &wgpu::Device, q: &Quality, screen: (u32, u32)) -> f32 {
        let max_dim = device.limits().max_texture_dimension_2d.max(1024);
        q.render_scale.clamp(0.4, (max_dim as f32 / screen.0.max(screen.1).max(1) as f32).min(2.0))
    }

    fn needs(device: &wgpu::Device, q: &Quality, screen: (u32, u32)) -> Needs {
        Needs::new(q, screen, scaled(screen, Self::scale(device, q, screen)))
    }

    /// Whether `prepare` would change the images. Whoever has bind groups with them drops them then.
    pub fn is_outdated(&self, device: &wgpu::Device, q: &Quality, screen: (u32, u32)) -> bool {
        self.images.as_ref().map_or(true, |i| i.needs != Self::needs(device, q, screen))
    }

    /// Makes what `q` needs for a screen of that size. `true` if the images changed. Before calling
    /// it, what else is in `pool` has to be out of use.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(&mut self, pool: &mut TargetPool, device: &wgpu::Device, dir: Option<&str>, screen_format: wgpu::TextureFormat, q: &Quality, screen: (u32, u32), shadow: &wgpu::TextureView, far_shadow: Option<&wgpu::TextureView>, shadow_changed: bool, factor: f32) -> bool {
        if self.pipelines.is_none() {
            self.build_pipelines(device, dir, screen_format);
        }
        let needs = Self::needs(device, q, screen);
        let most = needs.drawn;
        let now = scaled(screen, Self::scale(device, q, screen) * factor);
        self.drawn = (now.0.min(most.0), now.1.min(most.1));
        self.screen = screen;
        if !shadow_changed && self.images.as_ref().is_some_and(|i| i.needs == needs) {
            return false;
        }
        self.valid = false;
        self.images = None;
        if needs.light {
            self.build_occlusion(device, needs.gi);
        }
        if self.sky.is_none() {
            self.sky = Some(self.make_sky(device));
        }
        let wanted = Set::wanted(&needs, self.hdr_format);
        let raw_textures = pool.arrange(&wanted.list(), |t| t.key.create(device, t.label));
        let hdr_texture = raw_textures[1].clone();
        let mut textures = raw_textures.into_iter();
        let mut history_texs = Vec::with_capacity(wanted.history.len());
        let mut idx = 0usize;
        let hist_start = 2
            + wanted.half_depth.is_some() as usize
            + wanted.light.is_some() as usize * 2
            + wanted.gi.is_some() as usize * 2
            + wanted.velocity.is_some() as usize
            + wanted.shafts.is_some() as usize * 2;
        let hist_end = hist_start + wanted.history.len();
        let v = wanted.map(|_| {
            let tex = textures.next().expect("one for each");
            if idx >= hist_start && idx < hist_end {
                history_texs.push(tex.clone());
            }
            idx += 1;
            tex.create_view(&Default::default())
        });

        let (w, d, zv) = (&self.blank, &self.blank_depth, &self.zero_vel);
        let vel = v.velocity.as_ref().unwrap_or(zv);
        let half_depth = v.half_depth.as_ref().unwrap_or(w);
        let glow = v.bloom.first().unwrap_or(w);
        let history = |i: usize| v.history.get(i).or(v.history.first()).unwrap_or(w);
        let sources = [history(0), history(1), &v.hdr];
        let gi_src = |old: usize| if needs.gi { history(old) } else { &self.black };
        // Without joining there is a single history, which cannot be read while it is written.
        let last = |old: usize| if needs.joined { history(old) } else { w };
        let shafts = v.shafts.as_ref().map_or(w, |s| &s[1]);
        let history_mips: Vec<Vec<wgpu::TextureView>> = history_texs
            .iter()
            .map(|tex| {
                (0..needs.history_mips)
                    .map(|m| {
                        tex.create_view(&wgpu::TextureViewDescriptor {
                            base_mip_level: m,
                            mip_level_count: Some(1),
                            ..Default::default()
                        })
                    })
                    .collect()
            })
            .collect();
        let history_down_in: Vec<Vec<wgpu::BindGroup>> = history_mips
            .iter()
            .map(|mips| {
                mips.iter()
                    .take(mips.len().saturating_sub(1))
                    .map(|m| self.input(device, m, w, w, d, w, zv, d))
                    .collect()
            })
            .collect();
        let far_s = far_shadow.unwrap_or(d);
        self.images = Some(Images {
            needs,
            half_depth_in: needs.half_depth.then(|| self.input(device, w, w, &v.depth, d, w, zv, d)),
            occlusion_in: [1, 0].map(|old| self.input(device, gi_src(old), w, half_depth, d, w, zv, d)),
            occlusion_blur_in: v.light.as_ref().map(|l| self.input(device, &l[0], v.gi.as_ref().map_or(&self.black, |g| &g[0]), half_depth, d, &self.black, zv, d)),
            shafts_in: self.input(device, w, w, half_depth, shadow, w, zv, far_s),
            shafts_blur_in: v.shafts.as_ref().map(|s| self.input(device, &s[0], w, half_depth, d, w, zv, d)),
            resolve_in: [1, 0].map(|old| self.input(device, &v.hdr, last(old), &v.depth, d, w, vel, d)),
            history_mips,
            history_down_in,
            first_in: sources.map(|s| self.input(device, s, w, w, d, w, zv, d)),
            composite_in: sources.map(|s| self.input(device, s, glow, &v.depth, d, shafts, vel, d)),
            down_in: v.bloom.iter().map(|b| self.input(device, b, w, w, d, w, zv, d)).collect(),
            up_in: v.bloom.iter().skip(1).map(|b| self.input(device, b, w, w, d, w, zv, d)).collect(),
            views: v,
            hdr_texture,
        });
        true
    }

    /// Binds the quarter-res world SDF GI output into `occlusion_blur` (`tex_c`) for bilateral upsampling.
    pub fn set_world_gi(&mut self, device: &wgpu::Device, world_gi: Option<&wgpu::TextureView>) {
        let Some(img) = self.images.as_ref() else { return };
        let Some(light) = &img.views.light else { return };
        let half_depth = img.views.half_depth.as_ref().unwrap_or(&self.blank);
        let gi_in = img.views.gi.as_ref().map_or(&self.black, |g| &g[0]);
        let bg = self.input(device, &light[0], gi_in, half_depth, &self.blank_depth, world_gi.unwrap_or(&self.black), &self.zero_vel, &self.blank_depth);
        if let Some(img) = self.images.as_mut() {
            img.occlusion_blur_in = Some(bg);
        }
    }

    fn images(&self) -> &Images {
        self.images.as_ref().expect("made by prepare")
    }

    pub fn depth(&self) -> &wgpu::TextureView {
        &self.images().views.depth
    }

    pub fn hdr_texture(&self) -> &wgpu::Texture {
        &self.images().hdr_texture
    }

    pub fn hdr(&self) -> &wgpu::TextureView {
        &self.images().views.hdr
    }

    pub fn velocity(&self) -> Option<&wgpu::TextureView> {
        self.images().views.velocity.as_ref()
    }

    /// Images that the scene reads: screen light, half depth, the two history frames, and screen GI.
    pub fn scene_inputs(&self) -> [&wgpu::TextureView; 5] {
        let i = self.images();
        let last = |turn| i.history(turn).unwrap_or(&self.blank);
        [
            i.views.light.as_ref().map_or(&self.blank, |l| &l[1]),
            i.views.half_depth.as_ref().unwrap_or(&self.blank),
            last(0),
            last(1),
            i.views.gi.as_ref().map_or(&self.black, |g| &g[1]),
        ]
    }

    /// Sky around the scene, white until there is one.
    pub fn sky(&self) -> &wgpu::TextureView {
        self.sky.as_ref().map_or(&self.blank, |s| &s.view)
    }

    /// Size of the images that the scene is drawn to.
    pub fn allocated(&self) -> (u32, u32) {
        self.images().needs.drawn
    }

    /// Image that this frame writes. The other one holds the last frame.
    pub fn turn(&self) -> usize {
        (self.frame & 1) as usize
    }

    /// Number that moves the noise, still when the frames are not joined.
    pub fn turn_count(&self, joined: bool) -> f32 {
        if joined { (self.frame % 64) as f32 } else { 0.0 }
    }

    /// Forgets the last frame, after drawing without this renderer.
    pub fn forget(&mut self) {
        self.valid = false;
        self.prev = None;
    }

    /// Starts a frame. Returns the matrix with this frame's jitter, that of the last frame, and
    /// whether that frame can be read.
    pub fn begin(&mut self, queue: &wgpu::Queue, q: &Quality, v: &View) -> (Mat4, Mat4, bool) {
        self.frame = self.frame.wrapping_add(1);
        let forward = |m: &Mat4| m.row(3).xyz().normalize_or_zero();
        let cut = self.prev.as_ref().map_or(true, |(vp, eye, scene)| *scene != v.scene || eye.distance_squared(v.eye) > 36.0 || forward(vp).dot(forward(&v.view_proj)) < 0.80);
        self.valid &= !cut;
        let prev = self.prev.filter(|_| !cut).map_or(v.view_proj, |p| p.0);
        self.prev = Some((v.view_proj, v.eye, v.scene));

        let (w, h) = (self.drawn.0 as f32, self.drawn.1 as f32);
        let taa = q.uses_taa();
        let n = self.frame % JITTERS + 1;
        self.jitter = if taa { [halton(n, 2) - 0.5, halton(n, 3) - 0.5] } else { [0.0; 2] };
        // Pixels go down and clip space goes up
        let shift = Mat4::from_translation(Vec3::new(self.jitter[0] * 2.0 / w, -self.jitter[1] * 2.0 / h, 0.0));

        let inverse = v.view_proj.inverse();
        let ray = |x: f32, y: f32| {
            let p = inverse.project_point3(Vec3::new(x, y, 0.5)) - v.eye;
            p / v.view_proj.row(3).xyz().dot(p)
        };
        let (corner, right, down) = (ray(-1.0, 1.0), ray(1.0, 1.0), ray(-1.0, -1.0));
        let [a, b] = depth_to_meters(v.view_proj);
        let near = b / (0.0 - a);
        let made = self.images().needs.drawn;
        let (iw, ih) = (made.0 as f32, made.1 as f32);
        let kept = q.keeps_history();
        let cot = v.view_proj.row(1).xyz().length();
        let levels = self.images().needs.bloom;
        let put = |v: Vec3, w: f32| v.extend(w).to_array();
        let uniform = Uniform {
            view_proj: v.view_proj.to_cols_array_2d(),
            prev_view_proj: prev.to_cols_array_2d(),
            light_view_proj: v.light_view_proj.to_cols_array_2d(),
            far_light_view_proj: v.far_light_view_proj.unwrap_or(Mat4::IDENTITY).to_cols_array_2d(),
            eye: put(v.eye, v.time),
            sun: put(v.sun_dir, 0.9),
            sun_color: put(v.sun_color.into(), (self.images().needs.velocity && self.valid) as u32 as f32),
            ray: put(corner, v.far_light_view_proj.is_some() as u32 as f32),
            ray_x: put(right - corner, q.gamma.clamp(0.75, 1.35)),
            ray_y: put(down - corner, 0.0),
            size: [w, h, self.screen.0 as f32, self.screen.1 as f32],
            texel: [1.0 / iw, 1.0 / ih, if kept { 1.0 } else { w / iw }, if kept { 1.0 } else { h / ih }],
            depth: [a, b, cot * h * 0.25, self.turn_count(taa)],
            // The hands and the weapon are only near in first person, which sees from closer.
            jitter: [self.jitter[0], self.jitter[1], self.valid as u32 as f32, if near < 0.3 { 0.9 } else { 0.0 }],
            q0: [q.ao_taps as f32, q.contact_shadows as u32 as f32, q.light_shafts as f32, q.motion_blur],
            q1: [q.sharpen, if levels == 0 { 0.0 } else { 0.95 / levels as f32 }, q.vignette, q.grain],
            q2: [q.tonemap as u32 as f32, q.exposure, q.contrast, q.saturation],
            q3: [taa as u32 as f32, (self.images().needs.shafts && !v.plain) as u32 as f32, (q.render_scale >= 0.85) as u32 as f32, (q.render_scale > 1.01) as u32 as f32],
            q4: [(q.aa == AaMode::Fxaa) as u32 as f32, q.halation, q.color_grade as u32 as f32, q.auto_exposure as u32 as f32],
            q5: [q.gi_mode as u32 as f32, q.skylighting as u32 as f32, (q.heat_haze && !v.plain) as u32 as f32, if v.plain { 0.0 } else if q.world_gi { 2.0 } else { 1.0 }],
            flash_pos: v.flash_pos,
            flash_dir: v.flash_dir,
            heat: v.heat,
        };
        queue.write_buffer(&self.buffer, 0, crate::uploads::payload(crate::uploads::Kind::Buffer, bytemuck::bytes_of(&uniform)));
        (shift * v.view_proj, prev, self.valid)
    }

    /// Draws the sky around the scene with `pipeline` (`fs_sky_image`) and makes it rougher level by level.
    pub fn draw_sky(&mut self, encoder: &mut wgpu::CommandEncoder, pipeline: &wgpu::RenderPipeline, scene: &wgpu::BindGroup, light: &[[f32; 4]; 5]) {
        let sky = self.sky.as_mut().expect("made by prepare");
        if !sky.is_old(light) {
            return;
        }
        let p = self.pipelines.as_ref().expect("made by prepare");
        drop(pass(encoder, "sky_image", &sky.mips[0], pipeline, scene, None, None, true));
        for (i, input) in sky.inputs.iter().enumerate() {
            drop(pass(encoder, "sky_blur", &sky.mips[i + 1], &p.sky_blur, input, None, None, true));
        }
    }

    /// Half-resolution depth pass (run before world-GI compute and SSILVB occlusion).
    pub fn draw_half_depth(&self, encoder: &mut wgpu::CommandEncoder, timer: Option<&GpuTimer>) {
        let (i, p) = (self.images(), self.pipelines.as_ref().expect("made by prepare"));
        let (Some(half_depth), Some(input)) = (&i.views.half_depth, &i.half_depth_in) else { return };
        let area = Some(half(self.drawn));
        let time = |first, last| timer.and_then(|t| t.span(8, first, last));
        drop(pass(encoder, "half_depth", half_depth, &p.half_depth, input, area, time(true, !i.needs.light), true));
    }

    /// SSILVB bitmask AO + SSGI + World-GI bilateral merge + Skylighting + contact shadows.
    pub fn draw_occlusion(&self, encoder: &mut wgpu::CommandEncoder, timer: Option<&GpuTimer>) {
        let (i, p) = (self.images(), self.pipelines.as_ref().expect("made by prepare"));
        let area = Some(half(self.drawn));
        let time = |first, last| timer.and_then(|t| t.span(8, first, last));
        if let (Some(light), Some(blur_in)) = (&i.views.light, &i.occlusion_blur_in) {
            let [first, blur] = p.occlusion[i.needs.gi as usize].as_ref().expect("made by prepare");
            let targets = |k: usize| [Some(&light[k]), i.views.gi.as_ref().map(|g| &g[k])];
            drop(pass_mrt(encoder, "occlusion", targets(0), first, &i.occlusion_in[self.turn()], area, None));
            drop(pass_mrt(encoder, "occlusion_blur", targets(1), blur, blur_in, area, time(false, true)));
        }
    }

    pub fn draw_shafts(&self, encoder: &mut wgpu::CommandEncoder, timer: Option<&GpuTimer>) {
        let (i, p) = (self.images(), self.pipelines.as_ref().expect("made by prepare"));
        let (Some(shafts), Some(blur_in)) = (&i.views.shafts, &i.shafts_blur_in) else { return };
        // They are soft: a quarter of the side is enough.
        let area = Some(half(half(self.drawn)));
        let time = |first, last| timer.and_then(|t| t.span(9, first, last));
        drop(pass(encoder, "shafts", &shafts[0], &p.shafts, &i.shafts_in, area, time(true, false), true));
        drop(pass(encoder, "shafts_blur", &shafts[1], &p.shafts_blur, blur_in, area, time(false, true), true));
    }

    /// Joins the frames and makes the bloom.
    pub fn draw_resolve(&mut self, encoder: &mut wgpu::CommandEncoder, timer: Option<&GpuTimer>) {
        let (i, p) = (self.images.as_ref().expect("made by prepare"), self.pipelines.as_ref().expect("made by prepare"));
        let kept = i.needs.history;
        let turn = (self.frame & 1) as usize;
        if let Some(target) = i.history(turn) {
            let slot = turn.min(i.history_mips.len().saturating_sub(1));
            let mip0 = i.history_mips.get(slot).and_then(|m| m.first()).unwrap_or(target);
            drop(pass(encoder, "resolve", mip0, &p.resolve, &i.resolve_in[turn], None, timer.and_then(|t| t.span(10, true, true)), true));
            if let (Some(mips), Some(downs)) = (i.history_mips.get(slot), i.history_down_in.get(slot)) {
                for (m, input) in downs.iter().enumerate() {
                    drop(pass(encoder, "history_mip", &mips[m + 1], &p.history_down, input, None, None, true));
                }
            }
            self.valid = true;
        }
        let levels = i.needs.bloom;
        let time = |first, last| timer.and_then(|t| t.span(11, first, last));
        for k in 0..levels {
            let (pipe, input) = match k {
                0 => (if levels <= 4 { &p.first_quarter } else { &p.first_half }, &i.first_in[if kept { turn } else { 2 }]),
                _ => (&p.down, &i.down_in[k - 1]),
            };
            drop(pass(encoder, "bloom_down", &i.views.bloom[k], pipe, input, None, time(k == 0, levels == 1), true));
        }
        for k in (0..levels.saturating_sub(1)).rev() {
            drop(pass(encoder, "bloom_up", &i.views.bloom[k], &p.up, &i.up_in[k], None, time(false, k == 0), false));
        }
        if !kept {
            // Motion blur only needs the matrices.
            self.valid = true;
        }
    }

    /// Draws the finished image and returns the open pass, for the HUD.
    pub fn composite<'e>(&self, encoder: &'e mut wgpu::CommandEncoder, target: &wgpu::TextureView, timer: Option<&GpuTimer>) -> wgpu::RenderPass<'e> {
        let (i, p) = (self.images(), self.pipelines.as_ref().expect("made by prepare"));
        let source = if i.needs.history { self.turn() } else { 2 };
        pass(encoder, "composite", target, &p.composite, &i.composite_in[source], None, timer.and_then(|t| t.writes(6)), true)
    }
}

#[allow(clippy::too_many_arguments)]
fn pass<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    label: &str,
    target: &wgpu::TextureView,
    pipeline: &wgpu::RenderPipeline,
    input: &wgpu::BindGroup,
    area: Option<(u32, u32)>,
    timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'_>>,
    clear: bool,
) -> wgpu::RenderPass<'e> {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            resolve_target: None,
            ops: wgpu::Operations { load: if clear { wgpu::LoadOp::Clear(wgpu::Color::BLACK) } else { wgpu::LoadOp::Load }, store: wgpu::StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        timestamp_writes,
        occlusion_query_set: None,
    });
    if let Some((w, h)) = area {
        pass.set_viewport(0.0, 0.0, w as f32, h as f32, 0.0, 1.0);
    }
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, input, &[]);
    pass.draw(0..3, 0..1);
    pass
}

fn pass_mrt<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    label: &str,
    targets: [Option<&wgpu::TextureView>; 2],
    pipeline: &wgpu::RenderPipeline,
    input: &wgpu::BindGroup,
    area: Option<(u32, u32)>,
    timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'_>>,
) -> wgpu::RenderPass<'e> {
    let count = targets.iter().flatten().count();
    let attachments = targets.map(|view| {
        view.map(|view| wgpu::RenderPassColorAttachment {
            view,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
        })
    });
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &attachments[..count],
        depth_stencil_attachment: None,
        timestamp_writes,
        occlusion_query_set: None,
    });
    if let Some((w, h)) = area {
        pass.set_viewport(0.0, 0.0, w as f32, h as f32, 0.0, 1.0);
    }
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, input, &[]);
    pass.draw(0..3, 0..1);
    pass
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shader_is_valid_and_agrees_with_the_code() {
        let source = wgsl!("post.wgsl");
        shaders::validate(&source).unwrap_or_else(|e| panic!("{e}"));
        assert!(wgsl!("sky.wgsl").contains(&format!("pos.xy / {SKY_SIZE}.0")));
        assert!(wgsl!("common.wgsl").contains(&format!("SKY_MIPS: f32 = {}.0", SKY_MIPS - 1)));
        assert_eq!(std::mem::size_of::<Uniform>() % 16, 0);
    }

    #[test]
    fn depth_turns_into_meters_along_the_view() {
        let view = Mat4::look_at_rh(Vec3::new(3.0, 9.0, -4.0), Vec3::new(-7.0, 1.0, 20.0), Vec3::Y);
        for (near, far) in [(0.08, 220.0), (0.5, 900.0)] {
            let vp = Mat4::perspective_rh(0.8, 1.7, near, far) * view;
            let [a, b] = depth_to_meters(vp);
            for z in [near, 1.0, 13.0, 150.0] {
                let p = view.inverse().transform_point3(Vec3::new(0.3 * z, -0.2 * z, -z));
                let depth = vp.project_point3(p).z;
                assert!((b / (depth - a) - z).abs() < 0.02 * z, "{z}");
            }
        }
    }

    #[test]
    fn half_of_the_image_is_always_whole() {
        for w in 600..700 {
            let (a, b) = scaled((w, w - 200), 0.67);
            assert!(a % 2 == 0 && b % 2 == 0 && half((a, b)) == (a / 2, b / 2));
        }
        assert_eq!(scaled((1920, 1080), 1.0), (1920, 1080));
    }

    /// Bytes of the images of a preset at 1280x720, on hardware with the compact color format.
    fn bytes(q: &Quality, screen: (u32, u32)) -> u64 {
        let needs = Needs::new(q, screen, scaled(screen, q.render_scale));
        let mut pool = TargetPool::default();
        pool.arrange(&Set::wanted(&needs, wgpu::TextureFormat::Rg11b10Ufloat).list(), |_| ());
        pool.bytes()
    }

    #[test]
    fn passes_that_do_not_overlap_share_their_images() {
        let screen = (1280, 720);
        let sum = |q: &Quality| -> u64 {
            let needs = Needs::new(q, screen, scaled(screen, q.render_scale));
            Set::wanted(&needs, wgpu::TextureFormat::Rg11b10Ufloat).list().iter().map(|r| r.key.bytes()).sum()
        };
        // The first level of the glow goes in an image of the indirect light, and the second in one of the shafts when shafts are active.
        let high_shafts = Quality { volumetric_fog: FroxelMode::Off, ..Quality::high() };
        assert_eq!(sum(&high_shafts) - bytes(&high_shafts, screen), (640 * 360 + 320 * 180) * 4);
        assert_eq!(sum(&Quality::high()) - bytes(&Quality::high(), screen), (640 * 360) * 4);
        assert!(bytes(&Quality::medium(), screen) < bytes(&Quality::high(), screen));
        assert!(bytes(&Quality::low(), screen) < bytes(&Quality::medium(), screen));
    }

    #[test]
    fn a_frame_that_is_not_joined_keeps_one_history_or_none() {
        let count = |q: Quality| Set::wanted(&Needs::new(&q, (1280, 720), (1280, 720)), HISTORY_FORMAT).history.len();
        let still = Quality { aa: AaMode::Off, taa: false, ..Quality::medium() };
        assert_eq!(count(Quality::medium()), 2);
        assert_eq!(count(still), 1);
        assert_eq!(count(Quality { reflections: 0, ..still }), 0);
        // Velocity target is allocated only when object_velocity is enabled and TAA or motion blur is on.
        let has_vel = |q: Quality| Set::wanted(&Needs::new(&q, (1280, 720), (1280, 720)), HISTORY_FORMAT).velocity.is_some();
        assert!(!has_vel(Quality::default()));
        assert!(!has_vel(Quality::classic_ultra()));
        assert!(has_vel(Quality::low()));
        assert!(has_vel(Quality::high()));
        assert!(!has_vel(Quality { aa: AaMode::Off, taa: false, motion_blur: 0.0, ..Quality::high() }));
    }
}
