use std::sync::Arc;

#[path = "scene_dump.rs"]
mod scene_dump;

use glam::{Mat4, Vec2, Vec3};
use wgpu::util::StagingBelt;

use crate::shaders::{self, shader_file};
use crate::shaders::wgsl;

use crate::gpu_timer::GpuTimer;
use crate::post::{self, Post};
use crate::quality::{Governor, Quality};
use winit::window::Window;

use crate::decals::{Decal, DecalRenderer};
use crate::smoke::{Plume, SmokeRenderer, SmokeSheet};
use crate::geometry::{GeometryArena, GpuMesh};
use crate::gi::{EnvProbe, GiOccluder, GiView, WorldGi, MAX_ENV_PROBES, MAX_GI_OCCLUDERS};
use crate::impostors::ImpostorBank;
use crate::ocean::{OceanConfig, OceanFft, WaterBody, WaterBodyUniform, WaterPalette, MAX_WATER_BODIES};
use crate::particles::{GpuParticles, ParticleBurst};
use crate::characters::{Characters, Frame, Targets, BONES};
use crate::content::{fragment_stage, CharacterIndex, Content, Creature, CreatureIndex, Rig};
use crate::lighting::SceneLook;
use crate::lights::{
    AreaLight, FroxelView, LocalLights, LocalLightsUniform, SpotLight, LIGHT_DATA_TEXELS,
    MAX_AREA_LIGHTS, MAX_LOCAL_POINT_LIGHTS, MAX_SPOT_LIGHTS, TILE_SIZE,
};
use crate::math::Frustum;
use crate::targets::{TargetInfo, TargetKey, TargetPool, TargetRequest, WHOLE_FRAME};
use crate::textures::ProceduralTextures;
use crate::mesh::{Lod, MeshKind, OptimizedMesh, MAX_LODS};
use crate::occlusion::RoomPortal;
use crate::types::{
    AtmosphereFx, GraphicsMode, HudVertex, InstanceRaw, MeshIndex, RenderStats, SceneUniform, Sprite, VelocityInstance, Vertex, CreatureInstance, MAX_CAPSULES, MAX_FOLIAGE_BLASTS, MAX_POINT_LIGHTS, MAT_RIPPLE, MAT_ROCK, MAT_SEABED, MAT_TERRAIN, MAT_WATER,
};

const SHADOW_MAP_SIZE: u32 = 1024;
const SHADOW_HALF_EXTENT: f32 = 42.0;
/// The shadow box follows the camera target in steps of this size, so static casters can be cached.
const SHADOW_CELL: f32 = 4.0;
/// Height of the shadow box center.
const SHADOW_CENTER_Y: f32 = 1.0;
const SHADOW_DIST: f32 = 65.0;
const SHADOW_NEAR: f32 = 1.0;
const SHADOW_FAR: f32 = 140.0;
/// Second shadow map of the advanced renderer, only with what never moves.
const FAR_SHADOW_SIZE: u32 = 2048;
const FAR_SHADOW: ShadowBox = ShadowBox { half: 170.0, cell: 16.0, dist: 260.0, far: 620.0 };
const NEAR_SHADOW: ShadowBox = ShadowBox { half: SHADOW_HALF_EXTENT, cell: SHADOW_CELL, dist: SHADOW_DIST, far: SHADOW_FAR };
/// Smaller casters are lost in the far shadow map.
const MIN_FAR_CASTER_RADIUS: f32 = 1.1;
/// Buckets of instances: every level with the full shader, then every level with the cheap one.
const BUCKETS: usize = MAX_LODS * 2;

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// About 2 mm of depth resolution over the shadow box.
const SHADOW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth16Unorm;
const INITIAL_INSTANCE_CAPACITY: usize = 1024;
const INITIAL_CREATURE_CAPACITY: usize = 512;
/// Beyond this distance creatures switch to their low-poly mesh (TOASTER, PHOTOREAL).
const CREATURE_LOD_DIST: [f32; 2] = [15.0, 24.0];
/// Textured characters (TOASTER, PHOTOREAL): distances where the 35% and the 10% mesh take over.
const CHARACTER_LOD_DIST: [[f32; 2]; 2] = [[6.0, 18.0], [14.0, 55.0]];
/// Largest on-screen deviation a detail level may introduce, in pixels (TOASTER, PHOTOREAL).
const LOD_ERROR_PX: [f32; 2] = [1.5, 0.8];
/// Instances whose bounding radius covers less than this fraction of the distance are skipped
/// (about 3 px at 720p).
const MIN_ANGULAR_RADIUS: f32 = 0.009;
/// Nothing under this height receives a shadow. Keep the terrain above it.
pub const GROUND_FLOOR: f32 = -0.2;
/// Reach of the shadow filter around the exact shadow of a caster.
const SHADOW_FILTER_MARGIN: f32 = 0.25;
/// Pebbles and small debris do not cast shadows: they are thinner than a few shadow texels.
const MIN_CASTER_RADIUS: f32 = 0.60;
const INITIAL_HUD_VERTEX_CAPACITY: usize = 1024;
/// Soft sprites per frame; the ones submitted later are dropped.
pub const MAX_SPRITES: usize = 1024;
/// Holds a typical frame of instances, HUD vertices and the scene uniform.
const UPLOAD_CHUNK_SIZE: u64 = 256 * 1024;

/// Part of the world that a shadow map covers, in meters.
#[derive(Copy, Clone)]
struct ShadowBox {
    half: f32,
    /// The box moves in steps of this size.
    cell: f32,
    dist: f32,
    far: f32,
}

/// What the advanced renderer adds to the pipelines of a scene.
struct WaterRefraction {
    analytic: wgpu::RenderPipeline,
    fft: wgpu::RenderPipeline,
    empty_group: wgpu::BindGroup,
    inputs: wgpu::BindGroupLayout,
    snapshot: Option<OpaqueWaterSource>,
}

struct OpaqueWaterSource {
    color: wgpu::Texture,
    depth: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
}

struct Advanced {
    near: ScenePipelines,
    /// Without sky, water nor sprites, which are the ones of `near`.
    far: ScenePipelines,
    depth: DepthPipelines,
    velocity: VelocityPipelines,
    sky_image: wgpu::RenderPipeline,
    water_fft: wgpu::RenderPipeline,
}

/// Depth of the whole scene, before it is shaded.
struct DepthPipelines {
    statics: wgpu::RenderPipeline,
    /// One per rig.
    creatures: Vec<wgpu::RenderPipeline>,
}

/// Per-object velocity delta (`Rg16Float`) pipelines for moving actors.
struct VelocityPipelines {
    statics: wgpu::RenderPipeline,
    /// One per rig.
    creatures: Vec<wgpu::RenderPipeline>,
}

/// Shaders of a mode: `FX` and `FAR` in common.wgsl.
#[derive(Copy, Clone, PartialEq)]
pub(crate) enum Shading {
    Plain,
    Near,
    Far,
}

impl Shading {
    pub(crate) fn constants(self) -> std::collections::HashMap<String, f64> {
        match self {
            Self::Plain => Default::default(),
            _ => [("FX".to_string(), 1.0), ("FAR".to_string(), (self == Self::Far) as u32 as f64)].into(),
        }
    }
}

/// Images of TOASTER and of the plain PHOTOREAL.
struct PlainImages {
    size: (u32, u32),
    /// Whether the culling on the GPU can read the depth.
    readable: bool,
    depth: wgpu::TextureView,
    /// Only in PHOTOREAL: TOASTER draws straight to the screen.
    bloom: Option<BloomResources>,
}

struct BloomResources {
    hdr_view: wgpu::TextureView,
    bloom_a_view: wgpu::TextureView,
    bloom_b_view: wgpu::TextureView,
    bright_bg: wgpu::BindGroup,
    blur_h_bg: wgpu::BindGroup,
    blur_v_bg: wgpu::BindGroup,
    composite_bg: wgpu::BindGroup,
}

/// Bits of `Renderer::skip`. `pixels` shrinks the scissor to one pixel: only vertex work is left.
/// `prepass` and `order` keep the image and only turn the optimization off.
pub const SKIP_NAMES: [&str; 9] = ["terrain", "grass", "props", "characters", "creatures", "sky", "pixels", "prepass", "order"];

/// Milliseconds spent on the CPU in the steps of `render` that can block.
#[derive(Copy, Clone, Debug, Default)]
pub struct FrameTimings {
    /// `acquire`: waiting for the GPU or the display.
    pub acquire: f32,
    pub encode: f32,
    pub submit: f32,
    pub present: f32,
}

#[derive(Copy, Clone, Debug)]
struct DrawBatch {
    mesh_idx: usize,
    lod: usize,
    start: u32,
    end: u32,
}

fn lap(since: web_time::Instant) -> f32 {
    since.elapsed().as_secs_f32() * 1000.0
}

/// Coarsest level whose error stays within the allowed one (squared, in mesh units).
fn pick_lod(lods: &[Lod], max_error_sq: f32) -> usize {
    lods.iter().rposition(|l| l.error * l.error <= max_error_sq).unwrap_or(0)
}

/// Forward pipelines of one graphics mode (static meshes, creatures, sky).
pub struct ScenePipelines {
    statics: wgpu::RenderPipeline,
    /// Only in PHOTOREAL, where shading a hidden pixel costs more than drawing the geometry twice.
    prepass: Option<PrepassPipelines>,
    /// One per rig.
    creatures: Vec<wgpu::RenderPipeline>,
    sky: wgpu::RenderPipeline,
    /// Blends over the opaque scene, without writing depth.
    water: wgpu::RenderPipeline,
    /// Soft smoke and fire, after the water.
    sprites: wgpu::RenderPipeline,
}

struct PrepassPipelines {
    depth: wgpu::RenderPipeline,
    /// `statics` that also accepts the depth the prepass left.
    shade: wgpu::RenderPipeline,
}

/// What a geometry pipeline draws.
#[derive(Copy, Clone, PartialEq)]
enum Stage {
    Shadow,
    Opaque,
    /// Writes depth and no color.
    DepthPrepass,
    /// The same in a pass without color.
    DepthOnly,
    /// Shades what the prepass left visible.
    AfterPrepass,
    /// Blends over the opaque scene without writing depth.
    Water,
}

/// Writes per-frame data through the staging belt, which reuses its mapped chunks.
const MAX_WATER_RIPPLES: usize = 16;
const WATER_BODY_BYTES: usize = std::mem::size_of::<WaterBodyUniform>() * MAX_WATER_BODIES;

struct Uploader<'a> {
    belt: &'a mut StagingBelt,
    device: &'a wgpu::Device,
    encoder: &'a mut wgpu::CommandEncoder,
}

impl Uploader<'_> {
    /// Fills the start of `target` with `parts` back to back, `len` items in total.
    fn write<'p, T: bytemuck::Pod>(&mut self, target: &wgpu::Buffer, len: usize, parts: impl IntoIterator<Item = &'p [T]>) {
        self.write_at(target, 0, len, parts);
    }

    fn write_at<'p, T: bytemuck::Pod>(&mut self, target: &wgpu::Buffer, offset: u64, len: usize, parts: impl IntoIterator<Item = &'p [T]>) {
        let Some(size) = wgpu::BufferSize::new((len * std::mem::size_of::<T>()) as u64) else {
            return;
        };
        crate::uploads::record(crate::uploads::Kind::Staging, size.get());
        let mut view = self.belt.write_buffer(self.encoder, target, offset, size, self.device);
        let mut at = 0;
        for part in parts {
            let bytes: &[u8] = bytemuck::cast_slice(part);
            view[at..at + bytes.len()].copy_from_slice(bytes);
            at += bytes.len();
        }
    }
}

/// GPU-animated creature batch (32 bytes per creature). Near creatures use the detailed mesh;
/// far ones use the levels of the LOD mesh, and casters its shadow level. One buffer:
/// `[near | far levels | shadow]`.
struct CreatureBatch {
    rig: usize,
    label: &'static str,
    mesh_near: usize,
    mesh_far: usize,
    near: Vec<CreatureInstance>,
    far: [Vec<CreatureInstance>; BUCKETS],
    shadow: Vec<CreatureInstance>,
    buffer: wgpu::Buffer,
    capacity: usize,
    vel_near_curr: Vec<CreatureInstance>,
    vel_near_prev: Vec<CreatureInstance>,
    vel_far_curr: [Vec<CreatureInstance>; MAX_LODS],
    vel_far_prev: [Vec<CreatureInstance>; MAX_LODS],
    vel_curr_buf: Option<wgpu::Buffer>,
    vel_prev_buf: Option<wgpu::Buffer>,
    vel_capacity: usize,
}

impl CreatureBatch {
    fn new(device: &wgpu::Device, creature: &Creature) -> Self {
        let cap = INITIAL_CREATURE_CAPACITY;
        Self {
            rig: creature.rig,
            label: creature.label,
            mesh_near: creature.near.0,
            mesh_far: creature.far.0,
            near: Vec::with_capacity(cap),
            far: std::array::from_fn(|_| Vec::with_capacity(cap)),
            shadow: Vec::with_capacity(cap),
            buffer: create_creature_buffer(device, creature.label, cap),
            capacity: cap,
            vel_near_curr: Vec::new(),
            vel_near_prev: Vec::new(),
            vel_far_curr: std::array::from_fn(|_| Vec::new()),
            vel_far_prev: std::array::from_fn(|_| Vec::new()),
            vel_curr_buf: None,
            vel_prev_buf: None,
            vel_capacity: 0,
        }
    }

    fn clear(&mut self) {
        self.near.clear();
        self.far.iter_mut().for_each(Vec::clear);
        self.shadow.clear();
        self.vel_near_curr.clear();
        self.vel_near_prev.clear();
        self.vel_far_curr.iter_mut().for_each(Vec::clear);
        self.vel_far_prev.iter_mut().for_each(Vec::clear);
    }

    fn vel_len(&self) -> usize {
        self.vel_near_curr.len() + self.vel_far_curr.iter().map(Vec::len).sum::<usize>()
    }

    fn visible(&self) -> u32 {
        (self.near.len() + self.far.iter().map(Vec::len).sum::<usize>()) as u32
    }

    fn upload(&mut self, uploader: &mut Uploader<'_>) {
        let len = self.visible() as usize + self.shadow.len();
        if len > self.capacity {
            self.capacity = len.max(self.capacity * 2).next_power_of_two();
            self.buffer = create_creature_buffer(uploader.device, self.label, self.capacity);
        }
        let parts = std::iter::once(&self.near).chain(&self.far).chain(std::iter::once(&self.shadow));
        uploader.write(&self.buffer, len, parts.map(Vec::as_slice));
        let vlen = self.vel_len();
        if vlen > 0 {
            if vlen > self.vel_capacity {
                self.vel_capacity = vlen.max(64).next_power_of_two();
                self.vel_curr_buf = Some(create_creature_buffer(uploader.device, "creature_vel_curr", self.vel_capacity));
                self.vel_prev_buf = Some(create_creature_buffer(uploader.device, "creature_vel_prev", self.vel_capacity));
            }
            let curr_parts = std::iter::once(&self.vel_near_curr).chain(&self.vel_far_curr);
            let prev_parts = std::iter::once(&self.vel_near_prev).chain(&self.vel_far_prev);
            uploader.write(self.vel_curr_buf.as_ref().unwrap(), vlen, curr_parts.map(Vec::as_slice));
            uploader.write(self.vel_prev_buf.as_ref().unwrap(), vlen, prev_parts.map(Vec::as_slice));
        }
    }

    fn draw_velocity(&self, pass: &mut wgpu::RenderPass<'_>, arena: &GeometryArena, pipeline: &wgpu::RenderPipeline) -> (u32, u32) {
        let (Some(curr_buf), Some(prev_buf)) = (&self.vel_curr_buf, &self.vel_prev_buf) else {
            return (0, 0);
        };
        if self.vel_len() == 0 {
            return (0, 0);
        }
        let near = &arena.meshes[self.mesh_near];
        let far = &arena.meshes[self.mesh_far];
        let mut start = self.vel_near_curr.len() as u32;
        let levels = self.vel_far_curr.iter().enumerate().map(|(i, bucket)| {
            let range = start..start + bucket.len() as u32;
            start = range.end;
            (far, far.lods[i.min(far.lods.len() - 1)].range.clone(), range)
        });
        let detailed = (near, near.lods[0].range.clone(), 0..self.vel_near_curr.len() as u32);
        let (mut draws, mut tris) = (0, 0);
        for (mesh, indices, instances) in std::iter::once(detailed).chain(levels) {
            if instances.is_empty() {
                continue;
            }
            if draws == 0 {
                pass.set_pipeline(pipeline);
                pass.set_vertex_buffer(1, curr_buf.slice(..));
                pass.set_vertex_buffer(2, prev_buf.slice(..));
            }
            tris += indices.len() as u32 / 3 * instances.len() as u32;
            arena.draw(pass, mesh, indices, instances);
            draws += 1;
        }
        (draws, tris)
    }

    /// Returns (draw calls, triangles).
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, arena: &GeometryArena, pipeline: &wgpu::RenderPipeline, cheap: &wgpu::RenderPipeline) -> (u32, u32) {
        let near = &arena.meshes[self.mesh_near];
        let far = &arena.meshes[self.mesh_far];
        let mut start = self.near.len() as u32;
        let mut levels = self.far.iter().enumerate().map(|(i, bucket)| {
            let range = start..start + bucket.len() as u32;
            start = range.end;
            // Buckets of levels that the mesh lacks are empty.
            (far, far.lods[(i % MAX_LODS).min(far.lods.len() - 1)].range.clone(), range)
        });
        let detailed = (near, near.lods[0].range.clone(), 0..self.near.len() as u32);
        let a = self.draw_ranges(pass, arena, pipeline, std::iter::once(detailed).chain(levels.by_ref().take(MAX_LODS)));
        let b = self.draw_ranges(pass, arena, cheap, levels);
        (a.0 + b.0, a.1 + b.1)
    }

    fn draw_shadow(&self, pass: &mut wgpu::RenderPass<'_>, arena: &GeometryArena, pipeline: &wgpu::RenderPipeline) -> (u32, u32) {
        let start = self.visible();
        let far = &arena.meshes[self.mesh_far];
        let casters = (far, far.shadow.clone(), start..start + self.shadow.len() as u32);
        self.draw_ranges(pass, arena, pipeline, std::iter::once(casters))
    }

    fn draw_ranges<'a>(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        arena: &GeometryArena,
        pipeline: &wgpu::RenderPipeline,
        ranges: impl Iterator<Item = (&'a GpuMesh, std::ops::Range<u32>, std::ops::Range<u32>)>,
    ) -> (u32, u32) {
        let (mut draws, mut tris) = (0, 0);
        for (mesh, indices, instances) in ranges {
            if instances.is_empty() {
                continue;
            }
            if draws == 0 {
                pass.set_pipeline(pipeline);
                pass.set_vertex_buffer(1, self.buffer.slice(..));
            }
            tris += indices.len() as u32 / 3 * instances.len() as u32;
            arena.draw(pass, mesh, indices, instances);
            draws += 1;
        }
        (draws, tris)
    }
}

/// Cached depth of the static casters.
struct StaticShadow {
    view: wgpu::TextureView,
    size: u32,
    restore_pipeline: wgpu::RenderPipeline,
    restore_input: wgpu::BindGroup,
}

/// Start-up settings of the renderer.
#[derive(Clone, Debug)]
pub struct Options {
    /// Size in pixels when there is no window to take it from.
    pub size: (u32, u32),
    /// `false` uncaps the frame rate, for benchmarks.
    pub vsync: bool,
    /// Measures every GPU pass (`Renderer::gpu_timer`).
    pub gpu_timing: bool,
    /// Folder with replacements for the embedded WGSL files.
    pub shader_dir: Option<String>,
    /// Makes materials and the pipelines of PHOTOREAL when they are first used. Starts sooner,
    /// and pauses for a moment on that first use.
    pub lazy: bool,
    /// Keeps the material textures in BC7, a quarter of the memory, where the GPU reads it. The
    /// normals stay in RGBA8 for PHOTOREAL without the advanced renderer, to look exactly the same.
    /// Off in browsers, which would compress them in a single thread.
    pub compress_textures: bool,
    /// Folder where the compressed textures are kept: making them takes a few seconds of processor.
    pub texture_cache: Option<std::path::PathBuf>,
}

impl Default for Options {
    fn default() -> Self {
        Self { size: (1280, 720), vsync: true, gpu_timing: false, shader_dir: None, lazy: false, compress_textures: cfg!(not(target_arch = "wasm32")), texture_cache: None }
    }
}

pub struct Renderer {
    /// Swapchain image of the current frame, from `acquire` until `render` presents it.
    frame: Option<wgpu::SurfaceTexture>,
    /// The last two submissions, oldest first.
    submitted: [Option<wgpu::SubmissionIndex>; 2],
    surface: Option<wgpu::Surface<'static>>,
    offscreen: Option<wgpu::Texture>,
    /// Image of the frames that are not for the window, and whether the next ones are of those.
    apart: Option<wgpu::Texture>,
    draws_apart: bool,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    present_modes: Vec<wgpu::PresentMode>,
    /// Debug console: write the next presented frame to this PNG path.
    pub screenshot_request: Option<std::path::PathBuf>,
    /// Debug console: export the next frame to this folder (see `scene_dump.rs`).
    pub dump_request: Option<(std::path::PathBuf, Vec<OptimizedMesh>)>,
    dump_all: Vec<(usize, InstanceRaw)>,
    /// CPU time of the blocking or driver-heavy steps of the last frame.
    pub timings: FrameTimings,
    /// Parts of the main pass left out for cost measurements (console `omit`, see `SKIP_NAMES`).
    pub skip: u32,
    /// Occlusion culling on the GPU, where the adapter can do it.
    hiz: Option<crate::hiz::Hiz>,
    gpu_culling: bool,
    can_cull: bool,
    /// Scene pipelines built from other shader folders, for A/B timing (console `abshaders`).
    pub variants: Vec<[ScenePipelines; 2]>,
    pub variant: Option<usize>,
    hdr_format: wgpu::TextureFormat,
    /// Format that the last color pass writes.
    color_format: wgpu::TextureFormat,
    scene_layout: wgpu::PipelineLayout,
    /// Per-pass GPU times (`--gpu-timing`).
    pub gpu_timer: Option<GpuTimer>,
    can_capture: bool,
    size: (u32, u32),

    // Depth, shadow & offscreen HDR/bloom resources
    /// Images of the renderer in use: the plain one or the advanced one, never both.
    targets: TargetPool,
    plain: Option<PlainImages>,
    shadow_view: wgpu::TextureView,
    /// Depth of the static casters alone, and the draw that starts `shadow_map` from it every
    /// frame. `None` on GL, where static casters are drawn every frame instead.
    static_shadow: Option<StaticShadow>,
    /// Light matrix and scene of the current frame, and those `static_shadow` was drawn with.
    shadow_key: (Mat4, u32),
    static_shadow_key: Option<(Mat4, u32)>,
    /// `Rg11b10Ufloat` where renderable (half the bandwidth), else `Rgba16Float`.
    bloom_bgl: wgpu::BindGroupLayout,
    bloom_sampler: wgpu::Sampler,

    // Shared uniform & bind groups
    uniform: SceneUniform,
    scene_buffer: wgpu::Buffer,
    shadow_bind_group: wgpu::BindGroup,
    scene_bind_group: wgpu::BindGroup,

    // Advanced renderer
    quality: Quality,
    /// Adaptive RAM cache budget (decoupled from GPU presets).
    memory: crate::memory::MemoryBudget,
    /// Jerlov deep-water scatter tint (linear RGB).
    sea_scatter: Option<[f32; 3]>,
    water_buffer: wgpu::Buffer,
    water_refraction: Option<WaterRefraction>,
    can_refract_water: bool,
    water_bodies: Vec<WaterBodyUniform>,
    water_ripples: Vec<[[f32; 4]; 2]>,
    /// Analytical soft shadow capsules queued this frame (`[x, y, z, radius]`).
    capsules: [[f32; 4]; MAX_CAPSULES],
    capsule_dist2: [f32; MAX_CAPSULES],
    capsule_len: usize,
    /// Radial foliage shockwaves queued this frame (`[x, y, z, radius]` + strength).
    foliage_blasts: [[f32; 4]; MAX_FOLIAGE_BLASTS],
    foliage_blast_strength: [f32; MAX_FOLIAGE_BLASTS],
    foliage_blast_len: usize,
    /// Thermal/shockwave distortion sources queued during the frame (`pos, radius, strength`).
    heat_sources: Vec<([f32; 3], f32, f32)>,
    /// Whether this frame uses it.
    advanced: bool,
    post: Post,
    governor: Governor,
    timing: bool,
    watched: bool,
    can_time: bool,
    wetness: f32,
    snow_cover: f32,
    fancy: Option<Advanced>,
    /// They take turns to read the last frame.
    fancy_groups: Option<[wgpu::BindGroup; 2]>,
    scene_bgl: wgpu::BindGroupLayout,
    shadow_bgl: wgpu::BindGroupLayout,
    shadow_sampler: wgpu::Sampler,
    /// Sampler of the materials, with the anisotropy it was made with.
    sharp_sampler: (u16, wgpu::Sampler),
    shadow_size: u32,
    far_shadow: Option<FarShadow>,
    far_shadow_key: Option<(Mat4, u32)>,
    /// Key of this frame, if the far map is on.
    far_key: Option<(Mat4, u32)>,
    far_center: Vec3,
    far_casters: Vec<Vec<InstanceRaw>>,
    /// Smallest instance that is drawn, over its distance.
    min_angle: f32,
    /// Squared distance where the cheap shader takes over.
    detail2: f32,

    // Pipelines
    shadow_pipeline: wgpu::RenderPipeline,
    /// One per rig.
    creature_shadow_pipelines: Vec<wgpu::RenderPipeline>,
    toaster: ScenePipelines,
    /// `None` until it is used, with `Options::lazy`.
    photoreal: Option<ScenePipelines>,
    materials: ProceduralTextures,
    shader_dir: Option<String>,
    bloom_bright_pipeline: wgpu::RenderPipeline,
    bloom_blur_h_pipeline: wgpu::RenderPipeline,
    bloom_blur_v_pipeline: wgpu::RenderPipeline,
    bloom_composite_pipeline: wgpu::RenderPipeline,
    /// The HUD goes into the last color pass: the main one (with depth) in TOASTER, the
    /// composite one in PHOTOREAL.
    hud_toaster_pipeline: wgpu::RenderPipeline,
    hud_photoreal_pipeline: wgpu::RenderPipeline,

    belt: StagingBelt,

    // Uploaded meshes, in the order given to `new`
    arena: GeometryArena,

    // Dynamic instance batching, per mesh and detail level
    pending_instances: Vec<[Vec<InstanceRaw>; BUCKETS]>,
    /// Moving instances with previous-frame transforms for the per-object velocity pass.
    pending_velocity: Vec<[Vec<VelocityInstance>; MAX_LODS]>,
    velocity_batches: Vec<DrawBatch>,
    velocity_buffer: Option<wgpu::Buffer>,
    velocity_capacity: usize,
    /// Moving casters, and static ones gathered only in frames that draw them.
    dynamic_casters: Vec<Vec<InstanceRaw>>,
    static_casters: Vec<Vec<InstanceRaw>>,
    draw_batches: Vec<DrawBatch>,
    shadow_batches: Vec<DrawBatch>,
    instance_buffer: wgpu::Buffer,
    instance_capacity: usize,

    // GPU-animated creatures, in the order of `Content::creatures`
    rigs: Vec<Rig>,
    creatures: Vec<CreatureBatch>,
    characters: Option<Characters>,
    pbr_assets: crate::pbr_asset::PbrAssetRenderer,
    /// Console switch that forces the procedural soldiers.
    pub procedural_soldiers: bool,

    sprites: Vec<Sprite>,
    sprite_buffer: wgpu::Buffer,

    // Dynamic 2D HUD batching
    pub(crate) hud_vertices: Vec<HudVertex>,
    hud_bind_group: wgpu::BindGroup,
    hud_buffer: wgpu::Buffer,
    hud_capacity: usize,

    // Per-frame culling & mode state
    frustum: Frustum,
    camera_pos: Vec3,
    /// Pixels that one radian takes at the center of the picture being drawn.
    pixels_per_radian: f32,
    /// Geometric error allowed per meter of distance (see `LOD_ERROR_PX`).
    lod_slope: f32,
    shadow_center: Vec3,
    sun_dir: Vec3,
    culled_count: u32,
    occlusion: crate::occlusion::Occlusion,
    portal_culler: crate::occlusion::PortalCuller,
    atmosphere_fx: AtmosphereFx,
    assist: bool,
    automatic_surfaces: bool,
    surfaces_left: usize,
    adaptive: crate::occlusion::Adaptive,
    occluded: u32,
    graphics_mode: GraphicsMode,
    clear_color: [f32; 3],
    // Point lights of the frame: [pos, radius, color, intensity] and squared distance to the target.
    lights: [[f32; 8]; MAX_POINT_LIGHTS],
    light_dist2: [f32; MAX_POINT_LIGHTS],
    light_len: usize,
    // Scalable local lighting (SRS 16x16 tiled point lights, LTC area lights, froxel spotlights).
    local_lights: LocalLights,
    local_lights_uniform: LocalLightsUniform,
    light_data_cpu: [[f32; 4]; LIGHT_DATA_TEXELS],
    ext_lights: Vec<[f32; 8]>,
    ext_light_dist2: Vec<f32>,
    area_lights: Vec<AreaLight>,
    area_light_dist2: Vec<f32>,
    spot_lights: Vec<SpotLight>,
    spot_light_dist2: Vec<f32>,
    froxel_view: Option<FroxelView>,
    // World-space SDF GI + spatial-hash radiance cache & staggered local environment probes.
    world_gi: WorldGi,
    gi_occluders: Vec<GiOccluder>,
    gi_occluder_dist2: Vec<f32>,
    gi_view: Option<GiView>,
    env_probes: Vec<EnvProbe>,
    env_probe_dist2: Vec<f32>,
    // 3-cascade GPU JONSWAP/TMA FFT ocean simulation.
    ocean: OceanFft,
    // RAM-cached octahedral impostors, projected decals, and depth-colliding GPU particles.
    impostors: ImpostorBank,
    decals: DecalRenderer,
    smoke: SmokeRenderer,
    gpu_particles: GpuParticles,
}

struct FarShadow {
    view: wgpu::TextureView,
    /// Scene uniform with the matrix of this map in place of the near one.
    uniform: wgpu::Buffer,
    group: wgpu::BindGroup,
}

impl Renderer {
    /// Without a window, frames are drawn to an offscreen image.
    pub async fn new(window: Option<Arc<Window>>, content: &Content<'_>, options: &Options) -> Self {
        let size = window.as_ref().map_or(options.size, |w| w.inner_size().into());
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            // `WGPU_BACKEND=vulkan|dx12|gl` overrides the choice.
            backends: wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY | wgpu::Backends::GL),
            ..Default::default()
        });
        let surface = window.map(|window| instance.create_surface(window).expect("Failed to create wgpu surface"));
        Self::with_surface(&instance, surface, size, content, options).await
    }

    /// Draws to a surface made by the caller, such as a canvas in a browser. `size` is in pixels.
    pub async fn with_surface(instance: &wgpu::Instance, surface: Option<wgpu::Surface<'static>>, size: (u32, u32), content: &Content<'_>, options: &Options) -> Self {
        let meshes = content.meshes;
        let (width, height) = (size.0.max(1), size.1.max(1));

        let adapter = request_adapter_with_fallback(instance, surface.as_ref()).await;
        let info = adapter.get_info();
        println!("[renderer] {} ({:?})", info.name, info.backend);
        // Also used to hold the frame rate (`Quality::target_fps`).
        let timing_features = adapter.features() & wgpu::Features::TIMESTAMP_QUERY;

        let rg11b10 = adapter.features() & wgpu::Features::RG11B10UFLOAT_RENDERABLE;
        let hdr_format = if rg11b10.is_empty() {
            wgpu::TextureFormat::Rgba16Float
        } else {
            wgpu::TextureFormat::Rg11b10Ufloat
        };

        let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
        let can_compute = crate::lights::compute_capable(&adapter);
        let culling = crate::hiz::wanted(&adapter, &limits);
        let (cull_features, limits) = culling.clone().unwrap_or((wgpu::Features::empty(), limits));
        let limits = crate::lights::merge_limits(&adapter, limits);
        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("wiel_engine_device"),
                    // Textured characters need BC; without it soldiers use the procedural models.
                    required_features: cull_features | rg11b10 | timing_features | (adapter.features() & wgpu::Features::TEXTURE_COMPRESSION_BC),
                    required_limits: limits,
                    memory_hints: wgpu::MemoryHints::default(),
                },
                None,
            )
            .await
            .expect("Failed to request wgpu device");

        let surface_caps = surface.as_ref().map(|s| s.get_capabilities(&adapter))
            .unwrap_or_else(|| wgpu::SurfaceCapabilities {
                formats: vec![wgpu::TextureFormat::Rgba8UnormSrgb],
                present_modes: vec![wgpu::PresentMode::Fifo],
                alpha_modes: vec![wgpu::CompositeAlphaMode::Opaque],
                usages: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            });
        let surface_format = surface_caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(surface_caps.formats[0]);
        // Shaders write linear light. A browser canvas has no sRGB format, so its images are seen
        // through an sRGB view.
        let raw_format = surface_format;
        let surface_format = if adapter.get_downlevel_capabilities().flags.contains(wgpu::DownlevelFlags::SURFACE_VIEW_FORMATS) { raw_format.add_srgb_suffix() } else { raw_format };

        let present_modes = surface_caps.present_modes.clone();
        // Without vsync: Immediate > Mailbox > Fifo.
        let novsync = !options.vsync;
        let modes = &surface_caps.present_modes;
        let present_mode = if novsync && modes.contains(&wgpu::PresentMode::Immediate) {
            wgpu::PresentMode::Immediate
        } else if novsync && modes.contains(&wgpu::PresentMode::Mailbox) {
            wgpu::PresentMode::Mailbox
        } else if modes.contains(&wgpu::PresentMode::Fifo) {
            wgpu::PresentMode::Fifo
        } else {
            modes[0]
        };

        // COPY_SRC (when supported) lets the debug console read back screenshots.
        let can_capture = surface_caps.usages.contains(wgpu::TextureUsages::COPY_SRC);
        let surface_usage = if can_capture {
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC
        } else {
            wgpu::TextureUsages::RENDER_ATTACHMENT
        };
        let config = wgpu::SurfaceConfiguration {
            usage: surface_usage,
            format: raw_format,
            width,
            height,
            present_mode,
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: if raw_format == surface_format { vec![] } else { vec![surface_format] },
            desired_maximum_frame_latency: 2,
        };
        let offscreen = configure_target(surface.as_ref(), &device, &config);

        let static_shadow = (info.backend != wgpu::Backend::Gl).then(|| create_static_shadow(&device, SHADOW_MAP_SIZE));
        let shadow_view = create_shadow_map(&device, "shadow_map", SHADOW_MAP_SIZE);
        let mut materials = ProceduralTextures::new(&device, options.lazy, options.compress_textures, options.texture_cache.clone());
        materials.load(used_materials(meshes));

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

        let bloom_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("bloom_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let can_time = !timing_features.is_empty();
        let gpu_timer = (can_time && options.gpu_timing).then(|| GpuTimer::new(&device, &queue));
        let scene_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene_uniform_buffer"),
            size: std::mem::size_of::<SceneUniform>() as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let water_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("water_bodies"),
            size: (WATER_BODY_BYTES + 16 + 32 * MAX_WATER_RIPPLES) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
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

        // Scene bind group (both modes): 0 = SceneUniform, 1 = shadow map, 2 = shadow sampler,
        // 3 = albedo/roughness D2Array, 4 = normal/height D2Array, 5 = filtering sampler
        let scene_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene_bgl"),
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
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // From here on, only for the advanced renderer
                flat_texture(6, true),
                flat_texture(7, false),
                flat_texture(8, true),
                flat_texture(9, true),
                wgpu::BindGroupLayoutEntry {
                    binding: 10,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 11,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                flat_texture(12, false),
                flat_texture(13, true),
                // Scalable local lighting (SRS 16x16 tiles, LTC area LUT, 3D froxel volumetrics).
                wgpu::BindGroupLayoutEntry {
                    binding: 14,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 15,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 16,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 17,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
                flat_texture(18, false),
                wgpu::BindGroupLayoutEntry {
                    binding: 19,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
            ],
        });
        let post = Post::new(&device, &queue, hdr_format);
        let local_lights = LocalLights::new(&device, &queue, can_compute);
        let world_gi = WorldGi::new(&device, can_compute);
        let ocean = OceanFft::new(&device, can_compute);
        let impostors = ImpostorBank::new(meshes.len());
        let decals = DecalRenderer::new(&device);
        let gpu_particles = GpuParticles::new(can_compute);
        let plain = SceneInputs {
            buffer: &scene_buffer,
            water_buffer: &water_buffer,
            shadow: &shadow_view,
            shadow_sampler: &shadow_sampler,
            materials: &materials,
            material_sampler: &materials.sampler,
            screen_light: &post.blank,
            screen_depth: &post.blank,
            last_frame: &post.blank,
            far_shadow: &post.blank_depth,
            sky: &post.blank,
            screen_gi: &post.black,
            post: &post,
            local_lights_buf: &local_lights.buffer,
            tile_lights: &local_lights.dummy_tiles,
            ltc_lut: &local_lights.dummy_ltc,
            froxel_vol: &local_lights.dummy_froxel,
            light_data: &local_lights.data_view,
        };
        let scene_bind_group = create_scene_group(&device, &scene_bgl, &plain);

        // Bloom post-process bind group layout: 0 = src_tex, 1 = src_sampler, 2 = bloom_tex
        let bloom_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bloom_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });

        // Shaders: every module is `common + vertex stage + fragment stage` (no duplicated WGSL).
        let shader = |label: &str, src| shaders::module(&device, label, src);
        let shader_dir = options.shader_dir.as_deref();
        let sky_shader = shader("sky_shader", wgsl!(in shader_dir; "common.wgsl", "sky.wgsl"));
        let bloom_shader = shader("bloom_shader", wgsl!(in shader_dir; "bloom.wgsl"));
        let hud_shader = shader("hud_shader", wgsl!(in shader_dir; "hud.wgsl"));

        let toaster_shaders = scene_modules(&device, GraphicsMode::Toaster, content.rigs, shader_dir);

        let shadow_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shadow_pipeline_layout"),
            bind_group_layouts: &[&shadow_bgl],
            push_constant_ranges: &[],
        });
        let scene_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene_pipeline_layout"),
            bind_group_layouts: &[&scene_bgl],
            push_constant_ranges: &[],
        });

        let shadow_pipe = |module: &wgpu::ShaderModule, instances: wgpu::VertexBufferLayout<'static>| {
            create_geometry_pipeline(&device, &shadow_pipeline_layout, module, instances, None)
        };
        let shadow_pipeline = shadow_pipe(&toaster_shaders.statics, InstanceRaw::desc());
        let creature_shadow_pipelines = toaster_shaders.creatures.iter().map(|m| shadow_pipe(m, CreatureInstance::desc())).collect();

        let toaster = scene_pipelines(&device, GraphicsMode::Toaster, &scene_pipeline_layout, &toaster_shaders, &sky_shader, surface_format, Shading::Plain);
        let photoreal = (!options.lazy).then(|| {
            let modules = scene_modules(&device, GraphicsMode::Photoreal, content.rigs, shader_dir);
            scene_pipelines(&device, GraphicsMode::Photoreal, &scene_pipeline_layout, &modules, &sky_shader, hdr_format, Shading::Plain)
        });

        // Fullscreen HDR bloom post-process pipelines
        let bloom_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("bloom_pipeline_layout"),
                bind_group_layouts: &[&bloom_bgl],
                push_constant_ranges: &[],
            });
        let bloom_bright_pipeline = create_fullscreen_pipeline(
            &device,
            &bloom_pipeline_layout,
            &bloom_shader,
            "bloom_bright_pipeline",
            "fs_bright",
            hdr_format,
        );
        let bloom_blur_h_pipeline = create_fullscreen_pipeline(
            &device,
            &bloom_pipeline_layout,
            &bloom_shader,
            "bloom_blur_h_pipeline",
            "fs_blur_h",
            hdr_format,
        );
        let bloom_blur_v_pipeline = create_fullscreen_pipeline(
            &device,
            &bloom_pipeline_layout,
            &bloom_shader,
            "bloom_blur_v_pipeline",
            "fs_blur_v",
            hdr_format,
        );
        let bloom_composite_pipeline = create_fullscreen_pipeline(
            &device,
            &bloom_pipeline_layout,
            &bloom_shader,
            "bloom_composite_pipeline",
            "fs_composite",
            surface_format,
        );

        // 2D HUD pipelines (alpha blending)
        let (hud_bgl, hud_bind_group) = create_hud_atlas(&device, &queue);
        let hud_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("hud_pipeline_layout"),
            bind_group_layouts: &[&hud_bgl],
            push_constant_ranges: &[],
        });
        let hud_pipe = |depth_stencil| {
            create_hud_pipeline(&device, &hud_pipeline_layout, &hud_shader, surface_format, depth_stencil)
        };
        let hud_toaster_pipeline = hud_pipe(Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: false,
            depth_compare: wgpu::CompareFunction::Always,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }));
        let hud_photoreal_pipeline = hud_pipe(None);

        let downlevel = adapter.get_downlevel_capabilities().flags;
        let arena = GeometryArena::new(&device, meshes, downlevel.contains(wgpu::DownlevelFlags::BASE_VERTEX));

        let instance_buffer = create_instance_buffer(&device, INITIAL_INSTANCE_CAPACITY, culling.is_some());
        let creatures = content.creatures.iter().map(|c| CreatureBatch::new(&device, c)).collect();
        let characters = Characters::new(
            &device,
            &queue,
            content.characters,
            shader_dir,
            &Targets { shadow_bgl: &shadow_bgl, scene_bgl: &scene_bgl, depth: DEPTH_FORMAT, shadow_depth: SHADOW_FORMAT, surface: surface_format, hdr: hdr_format },
        );
        let pbr_assets = crate::pbr_asset::PbrAssetRenderer::new(
            &device,
            &queue,
            &scene_bgl,
            surface_format,
            hdr_format,
            shader_dir,
        );
        let sprite_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sprite_buffer"),
            size: (MAX_SPRITES * std::mem::size_of::<Sprite>()) as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let hud_buffer = create_hud_buffer(&device, INITIAL_HUD_VERTEX_CAPACITY);

        Self {
            present_modes,
            screenshot_request: None,
            dump_request: None,
            dump_all: Vec::new(),
            skip: 0,
            hiz: None,
            gpu_culling: false,
            can_cull: culling.is_some(),
            variants: Vec::new(),
            variant: None,
            hdr_format,
            color_format: surface_format,
            scene_layout: scene_pipeline_layout,
            timings: FrameTimings::default(),
            gpu_timer,
            can_capture,
            frame: None,
            submitted: [None, None],
            surface,
            offscreen,
            apart: None,
            draws_apart: false,
            device,
            queue,
            config,
            size: (width, height),
            targets: TargetPool::default(),
            plain: None,
            shadow_view,
            static_shadow,
            shadow_key: (Mat4::IDENTITY, 0),
            static_shadow_key: None,
            bloom_bgl,
            bloom_sampler,
            uniform: bytemuck::Zeroable::zeroed(),
            quality: Quality::default(),
            memory: crate::memory::MemoryBudget::default(),
            sea_scatter: None,
            water_buffer,
            water_refraction: None,
            can_refract_water: info.backend != wgpu::Backend::Gl,
            water_bodies: Vec::with_capacity(MAX_WATER_BODIES),
            water_ripples: Vec::with_capacity(MAX_WATER_RIPPLES),
            capsules: [[0.0; 4]; MAX_CAPSULES],
            capsule_dist2: [0.0; MAX_CAPSULES],
            capsule_len: 0,
            foliage_blasts: [[0.0; 4]; MAX_FOLIAGE_BLASTS],
            foliage_blast_strength: [0.0; MAX_FOLIAGE_BLASTS],
            foliage_blast_len: 0,
            heat_sources: Vec::with_capacity(16),
            advanced: false,
            post,
            governor: Governor::default(),
            timing: options.gpu_timing,
            watched: false,
            can_time,
            wetness: 0.0,
            snow_cover: 0.0,
            fancy: None,
            fancy_groups: None,
            sharp_sampler: (1, materials.sampler.clone()),
            scene_bgl,
            shadow_bgl,
            shadow_sampler,
            shadow_size: SHADOW_MAP_SIZE,
            far_shadow: None,
            far_shadow_key: None,
            far_key: None,
            far_center: Vec3::ZERO,
            far_casters: vec![Vec::new(); meshes.len()],
            min_angle: MIN_ANGULAR_RADIUS,
            detail2: f32::MAX,
            scene_buffer,
            shadow_bind_group,
            scene_bind_group,
            shadow_pipeline,
            creature_shadow_pipelines,
            toaster,
            photoreal,
            materials,
            shader_dir: options.shader_dir.clone(),
            bloom_bright_pipeline,
            bloom_blur_h_pipeline,
            bloom_blur_v_pipeline,
            bloom_composite_pipeline,
            hud_toaster_pipeline,
            hud_photoreal_pipeline,
            belt: StagingBelt::new(UPLOAD_CHUNK_SIZE),
            arena,
            pending_instances: meshes.iter().map(|_| std::array::from_fn(|_| Vec::new())).collect(),
            pending_velocity: meshes.iter().map(|_| std::array::from_fn(|_| Vec::new())).collect(),
            velocity_batches: Vec::with_capacity(meshes.len()),
            velocity_buffer: None,
            velocity_capacity: 0,
            dynamic_casters: vec![Vec::new(); meshes.len()],
            static_casters: vec![Vec::new(); meshes.len()],
            draw_batches: Vec::with_capacity(meshes.len() * MAX_LODS),
            shadow_batches: Vec::with_capacity(meshes.len()),
            instance_buffer,
            instance_capacity: INITIAL_INSTANCE_CAPACITY,
            rigs: content.rigs.to_vec(),
            creatures,
            characters,
            pbr_assets,
            procedural_soldiers: false,
            sprites: Vec::with_capacity(MAX_SPRITES),
            sprite_buffer,
            hud_vertices: Vec::with_capacity(INITIAL_HUD_VERTEX_CAPACITY),
            hud_bind_group,
            hud_buffer,
            hud_capacity: INITIAL_HUD_VERTEX_CAPACITY,
            frustum: Frustum::from_view_proj(Mat4::IDENTITY),
            camera_pos: Vec3::ZERO,
            lod_slope: 0.0,
            pixels_per_radian: 1.0,
            shadow_center: Vec3::ZERO,
            sun_dir: Vec3::Y,
            culled_count: 0,
            occlusion: crate::occlusion::Occlusion::new(),
            portal_culler: crate::occlusion::PortalCuller::new(),
            atmosphere_fx: AtmosphereFx::default(),
            assist: false,
            automatic_surfaces: false,
            surfaces_left: 0,
            adaptive: crate::occlusion::Adaptive::default(),
            occluded: 0,
            graphics_mode: GraphicsMode::Toaster,
            clear_color: [0.0; 3],
            lights: [[0.0; 8]; MAX_POINT_LIGHTS],
            light_dist2: [0.0; MAX_POINT_LIGHTS],
            light_len: 0,
            local_lights,
            local_lights_uniform: bytemuck::Zeroable::zeroed(),
            light_data_cpu: [[0.0; 4]; LIGHT_DATA_TEXELS],
            ext_lights: Vec::with_capacity(MAX_LOCAL_POINT_LIGHTS),
            ext_light_dist2: Vec::with_capacity(MAX_LOCAL_POINT_LIGHTS),
            area_lights: Vec::with_capacity(MAX_AREA_LIGHTS),
            area_light_dist2: Vec::with_capacity(MAX_AREA_LIGHTS),
            spot_lights: Vec::with_capacity(MAX_SPOT_LIGHTS),
            spot_light_dist2: Vec::with_capacity(MAX_SPOT_LIGHTS),
            froxel_view: None,
            world_gi,
            gi_occluders: Vec::with_capacity(MAX_GI_OCCLUDERS),
            gi_occluder_dist2: Vec::with_capacity(MAX_GI_OCCLUDERS),
            gi_view: None,
            env_probes: Vec::with_capacity(MAX_ENV_PROBES),
            env_probe_dist2: Vec::with_capacity(MAX_ENV_PROBES),
            ocean,
            impostors,
            decals,
            smoke: SmokeRenderer::new(),
            gpu_particles,
        }
    }

    /// Replaces the whole list of meshes, for programs that load them while running. Instances
    /// submitted for the current frame are lost, so call it before `begin_frame`.
    pub fn set_meshes(&mut self, meshes: &[OptimizedMesh]) {
        self.materials.load(used_materials(meshes));
        self.arena = GeometryArena::new(&self.device, meshes, self.arena.has_base_vertex());
        self.pending_instances.resize_with(meshes.len(), || std::array::from_fn(|_| Vec::new()));
        self.pending_velocity.resize_with(meshes.len(), || std::array::from_fn(|_| Vec::new()));
        self.dynamic_casters.resize_with(meshes.len(), Vec::new);
        self.static_casters.resize_with(meshes.len(), Vec::new);
        self.far_casters.resize_with(meshes.len(), Vec::new);
        self.impostors.resize_meshes(meshes.len());
        self.invalidate_static_shadows();
    }

    /// Writes vertices over those of a mesh, from its vertex `first` on, counted as in its `OptimizedMesh`. The
    /// indices and the levels of detail stay, and so do its cached occluders: for grounds that sink and pools of
    /// triangles, not for props. `set_meshes` brings the original back. Call it before `begin_frame`.
    pub fn write_vertices(&mut self, mesh: impl Into<MeshIndex>, first: u32, vertices: &[Vertex]) {
        self.arena.write_vertices(&self.queue, mesh.into().0, first, vertices);
    }

    /// New box of tile `chunk` of a terrain mesh whose vertices changed. `whole` draws it at full detail from any
    /// distance, since the simpler levels skip vertices.
    pub fn shape_chunk(&mut self, mesh: impl Into<MeshIndex>, chunk: usize, min: Vec3, max: Vec3, whole: bool) {
        if let Some(m) = self.arena.meshes.get_mut(mesh.into().0) {
            m.shape_chunk(chunk, min, max, whole);
        }
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// Convenience wrapper (`0 = Fifo/On`, `1 = Mailbox/Adaptive`, `2 = Immediate/Off`) so callers
    /// do not need a direct `wgpu` dependency.
    pub fn set_vsync_mode(&mut self, mode: u8) {
        let pm = match mode {
            1 => wgpu::PresentMode::Mailbox,
            2 => wgpu::PresentMode::Immediate,
            _ => wgpu::PresentMode::Fifo,
        };
        self.set_present_mode(pm);
    }

    /// Switches the surface presentation mode (VSync / Mailbox / Immediate) with graceful fallback.
    pub fn set_present_mode(&mut self, requested: wgpu::PresentMode) {
        let chosen = if self.present_modes.contains(&requested) {
            requested
        } else if requested == wgpu::PresentMode::Immediate && self.present_modes.contains(&wgpu::PresentMode::Mailbox) {
            wgpu::PresentMode::Mailbox
        } else if requested == wgpu::PresentMode::Mailbox && self.present_modes.contains(&wgpu::PresentMode::Fifo) {
            wgpu::PresentMode::Fifo
        } else {
            self.present_modes.first().copied().unwrap_or(wgpu::PresentMode::Fifo)
        };
        if self.config.present_mode == chosen {
            return;
        }
        self.config.present_mode = chosen;
        if let Some(surface) = &self.surface {
            surface.configure(&self.device, &self.config);
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        // The surface cannot be configured while one of its images is held.
        self.frame = None;
        self.size = (width, height);
        self.config.width = width;
        self.config.height = height;
        self.offscreen = configure_target(self.surface.as_ref(), &self.device, &self.config);
        self.apart = None;
        // Those of the advanced renderer change with the next frame.
        if self.plain.is_some() {
            self.prepare_plain();
        }
    }

    /// The depth of the scene is about to be another image.
    fn forget_depth(&mut self) {
        if let Some(h) = &mut self.hiz {
            h.forget();
        }
    }

    /// Makes the images of TOASTER or of the plain PHOTOREAL, and lets go of every other one.
    fn prepare_plain(&mut self) {
        let glows = self.graphics_mode == GraphicsMode::Photoreal;
        if self.plain.as_ref().is_some_and(|p| p.size == self.size && p.readable == self.gpu_culling && p.bloom.is_some() == glows) {
            return;
        }
        self.plain = None;
        self.forget_depth();
        self.fancy_groups = None;
        self.far_shadow = None;
        self.far_shadow_key = None;
        self.post.release();
        self.local_lights.release();
        self.world_gi.release();
        self.ocean.release();
        self.gpu_particles.release();
        let (w, h) = self.size;
        let mut depth = TargetKey::new((w, h), DEPTH_FORMAT);
        if !self.gpu_culling {
            depth.usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
        }
        let quarter = TargetKey::new((w / 4, h / 4), self.hdr_format);
        // Its bind groups name the three images of the glow in every pass, so none is shared.
        let image = |label, key| TargetRequest { label, key, life: WHOLE_FRAME };
        let wanted = [
            image("main_depth_texture", depth),
            image("hdr_scene_texture", TargetKey::new((w, h), self.hdr_format)),
            image("bloom_a_texture", quarter),
            image("bloom_b_texture", quarter),
        ];
        let device = &self.device;
        let mut views = self.targets.arrange(if glows { &wanted } else { &wanted[..1] }, |t| t.key.create(device, t.label)).into_iter().map(|t| t.create_view(&Default::default()));
        let depth = views.next().expect("asked for");
        let bloom = glows.then(|| {
            let mut next = || views.next().expect("asked for");
            create_bloom_resources(device, &self.bloom_bgl, &self.bloom_sampler, next(), next(), next())
        });
        self.plain = Some(PlainImages { size: self.size, readable: self.gpu_culling, depth, bloom });
    }

    /// Images that the renderer draws to and that are resident now, without those of the window.
    pub fn render_targets(&self) -> impl Iterator<Item = TargetInfo> + '_ {
        let shadow = |label, size| TargetInfo { label, key: TargetKey::new((size, size), SHADOW_FORMAT), images: 1 };
        let shadows = [
            Some(shadow("shadow_map", self.shadow_size)),
            self.static_shadow.as_ref().map(|s| shadow("static_shadow_map", s.size)),
            self.far_shadow.as_ref().map(|_| shadow("far_shadow_map", FAR_SHADOW_SIZE)),
        ];
        let pyramid = self.hiz.as_ref().and_then(|h| h.target()).map(|key| TargetInfo { label: "depth_pyramid", key, images: 1 });
        let opaque = self.water_refraction.as_ref().and_then(|state| state.snapshot.as_ref()).map(|source| TargetInfo {
            label: "opaque_water_color",
            key: TargetKey::new((source.color.width(), source.color.height()), self.hdr_format),
            images: 1,
        });
        self.targets.textures().copied().chain(self.post.sky_target()).chain(pyramid).chain(shadows.into_iter().flatten()).chain(opaque)
    }

    /// Bytes of `render_targets`. The driver may take a little more to align them.
    pub fn render_target_bytes(&self) -> u64 {
        self.render_targets().map(|t| t.key.bytes()).sum()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn begin_frame(
        &mut self,
        camera_pos: Vec3,
        camera_target: Vec3,
        view_proj: Mat4,
        frustum: Frustum,
        graphics_mode: GraphicsMode,
        look: &SceneLook,
        elapsed_time: f32,
        flash_pos: Vec3,
        flash_dir: Vec3,
        muzzle_intensity: f32,
    ) {
        for bucket in self.pending_instances.iter_mut().flatten() {
            bucket.clear();
        }
        for bucket in self.pending_velocity.iter_mut().flatten() {
            bucket.clear();
        }
        for bucket in self.dynamic_casters.iter_mut().chain(&mut self.static_casters).chain(&mut self.far_casters) {
            bucket.clear();
        }
        self.creatures.iter_mut().for_each(CreatureBatch::clear);
        if let Some(c) = &mut self.characters {
            c.clear();
        }
        self.pbr_assets.clear();
        self.sprites.clear();
        self.hud_vertices.clear();
        self.culled_count = 0;
        self.occluded = 0;
        self.portal_culler.clear();
        self.surfaces_left = if self.assist && self.automatic_surfaces { 256 } else { 0 };
        if self.assist {
            self.occlusion.reset(view_proj);
        }
        self.frustum = frustum;
        self.camera_pos = camera_pos;
        self.shadow_center = snap_shadow_center(camera_target, NEAR_SHADOW);
        self.graphics_mode = graphics_mode;
        self.prepare_advanced();
        if graphics_mode == GraphicsMode::Photoreal && self.photoreal.is_none() {
            let dir = self.shader_dir.as_deref();
            let sky = shaders::module(&self.device, "sky_shader", wgsl!(in dir; "common.wgsl", "sky.wgsl"));
            let modules = scene_modules(&self.device, graphics_mode, &self.rigs, dir);
            self.photoreal = Some(scene_pipelines(&self.device, graphics_mode, &self.scene_layout, &modules, &sky, self.hdr_format, Shading::Plain));
        }
        // The length of the second row of view-projection is cot(fov_y / 2).
        let cot = view_proj.row(1).truncate().length();
        let height = if self.advanced { self.post.drawn.1 } else { self.size.1 };
        let pixels_per_radian = cot * height as f32 * 0.5;
        self.pixels_per_radian = pixels_per_radian;
        self.lod_slope = self.by_mode(LOD_ERROR_PX) / pixels_per_radian.max(1.0);
        self.min_angle = MIN_ANGULAR_RADIUS;
        self.detail2 = f32::MAX;
        if graphics_mode == GraphicsMode::Photoreal {
            self.lod_slope /= self.quality.mesh_detail.max(0.1);
            self.min_angle /= self.quality.draw_distance.max(0.1);
        }
        // A telescopic sight brings things close: what counts is their size on the screen.
        let detail = self.quality.detail_distance * (cot / 2.0).max(1.0);
        if self.advanced {
            self.detail2 = detail * detail;
        }

        let mut relit = *look;
        if self.advanced && self.quality.environment && look.view == crate::lighting::View::Eye {
            relit.lighting = look.lighting.photographic(&look.sky);
        }
        let look = &relit;
        let preset = &look.lighting;
        self.clear_color = preset.fog_color;
        self.sun_dir = preset.sun_dir;

        let light_view_proj = compute_snapped_light_view_proj(self.shadow_center, preset.sun_dir, NEAR_SHADOW, self.shadow_size);
        self.shadow_key = (light_view_proj, look.scene);
        let norm_flash_dir = if flash_dir.length_squared() > 1e-6 {
            flash_dir.normalize()
        } else {
            Vec3::NEG_Z
        };

        self.uniform = SceneUniform {
            view_proj: view_proj.to_cols_array_2d(),
            light_view_proj: light_view_proj.to_cols_array_2d(),
            camera_pos: [camera_pos.x, camera_pos.y, camera_pos.z, elapsed_time],
            sun_dir: [
                preset.sun_dir.x,
                preset.sun_dir.y,
                preset.sun_dir.z,
                preset.ambient,
            ],
            sun_color: [
                preset.sun_color[0],
                preset.sun_color[1],
                preset.sun_color[2],
                preset.fog_start,
            ],
            fog_color: [
                preset.fog_color[0],
                preset.fog_color[1],
                preset.fog_color[2],
                preset.fog_end,
            ],
            sky_color: [
                preset.sky_color[0],
                preset.sky_color[1],
                preset.sky_color[2],
                graphics_mode as u32 as f32,
            ],
            ground_color: [
                preset.ground_color[0],
                preset.ground_color[1],
                preset.ground_color[2],
                look.sky.time_of_day as u32 as f32,
            ],
            flash_pos: [flash_pos.x, flash_pos.y, flash_pos.z, muzzle_intensity],
            flash_dir: [
                norm_flash_dir.x,
                norm_flash_dir.y,
                norm_flash_dir.z,
                preset.flashlight,
            ],
            inv_view_proj: view_proj.inverse().to_cols_array_2d(),
            map_params: [
                look.sky.alien as u32 as f32,
                look.sky.scorched,
                look.sky.space.is_some() as u32 as f32,
                look.sky.space.unwrap_or(0.0),
            ],
            light_count: [0.0, look.clear_water as u32 as f32, look.view as u32 as f32, look.sea.map_or(look.waves.max(0.0), |s| s.crest())],
            point_lights: [[0.0; 4]; MAX_POINT_LIGHTS * 2],
            sea: look.sea.unwrap_or_else(|| crate::sea::Sea::swell(look.waves.max(0.0), elapsed_time)).pack(),
            prev_view_proj: [[0.0; 4]; 4],
            far_light_view_proj: [[0.0; 4]; 4],
            fx: [[0.0; 4]; 10],
            capsules: [[0.0; 4]; MAX_CAPSULES],
            foliage_blasts: [[0.0; 4]; MAX_FOLIAGE_BLASTS],
            foliage_blast_strength: [0.0; MAX_FOLIAGE_BLASTS],
            water_extinction: [0.0; 4],
            water_scatter: [0.0; 4],
            water_sss: [0.0; 4],
            water_foam: [0.0; 4],
            water_bodies: [0.0, f32::MIN, 0.0, 0.0],
            cloud_params: [
                self.atmosphere_fx.cloud_coverage.clamp(0.0, 1.0),
                self.atmosphere_fx.cloud_thickness.clamp(0.2, 2.5),
                self.atmosphere_fx.cloud_altitude.clamp(40.0, 2400.0),
                self.atmosphere_fx.cloud_type.min(4) as f32,
            ],
            cloud_flash: self.atmosphere_fx.cloud_flash,
            mist_params: [
                self.atmosphere_fx.mist_speed.max(0.0),
                self.atmosphere_fx.mist_height.clamp(0.5, 40.0),
                self.atmosphere_fx.wind[0],
                self.atmosphere_fx.wind[1],
            ],
            space_params: [self.atmosphere_fx.space_storm.max(0.0), 0.0, 0.0, 0.0],
        };
        self.water_bodies.clear();
        self.water_ripples.clear();
        self.far_key = None;
        if self.advanced {
            self.fill_advanced(camera_pos, camera_target, view_proj, light_view_proj, look, elapsed_time, detail, (cot / 2.0).max(1.0));
        } else {
            self.post.forget();
        }
        self.light_len = 0;
        self.ext_lights.clear();
        self.ext_light_dist2.clear();
        self.area_lights.clear();
        self.area_light_dist2.clear();
        self.spot_lights.clear();
        self.spot_light_dist2.clear();
        self.capsule_len = 0;
        self.foliage_blast_len = 0;
        self.foliage_blast_strength = [0.0; MAX_FOLIAGE_BLASTS];
        self.heat_sources.clear();
        self.gi_occluders.clear();
        self.gi_occluder_dist2.clear();
        self.env_probes.clear();
        self.env_probe_dist2.clear();
        self.impostors.clear_frame();
        self.decals.clear();
        self.smoke.clear();
        self.gpu_particles.clear_frame();
    }

    /// Settings of PHOTOREAL from the next frame on. The first time that the advanced renderer is
    /// used there is a pause while its shaders are compiled.
    pub fn set_quality(&mut self, quality: Quality) {
        let q = quality.normalized();
        if q.cache_mode != self.memory.mode {
            self.memory = crate::memory::MemoryBudget::detect(q.cache_mode);
        }
        self.quality = q;
    }

    pub fn quality(&self) -> &Quality {
        &self.quality
    }

    /// Detected OS RAM and active cache budget (decoupled from GPU presets).
    pub fn memory_budget(&self) -> crate::memory::MemoryBudget {
        self.memory
    }

    /// Leaves out, on the GPU, the instances that others hide. Only surfaces that share a depth may change. Off by
    /// default: on a UHD 620 it gives back about what it costs (docs/PERFORMANCE_ARCHITECTURE.md).
    pub fn set_gpu_culling(&mut self, on: bool) {
        self.gpu_culling = on && self.can_cull;
        if !self.gpu_culling {
            self.hiz = None;
        } else if self.hiz.is_none() {
            self.hiz = Some(crate::hiz::Hiz::new(&self.device, self.shader_dir.as_deref()));
        }
    }

    /// Whether the adapter has what `set_gpu_culling` needs.
    pub fn can_gpu_cull(&self) -> bool {
        self.can_cull
    }

    /// What the engine keeps on the GPU now. It does not allocate: it can be shown every frame.
    pub fn memory_use(&self) -> crate::memory::MemoryUse {
        crate::memory::MemoryUse {
            materials: self.materials.bytes(),
            characters: self.characters.as_ref().map_or(0, |c| c.bytes()),
            models: self.pbr_assets.bytes(),
            targets: self.render_target_bytes() + self.local_lights.bytes() + self.world_gi.bytes() + self.ocean.bytes() + self.impostors.bytes() + self.decals.bytes() + self.smoke.bytes() + self.gpu_particles.bytes(),
            geometry: self.arena.bytes(),
            dynamic: self.instance_buffer.size()
                + self.velocity_buffer.as_ref().map_or(0, wgpu::Buffer::size)
                + self.sprite_buffer.size()
                + self.hud_buffer.size()
                + self.creatures.iter().map(|c| {
                    c.buffer.size()
                        + c.vel_curr_buf.as_ref().map_or(0, wgpu::Buffer::size)
                        + c.vel_prev_buf.as_ref().map_or(0, wgpu::Buffer::size)
                }).sum::<u64>(),
        }
    }

    /// Sets the deep-water Jerlov optical scatter color (`None` restores classic ocean scatter).
    pub fn set_sea_scatter(&mut self, scatter: Option<[f32; 3]>) {
        self.sea_scatter = scatter;
    }

    /// Configures the JONSWAP / TMA FFT ocean parameters (`None` restores default open-sea swells).
    pub fn set_ocean_config(&mut self, config: Option<OceanConfig>) {
        self.ocean.set_config(config.unwrap_or_default());
    }

    /// Whether the frame that began uses the advanced renderer.
    pub fn is_advanced(&self) -> bool {
        self.advanced
    }

    /// How wet the ground is, from 0 to 1, with `Quality::wet_surfaces`.
    pub fn set_wetness(&mut self, wetness: f32) {
        self.wetness = wetness;
    }

    /// How much snow lies on what looks up among the rocks (`MAT_ROCK`), from 0 to 1, with `Quality::snow_ice`.
    pub fn set_snow_cover(&mut self, cover: f32) {
        self.snow_cover = cover.clamp(0.0, 1.0);
        if cover > 0.0 {
            self.materials.load(std::iter::once(crate::textures::SNOW_LAYER as usize));
        }
    }

    /// Waits for the GPU to finish. To be called before the program ends.
    pub fn finish(&self) {
        self.device.poll(wgpu::Maintain::Wait);
    }

    /// Measures the GPU while `on`, besides what `Options::gpu_timing` asked for.
    pub fn time_gpu(&mut self, on: bool) {
        self.watched = on;
    }

    /// Pixels that the scene is drawn with.
    pub fn drawn_size(&self) -> (u32, u32) {
        if self.advanced { self.post.drawn } else { self.size }
    }

    /// Bind group of the scene without the advanced renderer.
    fn rebuild_plain_group(&mut self) {
        let post = &self.post;
        let plain = SceneInputs {
            buffer: &self.scene_buffer,
            water_buffer: &self.water_buffer,
            shadow: &self.shadow_view,
            shadow_sampler: &self.shadow_sampler,
            materials: &self.materials,
            material_sampler: &self.materials.sampler,
            screen_light: &post.blank,
            screen_depth: &post.blank,
            last_frame: &post.blank,
            far_shadow: &post.blank_depth,
            sky: &post.blank,
            screen_gi: &post.black,
            post,
            local_lights_buf: &self.local_lights.buffer,
            tile_lights: &self.local_lights.dummy_tiles,
            ltc_lut: &self.local_lights.dummy_ltc,
            froxel_vol: &self.local_lights.dummy_froxel,
            light_data: &self.local_lights.data_view,
        };
        self.scene_bind_group = create_scene_group(&self.device, &self.scene_bgl, &plain);
    }

    fn prepare_water_refraction(&mut self) {
        let device = &self.device;
        let dir = self.shader_dir.as_deref();
        let state = self.water_refraction.get_or_insert_with(|| {
            let binding = |binding, sample_type| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture { sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                count: None,
            };
            let inputs = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("water_refraction_inputs"),
                entries: &[
                    binding(0, wgpu::TextureSampleType::Float { filterable: false }),
                    binding(1, wgpu::TextureSampleType::Depth),
                ],
            });
            let empty = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("water_analytic_empty_layout"), entries: &[],
            });
            let empty_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("water_analytic_empty_group"), layout: &empty, entries: &[],
            });
            let layout = |ocean| device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("water_refraction_layout"),
                bind_group_layouts: &[&self.scene_bgl, ocean, &inputs],
                push_constant_ranges: &[],
            });
            let analytic_module = shaders::module(device, "water_refraction_analytic",
                wgsl!(in dir; "common.wgsl", "vs_static.wgsl", "fs_photoreal.wgsl", "water_refraction.wgsl"));
            let fft_module = shaders::module(device, "water_refraction_fft",
                wgsl!(in dir; "common.wgsl", "fs_photoreal.wgsl", "water_fft.wgsl", "water_refraction.wgsl", "water_refraction_fft.wgsl"));
            let analytic = create_water_pipeline(device, &layout(&empty), &analytic_module, self.hdr_format, ("vs_main", "fs_refract_analytic"));
            let fft = create_water_pipeline(device, &layout(&self.ocean.render_bgl), &fft_module, self.hdr_format, ("vs_water_fft", "fs_refract_fft"));
            WaterRefraction { analytic, fft, empty_group, inputs, snapshot: None }
        });
        if state.snapshot.as_ref().is_some_and(|source| source.depth == *self.post.depth()) {
            return;
        }
        let depth = self.post.depth().clone();
        let mut key = TargetKey::new(self.post.allocated(), self.hdr_format);
        key.usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
        let color = key.create(device, "opaque_water_color");
        let color_view = color.create_view(&Default::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("water_refraction_group"),
            layout: &state.inputs,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&color_view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&depth) },
            ],
        });
        state.snapshot = Some(OpaqueWaterSource { color, depth, bind_group });
    }

    /// Makes the images and shaders that the settings need.
    fn prepare_advanced(&mut self) {
        let q = self.quality;
        self.advanced = q.advanced && self.graphics_mode == GraphicsMode::Photoreal && self.variant.is_none();
        let size = if self.advanced { q.shadow_size.clamp(512, self.device.limits().max_texture_dimension_2d) } else { SHADOW_MAP_SIZE };
        if self.advanced {
            self.plain = None;
        } else {
            self.prepare_plain();
        }
        let resized = size != self.shadow_size;
        // Only PHOTOREAL as it always was needs every bit of the normals.
        let exact_normals = self.graphics_mode == GraphicsMode::Photoreal && !self.advanced;
        let new_materials = self.materials.prepare(&self.device, &self.queue, exact_normals);
        if new_materials {
            self.fancy_groups = None;
        }
        if resized {
            self.shadow_size = size;
            self.shadow_view = create_shadow_map(&self.device, "shadow_map", size);
            if let Some(cache) = &mut self.static_shadow {
                cache.resize(&self.device, size);
            }
            self.static_shadow_key = None;
        }
        if resized || new_materials {
            self.rebuild_plain_group();
        }
        let wants_timer = self.timing || self.watched || self.advanced && q.target_fps > 0.0;
        if wants_timer != self.gpu_timer.is_some() && self.can_time {
            self.gpu_timer = wants_timer.then(|| GpuTimer::new(&self.device, &self.queue));
        }
        if !self.advanced {
            return;
        }
        let factor = self.governor.step(self.gpu_timer.as_ref().map_or(0.0, |t| t.total_ms()), q.target_fps);
        let q = self.governor.adjust(q);
        let dir = self.shader_dir.as_deref();
        if self.fancy.is_none() {
            let sky = shaders::module(&self.device, "sky_shader", wgsl!(in dir; "common.wgsl", "sky.wgsl"));
            let modules = scene_modules(&self.device, GraphicsMode::Photoreal, &self.rigs, dir);
            let build = |shading| scene_pipelines(&self.device, GraphicsMode::Photoreal, &self.scene_layout, &modules, &sky, self.hdr_format, shading);
            let depth = |module: &wgpu::ShaderModule, instances| geometry_pipeline(&self.device, &self.scene_layout, module, instances, None, Stage::DepthOnly, Shading::Near);
            let vel_static_mod = shaders::module(&self.device, "velocity_static", wgsl!(in dir; "common.wgsl", "vs_static.wgsl", "velocity_static.wgsl"));
            let vel_creatures = self.rigs.iter().map(|r| {
                let m = shaders::module(&self.device, "velocity_creature", r.velocity_module(dir));
                create_velocity_pipeline(&self.device, &self.scene_layout, &m, &[Vertex::desc(), CreatureInstance::desc(), CreatureInstance::prev_desc()])
            }).collect();
            let water_fft_mod = shaders::module(&self.device, "water_fft_shader", wgsl!(in dir; "common.wgsl", "fs_photoreal.wgsl", "water_fft.wgsl"));
            let water_fft_layout = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("water_fft_layout"),
                bind_group_layouts: &[&self.scene_bgl, &self.ocean.render_bgl],
                push_constant_ranges: &[],
            });
            let water_fft = create_water_pipeline(&self.device, &water_fft_layout, &water_fft_mod, self.hdr_format, ("vs_water_fft", "fs_water_fft"));
            self.fancy = Some(Advanced {
                near: build(Shading::Near),
                far: build(Shading::Far),
                depth: DepthPipelines {
                    statics: depth(&modules.statics, InstanceRaw::desc()),
                    creatures: modules.creatures.iter().map(|m| depth(m, CreatureInstance::desc())).collect(),
                },
                velocity: VelocityPipelines {
                    statics: create_velocity_pipeline(&self.device, &self.scene_layout, &vel_static_mod, &[Vertex::desc(), VelocityInstance::desc()]),
                    creatures: vel_creatures,
                },
                sky_image: create_sky_image_pipeline(&self.device, &self.scene_layout, &sky, self.hdr_format),
                water_fft,
            });
            if let Some(c) = &mut self.characters {
                c.build_advanced(&self.device, dir, &self.scene_bgl, DEPTH_FORMAT, self.hdr_format);
            }
        }
        // What they hold could not be freed while the new images are made.
        if resized || self.post.is_outdated(&self.device, &q, self.size) {
            if let Some(h) = &mut self.hiz {
                h.forget();
            }
            self.fancy_groups = None;
        }
        let far = q.far_shadows && self.static_shadow.is_some();
        let far_changed = far != self.far_shadow.is_some();
        if far_changed {
            self.far_shadow = far.then(|| create_far_shadow(&self.device, &self.shadow_bgl));
            self.far_shadow_key = None;
        }
        let mut changed = self.post.prepare(
            &mut self.targets,
            &self.device,
            dir,
            self.color_format,
            &q,
            self.size,
            &self.shadow_view,
            self.far_shadow.as_ref().map(|f| &f.view),
            resized || far_changed,
            factor,
        ) || far_changed;
        if self.sharp_sampler.0 != q.anisotropy {
            self.sharp_sampler = (q.anisotropy, crate::textures::material_sampler(&self.device, q.anisotropy));
            changed = true;
        }
        let [_, half_depth_view, hist0, hist1, _] = self.post.scene_inputs();
        let alloc = self.post.allocated();
        let half_dims = (alloc.0.div_ceil(2), alloc.1.div_ceil(2));
        let wgi_changed = self.world_gi.prepare(&self.device, dir, q.world_gi && q.reads_screen(), half_dims, half_depth_view, [hist0, hist1]);
        if changed || wgi_changed {
            self.post.set_world_gi(&self.device, self.world_gi.view());
        }
        let half_depth_view = self.post.scene_inputs()[1];
        if self.local_lights.prepare(&self.device, &self.queue, dir, self.post.drawn, q.area_lights, q.volumetric_fog, half_depth_view, &self.shadow_view) {
            changed = true;
        }
        self.ocean.prepare(&self.device, &self.queue, dir, q.fft_ocean);
        if q.impostors {
            self.impostors.prepare(&self.device, &self.queue, &self.scene_bgl, self.hdr_format, dir);
        }
        if q.decals {
            self.decals.prepare(&self.device, &self.scene_layout, self.hdr_format, dir);
        }
        if q.smoke_sheets {
            self.smoke.prepare(&self.device, &self.queue, &self.scene_bgl, self.hdr_format, dir);
        }
        self.gpu_particles.prepare(&self.device, &self.scene_bgl, self.hdr_format, dir, q.gpu_particles, half_depth_view);
        if changed || self.fancy_groups.is_none() {
            let [light, depth, a, b, gi] = self.post.scene_inputs();
            // The image that is being written is the other one.
            self.fancy_groups = Some([b, a].map(|last_frame| {
                create_scene_group(&self.device, &self.scene_bgl, &SceneInputs {
                    buffer: &self.scene_buffer,
                    water_buffer: &self.water_buffer,
                    shadow: &self.shadow_view,
                    shadow_sampler: &self.shadow_sampler,
                    materials: &self.materials,
                    material_sampler: &self.sharp_sampler.1,
                    screen_light: light,
                    screen_depth: depth,
                    last_frame,
                    far_shadow: self.far_shadow.as_ref().map_or(&self.post.blank_depth, |f| &f.view),
                    sky: self.post.sky(),
                    screen_gi: gi,
                    post: &self.post,
                    local_lights_buf: &self.local_lights.buffer,
                    tile_lights: self.local_lights.tile_view(),
                    ltc_lut: self.local_lights.ltc_view(),
                    froxel_vol: self.local_lights.froxel_view(),
                    light_data: &self.local_lights.data_view,
                })
            }));
        }
    }

    /// The part of the uniform that belongs to the advanced renderer.
    #[allow(clippy::too_many_arguments)]
    fn fill_advanced(&mut self, eye: Vec3, target: Vec3, view_proj: Mat4, light_view_proj: Mat4, look: &SceneLook, time: f32, detail: f32, zoom: f32) {
        let q = self.governor.adjust(self.quality);
        let sun = &look.lighting;
        let space = look.sky.space.is_some();
        let goggles = look.view != crate::lighting::View::Eye;
        let mut heat_screen = [[0.0f32; 4]; 4];
        if q.heat_haze && !goggles && !space {
            let mut n = 0usize;
            for &(pos, radius, strength) in &self.heat_sources {
                if n >= 4 || strength <= 0.0 {
                    continue;
                }
                let clip = view_proj * Vec3::from(pos).extend(1.0);
                if clip.w > 0.5 {
                    let uvx = clip.x / clip.w * 0.5 + 0.5;
                    let uvy = 0.5 - clip.y / clip.w * 0.5;
                    let sr = (radius / clip.w).clamp(0.02, 0.35);
                    if uvx > -sr && uvx < 1.0 + sr && uvy > -sr && uvy < 1.0 + sr {
                        heat_screen[n] = [uvx, uvy, sr, strength.clamp(0.0, 1.5)];
                        n += 1;
                    }
                }
            }
        }
        let far_mat = if self.far_shadow.is_some() {
            self.far_center = snap_shadow_center(target, FAR_SHADOW);
            let m = compute_snapped_light_view_proj(self.far_center, sun.sun_dir, FAR_SHADOW, FAR_SHADOW_SIZE);
            self.far_key = Some((m, look.scene));
            Some(m)
        } else {
            None
        };
        let view = post::View {
            eye,
            view_proj,
            light_view_proj,
            far_light_view_proj: far_mat,
            sun_dir: sun.sun_dir,
            sun_color: sun.sun_color,
            flash_pos: self.uniform.flash_pos,
            flash_dir: self.uniform.flash_dir,
            heat: heat_screen,
            time,
            scene: look.scene,
            plain: goggles || space,
        };
        let (jittered, prev, valid) = self.post.begin(&self.queue, &q, &view);
        self.froxel_view = if self.local_lights.has_froxel() && q.volumetric_fog != crate::quality::FroxelMode::Off {
            let base_density = if sun.fog_end < 60.0 && !space && !goggles {
                (2.6 / sun.fog_end.max(1.0)).clamp(0.0045, 1.8)
            } else if q.height_fog && !space && !goggles {
                0.0045
            } else {
                0.0012
            };
            Some(FroxelView {
                eye,
                view_proj,
                prev_view_proj: prev,
                light_view_proj,
                sun_dir: sun.sun_dir,
                sun_color: sun.sun_color,
                fog_color: sun.fog_color,
                fog_density: base_density,
                mist_speed: self.atmosphere_fx.mist_speed,
                mist_height: self.atmosphere_fx.mist_height,
                wind: self.atmosphere_fx.wind,
                flash_pos: self.uniform.flash_pos,
                flash_dir: self.uniform.flash_dir,
                time,
                frame: self.post.turn_count(true) as u32,
                valid_history: valid,
                plain: goggles || space,
            })
        } else {
            None
        };
        self.gi_view = if self.world_gi.is_active() && q.world_gi {
            let alloc = self.post.allocated();
            Some(GiView {
                eye,
                view_proj,
                prev_view_proj: prev,
                sun_dir: sun.sun_dir,
                sun_color: sun.sun_color,
                sky_color: sun.sky_color,
                ground_floor: GROUND_FLOOR,
                half_dims: (alloc.0.div_ceil(2), alloc.1.div_ceil(2)),
                frame: self.post.turn_count(true) as u32,
                valid_history: valid,
                plain: goggles || space,
            })
        } else {
            None
        };
        let u = &mut self.uniform;
        u.view_proj = jittered.to_cols_array_2d();
        u.inv_view_proj = jittered.inverse().to_cols_array_2d();
        u.prev_view_proj = prev.to_cols_array_2d();
        if let Some(m) = far_mat {
            u.far_light_view_proj = m.to_cols_array_2d();
        }
        let on = |yes: bool| yes as u32 as f32;
        let (w, h) = self.post.drawn;
        let (aw, ah) = self.post.allocated();
        // Clouds only pass over places with a sky and a sun.
        let clouds = q.cloud_shadows && !space && !look.sky.alien && look.sky.scorched < 0.3 && look.sky.time_of_day != crate::types::TimeOfDay::Night;
        let taa = q.uses_taa();
        let ao_active = q.ao_taps > 0 || q.gi_mode != crate::quality::GiMode::Off;
        let scatter = self.sea_scatter.unwrap_or(WaterPalette::LEGACY.scatter);
        u.fx = [
            [self.shadow_size as f32, on(self.far_shadow.is_some()) * FAR_SHADOW_SIZE as f32, q.shadow_filter as f32, detail],
            [on(ao_active), on(q.contact_shadows), if goggles { 0.0 } else { q.reflections as f32 }, on(q.environment && !space)],
            [on(q.height_fog && !space && !goggles) * 0.0008, on(clouds) * 0.62, if q.parallax { q.pom_steps.clamp(4, 24) as f32 } else { 0.0 }, on(q.wet_surfaces) * self.wetness],
            [w as f32, h as f32, 0.0, 0.0],
            [1.0 / aw as f32, 1.0 / ah as f32, self.post.turn_count(taa), q.anisotropy as f32],
            [if taa { (w as f32 / self.size.0 as f32).log2() - 0.35 } else { 0.0 }, on(q.surface_detail), on(q.reads_screen()), on(valid)],
            [on(q.physical_sky && !space && !goggles), on(q.terrain_blend), on(q.shader_twins), on(q.wet_ripples)],
            [scatter[0], scatter[1], scatter[2], zoom],
            [q.gi_mode as u32 as f32, on(q.skylighting), on(q.capsule_shadows), q.cloud_mode as u32 as f32],
            [0.0, 0.0, on(q.grass_collision), on(q.grass_collision)],
        ];
    }

    /// Queues an analytical grounding shadow capsule (also used for grass collision bending).
    pub fn push_capsule_shadow(&mut self, center: Vec3, radius: f32) {
        if !self.advanced || (!self.quality.capsule_shadows && !self.quality.grass_collision) || radius <= 0.05 {
            return;
        }
        let d2 = center.distance_squared(self.camera_pos);
        if d2 > 42.0 * 42.0 {
            return;
        }
        let slot = if self.capsule_len < MAX_CAPSULES {
            self.capsule_len += 1;
            self.capsule_len - 1
        } else {
            let (far, far_d2) = self
                .capsule_dist2
                .iter()
                .copied()
                .enumerate()
                .fold((0, f32::MIN), |best, (i, d)| if d > best.1 { (i, d) } else { best });
            if d2 >= far_d2 {
                return;
            }
            far
        };
        self.capsule_dist2[slot] = d2;
        self.capsules[slot] = [center.x, center.y, center.z, radius];
    }

    /// Queues a radial shockwave that whips and flattens nearby foliage (`normal.w > 0`).
    /// Keeps the 4 strongest active blasts within 90 m of the camera with zero heap allocations.
    pub fn push_foliage_blast(&mut self, center: Vec3, radius: f32, strength: f32) {
        if strength <= 0.01 || radius <= 0.25 {
            return;
        }
        if center.distance_squared(self.camera_pos) > 90.0 * 90.0 {
            return;
        }
        let s = strength.min(2.0);
        let slot = if self.foliage_blast_len < MAX_FOLIAGE_BLASTS {
            self.foliage_blast_len += 1;
            self.foliage_blast_len - 1
        } else {
            let (weak, weak_s) = self
                .foliage_blast_strength
                .iter()
                .copied()
                .enumerate()
                .fold((0, f32::MAX), |best, (i, v)| if v < best.1 { (i, v) } else { best });
            if s <= weak_s {
                return;
            }
            weak
        };
        self.foliage_blasts[slot] = [center.x, center.y, center.z, radius];
        self.foliage_blast_strength[slot] = s;
    }

    /// Queues a world-space thermal/shockwave distortion source (fires, explosions, VTOL jets).
    pub fn push_heat_source(&mut self, pos: Vec3, radius: f32, strength: f32) {
        if self.heat_sources.len() < 16 && strength > 0.01 && radius > 0.1 {
            self.heat_sources.push((pos.to_array(), radius, strength));
        }
    }

    /// Registers a static mesh for RAM-cached octahedral impostor substitution beyond `switch_distance` m.
    pub fn register_impostor(&mut self, mesh: impl Into<MeshIndex>, data: &OptimizedMesh, switch_distance: f32) {
        self.impostors.register(mesh.into(), data, switch_distance);
    }

    /// Queues a projected screen-space combat decal (bullet hole, scorch, crater, blood, acid).
    pub fn push_decal(&mut self, decal: Decal) {
        if self.advanced && self.quality.decals && self.frustum.contains_sphere(decal.pos, decal.radius * 1.4) {
            self.decals.push(decal);
        }
    }

    /// Queues a burst of GPU-simulated depth-colliding particles (sparks, debris, embers, spray).
    pub fn push_particle_burst(&mut self, burst: ParticleBurst) {
        if self.advanced && self.quality.gpu_particles && self.frustum.contains_sphere(burst.pos, burst.spread * 2.0 + 4.0) {
            self.gpu_particles.push_burst(burst);
        }
    }

    /// Queues a proxy box occluder for the lightweight world-space SDF GI tracer.
    pub fn push_gi_occluder(&mut self, occluder: GiOccluder) {
        if !self.advanced || !self.quality.world_gi {
            return;
        }
        let d2 = occluder.center.distance_squared(self.camera_pos);
        if d2 > 95.0 * 95.0 {
            return;
        }
        if self.gi_occluders.len() < MAX_GI_OCCLUDERS {
            self.gi_occluders.push(occluder);
            self.gi_occluder_dist2.push(d2);
        } else {
            let (far, far_d2) = self
                .gi_occluder_dist2
                .iter()
                .copied()
                .enumerate()
                .fold((0, f32::MIN), |best, (i, d)| if d > best.1 { (i, d) } else { best });
            if d2 < far_d2 {
                self.gi_occluder_dist2[far] = d2;
                self.gi_occluders[far] = occluder;
            }
        }
    }

    /// Queues a local environment / cubemap probe for zone-accurate specular reflections and ambient fill.
    pub fn push_env_probe(&mut self, probe: EnvProbe) {
        if !self.advanced || !self.quality.local_probes || probe.radius <= 0.5 {
            return;
        }
        let d2 = probe.pos.distance_squared(self.camera_pos);
        let reach = probe.radius + 35.0;
        if d2 > reach * reach {
            return;
        }
        if self.env_probes.len() < MAX_ENV_PROBES {
            self.env_probes.push(probe);
            self.env_probe_dist2.push(d2);
        } else {
            let (far, far_d2) = self
                .env_probe_dist2
                .iter()
                .copied()
                .enumerate()
                .fold((0, f32::MIN), |best, (i, d)| if d > best.1 { (i, d) } else { best });
            if d2 < far_d2 {
                self.env_probe_dist2[far] = d2;
                self.env_probes[far] = probe;
            }
        }
    }

    /// Queues a dynamic point light for this frame. Lights outside the view are dropped; up to 128
    /// lights are kept for SRS tiled shading in advanced presets, while the 12 closest always feed
    /// the classic `TOASTER` / `PHOTOREAL (CLASSIC)` path.
    pub fn push_point_light(&mut self, pos: Vec3, radius: f32, color: [f32; 3], intensity: f32) {
        if intensity <= 0.0 || radius <= 0.0 || !self.frustum.contains_sphere(pos, radius) {
            return;
        }
        let d2 = pos.distance_squared(self.shadow_center);
        let packed = [pos.x, pos.y, pos.z, radius, color[0], color[1], color[2], intensity];
        // Classic 12-light buffer (strictly preserved for TOASTER, CLASSIC, and FAR shading).
        let slot = if self.light_len < MAX_POINT_LIGHTS {
            self.light_len += 1;
            Some(self.light_len - 1)
        } else {
            let (far, far_d2) = self
                .light_dist2
                .iter()
                .copied()
                .enumerate()
                .fold((0, f32::MIN), |best, (i, d)| if d > best.1 { (i, d) } else { best });
            (d2 < far_d2).then_some(far)
        };
        if let Some(slot) = slot {
            self.light_dist2[slot] = d2;
            self.lights[slot] = packed;
        }
        // Extended 128-light buffer for SRS tiled shading.
        if self.ext_lights.len() < MAX_LOCAL_POINT_LIGHTS {
            self.ext_lights.push(packed);
            self.ext_light_dist2.push(d2);
        } else {
            let (far, far_d2) = self
                .ext_light_dist2
                .iter()
                .copied()
                .enumerate()
                .fold((0, f32::MIN), |best, (i, d)| if d > best.1 { (i, d) } else { best });
            if d2 < far_d2 {
                self.ext_light_dist2[far] = d2;
                self.ext_lights[far] = packed;
            }
        }
    }

    /// Queues a physically based LTC rectangular/tube area light (neon billboards, window strips,
    /// fluorescent ceiling tubes) for the advanced renderer.
    pub fn push_area_light(&mut self, light: AreaLight) {
        if !self.advanced || !self.quality.area_lights || light.intensity <= 0.0 || light.radius <= 0.0 {
            return;
        }
        if !self.frustum.contains_sphere(light.center, light.radius) {
            return;
        }
        let d2 = light.center.distance_squared(self.camera_pos);
        if self.area_lights.len() < MAX_AREA_LIGHTS {
            self.area_lights.push(light);
            self.area_light_dist2.push(d2);
        } else {
            let (far, far_d2) = self
                .area_light_dist2
                .iter()
                .copied()
                .enumerate()
                .fold((0, f32::MIN), |best, (i, d)| if d > best.1 { (i, d) } else { best });
            if d2 < far_d2 {
                self.area_light_dist2[far] = d2;
                self.area_lights[far] = light;
            }
        }
    }

    /// Queues a directional spotlight (headlights, searchlights) shaded on surfaces and injected
    /// into the 3D froxel volumetric fog volume.
    pub fn push_spotlight(&mut self, light: SpotLight) {
        if !self.advanced || light.intensity <= 0.0 || light.range <= 0.0 {
            return;
        }
        let dir = light.dir.normalize_or_zero();
        if dir.length_squared() < 0.5 {
            return;
        }
        let bound_center = light.pos + dir * (light.range * 0.5);
        if !self.frustum.contains_sphere(bound_center, light.range * 0.62) {
            return;
        }
        let d2 = light.pos.distance_squared(self.camera_pos);
        let light = SpotLight { dir, ..light };
        if self.spot_lights.len() < MAX_SPOT_LIGHTS {
            self.spot_lights.push(light);
            self.spot_light_dist2.push(d2);
        } else {
            let (far, far_d2) = self
                .spot_light_dist2
                .iter()
                .copied()
                .enumerate()
                .fold((0, f32::MIN), |best, (i, d)| if d > best.1 { (i, d) } else { best });
            if d2 < far_d2 {
                self.spot_light_dist2[far] = d2;
                self.spot_lights[far] = light;
            }
        }
    }

    /// Adds the scene pipelines of the shaders in `dir` as a variant for A/B timing.
    pub fn add_shader_variant(&mut self, dir: &str) {
        let sky = shaders::module(&self.device, "sky_variant", wgsl!(in Some(dir); "common.wgsl", "sky.wgsl"));
        let build = |mode, format| {
            let modules = scene_modules(&self.device, mode, &self.rigs, Some(dir));
            scene_pipelines(&self.device, mode, &self.scene_layout, &modules, &sky, format, Shading::Plain)
        };
        let set = [build(GraphicsMode::Toaster, self.color_format), build(GraphicsMode::Photoreal, self.hdr_format)];
        self.variants.push(set);
    }

    /// Forgets the cached static shadows. Call before `begin_frame` when world props change.
    pub fn invalidate_static_shadows(&mut self) {
        self.static_shadow_key = None;
        self.far_shadow_key = None;
    }

    /// Whether this frame has to rasterize the static casters.
    fn draws_static_casters(&self) -> bool {
        self.static_shadow.is_none() || self.static_shadow_key != Some(self.shadow_key)
    }

    fn draws_far_casters(&self) -> bool {
        self.far_key.is_some() && self.far_key != self.far_shadow_key
    }

    /// Keeps a static caster for the shadow maps that are drawn this frame.
    fn keep_static_caster(&mut self, mesh: MeshIndex, instance: InstanceRaw, center: Vec3, radius: f32) {
        if self.draws_static_casters() && self.casts_into_shadow_map(mesh, center, radius) {
            let caster = self.shadow_mesh(mesh);
            self.static_casters[caster].push(instance);
        }
        if self.draws_far_casters() && self.arena.meshes[mesh.0].traits.casts_shadow && radius > MIN_FAR_CASTER_RADIUS && in_shadow_box(self.far_center, center, radius, FAR_SHADOW) {
            let caster = self.shadow_mesh(mesh);
            self.far_casters[caster].push(instance);
        }
    }

    /// Overrides material texture layers with an optional [`crate::textures::TexturePack`],
    /// or restores the default procedural textures when `None`.
    pub fn set_texture_pack(&mut self, pack: Option<&crate::textures::TexturePack<'static>>) {
        self.materials.set_pack(pack);
    }

    /// Changes [`Options::compress_textures`] while running.
    pub fn set_compress_textures(&mut self, on: bool) {
        self.materials.set_compressed(&self.device, on);
    }

    /// GPU memory of the material textures.
    pub fn material_texture_bytes(&self) -> u64 {
        self.materials.bytes()
    }

    /// Set before begin_frame. Only affects camera visibility, never shadow submissions.
    pub fn set_cpu_assist(&mut self, forced: Option<bool>, previous_frame_ms: f32) {
        self.assist = if let Some(active) = forced {
            self.adaptive = Default::default();
            active
        } else {
            self.adaptive.step(previous_frame_ms, self.occluded)
        };
    }

    pub fn cpu_assist_active(&self) -> bool {
        self.assist
    }

    /// Before begin_frame, opt into using visible rigid static surfaces as
    /// occluders for later submissions. Leave off for custom occluder lists.
    pub fn use_static_occluders(&mut self, enabled: bool) {
        self.automatic_surfaces = enabled;
    }

    pub fn occluded_instances(&self) -> u32 {
        self.occluded
    }

    /// Configures volumetric clouds, moving 3D mist, cloud lightning flash, and space storms.
    /// Applied on the current frame's uniform immediately and persisted across frames until changed.
    pub fn set_atmosphere_fx(&mut self, fx: AtmosphereFx) {
        self.atmosphere_fx = fx;
        self.uniform.cloud_params = [
            fx.cloud_coverage.clamp(0.0, 1.0),
            fx.cloud_thickness.clamp(0.2, 2.5),
            fx.cloud_altitude.clamp(40.0, 2400.0),
            fx.cloud_type.min(4) as f32,
        ];
        self.uniform.cloud_flash = fx.cloud_flash;
        self.uniform.mist_params = [
            fx.mist_speed.max(0.0),
            fx.mist_height.clamp(0.5, 40.0),
            fx.wind[0],
            fx.wind[1],
        ];
        self.uniform.space_params = [fx.space_storm.max(0.0), 0.0, 0.0, 0.0];
        if let Some(fv) = &mut self.froxel_view {
            fv.mist_speed = fx.mist_speed;
            fv.mist_height = fx.mist_height;
            fv.wind = fx.wind;
        }
    }

    /// Configures conservative indoor room/window portal culling for the current frame.
    /// Pass `None` to disable portal culling (cleared automatically on `begin_frame`).
    pub fn set_indoor_portals(&mut self, room_aabb: Option<(Vec3, Vec3)>, portals: &[RoomPortal]) {
        match room_aabb {
            Some((room_min, room_max)) => {
                self.portal_culler.set(self.camera_pos, &self.frustum, room_min, room_max, portals);
            }
            None => self.portal_culler.clear(),
        }
    }

    /// Whether indoor room/window portal culling is currently active this frame.
    pub fn indoor_portals_active(&self) -> bool {
        self.portal_culler.is_active()
    }

    /// Register an opaque box or planar rectangle guaranteed to be drawn this frame.
    pub fn occluder(&mut self, min: Vec3, max: Vec3) {
        if self.assist {
            self.occlusion.insert(min, max);
        }
    }

    fn occluded(&mut self, center: Vec3, radius: f32) -> bool {
        if self.assist && radius > 0.0 {
            self.occlusion.build_hierarchy();
            if self.occlusion.hidden(center, radius) {
                self.occluded += 1;
                return true;
            }
        }
        false
    }

    /// Submits an instance that may move from one frame to the next.
    pub fn submit(&mut self, mesh: impl Into<MeshIndex>, instance: InstanceRaw, center: Vec3, radius: f32) {
        let mesh = mesh.into();
        self.submit_visible(mesh, instance, center, radius, false);
        if self.casts_into_shadow_map(mesh, center, radius) && self.shadow_reaches_view(center, radius) {
            let caster = self.shadow_mesh(mesh);
            self.dynamic_casters[caster].push(instance);
        }
    }

    /// Rain intensity for water surface normals in the current frame.
    pub fn set_water_rain(&mut self, intensity: f32) {
        self.uniform.water_bodies[3] = intensity.clamp(0.0, 1.0);
    }

    /// Submit an expanding surface ring after submitting the water bodies for this frame.
    pub fn push_water_ripple(&mut self, center: Vec3, radius: f32, width: f32, strength: f32) {
        self.push_water_contact(center, radius, width, strength, Vec2::ZERO);
    }

    /// Submit a pair of spreading wake arms behind a hull's direction of travel.
    pub fn push_water_wake(&mut self, center: Vec3, length: f32, width: f32, strength: f32, course: Vec2) {
        if let Some(course) = course.try_normalize() {
            self.push_water_contact(center, length, width, strength, course);
        }
    }

    fn push_water_contact(&mut self, center: Vec3, radius: f32, width: f32, strength: f32, course: Vec2) {
        if self.water_ripples.len() == MAX_WATER_RIPPLES || !center.is_finite()
            || !radius.is_finite() || !width.is_finite() || !strength.is_finite()
            || radius <= 0.0 || width <= 0.0 || strength <= 0.0
        {
            return;
        }
        let body_id = self.water_bodies.iter().position(|body| {
            let [x, level, z, radius] = body.bounds;
            (center.y - level).abs() < 0.001
                && (center.x - x).powi(2) + (center.z - z).powi(2) <= radius * radius
        });
        if body_id.is_none() && center.y.abs() >= 0.001 {
            return;
        }
        let index = body_id.map_or(0, |i| i + 1);
        self.water_ripples.push([[center.x, center.z, radius, width], [strength.min(0.35), index as f32, course.x, course.y]]);
    }

    /// Submits a bounded water surface. The mesh must be marked as water.
    /// The transform places its flat surface at the body's level.
    pub fn submit_water_body(&mut self, mesh: impl Into<MeshIndex>, instance: InstanceRaw, body: WaterBody) {
        self.submit_water_body_with_shore(mesh, instance, body, (body.center.y, 0.0));
    }

    /// Submit water with a retained shoreline level and wetness from ShoreWetness.
    pub fn submit_water_body_with_shore(&mut self, mesh: impl Into<MeshIndex>, instance: InstanceRaw, body: WaterBody, shore: (f32, f32)) {
        self.submit_water_body_styled(mesh, instance, body, shore, 1.0);
    }

    /// Submit water with a retained shoreline level, wetness and per-body ripple/wave scale.
    pub fn submit_water_body_styled(&mut self, mesh: impl Into<MeshIndex>, mut instance: InstanceRaw, body: WaterBody, shore: (f32, f32), wave_scale: f32) {
        let mesh = mesh.into();
        if self.water_bodies.len() == MAX_WATER_BODIES
            || !self.arena.meshes[mesh.0].traits.water
            || !body.center.is_finite() || !body.radius.is_finite() || body.radius <= 0.0
        {
            return;
        }
        let mut uniform = WaterBodyUniform::from(body);
        let ws = if wave_scale.is_finite() { wave_scale.clamp(0.0, 2.5) } else { 1.0 };
        let (peak, wet) = if shore.0.is_finite() && shore.1.is_finite() && shore.1 > 0.0 {
            (shore.0.max(body.center.y), shore.1.min(1.0))
        } else {
            (body.center.y, 0.0)
        };
        uniform.shore = [peak, wet, ws, 1.0];
        self.water_bodies.push(uniform);
        instance.set_water_index(self.water_bodies.len());
        self.submit_visible(mesh, instance, body.center, body.radius, false);
        self.uniform.water_bodies[0] = self.water_bodies.len() as f32;
        self.uniform.water_bodies[1] = self.uniform.water_bodies[1].max(peak + 0.42);
    }

    /// Submits a moving instance together with its previous-frame transform so TAA and motion blur
    /// receive exact per-object screen-space velocity vectors.
    pub fn submit_moving(&mut self, mesh: impl Into<MeshIndex>, instance: InstanceRaw, prev_model: Mat4, center: Vec3, radius: f32) {
        let mesh = mesh.into();
        let lod = self.submit_visible(mesh, instance, center, radius, false);
        if let Some(lod) = lod {
            if self.advanced && self.quality.uses_velocity() && !self.arena.meshes[mesh.0].traits.water {
                let vel = VelocityInstance::from_instance(instance, prev_model);
                if velocity_differs(&vel) {
                    self.pending_velocity[mesh.0][lod % MAX_LODS].push(vel);
                }
            }
        }
        if self.casts_into_shadow_map(mesh, center, radius) && self.shadow_reaches_view(center, radius) {
            let caster = self.shadow_mesh(mesh);
            self.dynamic_casters[caster].push(instance);
        }
    }

    /// Submits an instance that never changes: its shadow is cached.
    pub fn submit_static(&mut self, mesh: impl Into<MeshIndex>, instance: InstanceRaw, center: Vec3, radius: f32) {
        let mesh = mesh.into();
        self.submit_visible(mesh, instance, center, radius, true);
        self.keep_static_caster(mesh, instance, center, radius);
        if self.advanced && self.quality.world_gi && (1.8..=42.0).contains(&radius) {
            let gpu_mesh = &self.arena.meshes[mesh.0];
            if gpu_mesh.chunks.is_empty() && !gpu_mesh.traits.water && gpu_mesh.traits.kind != MeshKind::Grass {
                let half = Vec3::splat(radius * 0.62);
                self.push_gi_occluder(GiOccluder { center, half_extents: half, albedo_luma: 0.42 });
            }
        }
    }

    /// The shadow of a static instance that is not drawn itself.
    pub fn submit_static_shadow(&mut self, mesh: impl Into<MeshIndex>, instance: InstanceRaw, center: Vec3, radius: f32) {
        self.keep_static_caster(mesh.into(), instance, center, radius);
    }

    fn submit_visible(&mut self, mesh: MeshIndex, instance: InstanceRaw, center: Vec3, radius: f32, rigid: bool) -> Option<usize> {
        if self.dump_request.is_some() {
            self.dump_all.push((mesh.0, instance));
        }
        if radius > 0.0 && !self.frustum.contains_sphere(center, radius) {
            self.culled_count += 1;
            return None;
        }
        let d2 = center.distance_squared(self.camera_pos);
        if radius > 0.0 && radius * radius < d2 * self.min_angle * self.min_angle {
            self.culled_count += 1;
            return None;
        }
        if self.portal_culler.culls(center, radius) || self.occluded(center, radius) {
            self.culled_count += 1;
            return None;
        }
        let mesh_idx = mesh.0;
        if rigid && self.advanced && self.quality.impostors && radius > 0.0 {
            let scale = instance.max_scale();
            if self.impostors.try_submit(mesh_idx, instance.translation(), scale, instance.yaw(), instance.tint(), d2, self.pixels_per_radian) {
                return None;
            }
        }
        let lod = if radius > 0.0 {
            let mesh = &self.arena.meshes[mesh_idx];
            let scale = instance.max_scale();
            // Culling radii are generous, so the mesh's own bound decides the detail.
            let surface = (d2.sqrt() - radius.min(mesh.radius * scale)).max(0.0) * self.lod_slope / scale;
            pick_lod(&mesh.lods, surface * surface)
        } else {
            0
        };
        let cheap = d2 > self.detail2 && radius > 0.0 && (d2.sqrt() - radius).max(0.0).powi(2) > self.detail2;
        self.pending_instances[mesh_idx][lod + if cheap { MAX_LODS } else { 0 }].push(instance);
        if rigid && self.surfaces_left > 0 && radius > 0.0 && d2 < radius * radius * 400.0 {
            if let Some(triangles) = self.arena.meshes[mesh_idx].surfaces.get(lod) {
                for tri in triangles.iter().take(self.surfaces_left) {
                    self.occlusion.triangle(tri.map(|p| instance.transform_point(p)));
                    self.surfaces_left -= 1;
                }
            }
        }
        Some(lod)
    }

    /// Whether a moving caster's shadow can be on screen. Static casters skip this test, since
    /// their cached map outlives the current view.
    fn shadow_reaches_view(&self, center: Vec3, radius: f32) -> bool {
        radius <= 0.0 || shadow_in_view(&self.frustum, self.sun_dir, center, radius)
    }

    fn casts_into_shadow_map(&self, mesh: MeshIndex, center: Vec3, radius: f32) -> bool {
        self.arena.meshes[mesh.0].traits.casts_shadow
            && !(radius > 0.0 && radius < MIN_CASTER_RADIUS)
            && in_shadow_box(self.shadow_center, center, radius, NEAR_SHADOW)
    }

    /// Mesh that casts the shadow of `mesh`.
    fn shadow_mesh(&self, mesh: MeshIndex) -> usize {
        self.arena.meshes[mesh.0].traits.shadow_mesh.unwrap_or(mesh).0
    }

    /// Camera position of the current frame, for distance-based detail selection.
    pub fn camera_pos(&self) -> Vec3 {
        self.camera_pos
    }

    /// Picks the TOASTER or PHOTOREAL variant of a quality constant.
    pub fn by_mode(&self, values: [f32; 2]) -> f32 {
        values[(self.graphics_mode == GraphicsMode::Photoreal) as usize]
    }

    pub fn submit_uncullable(&mut self, mesh: impl Into<MeshIndex>, instance: InstanceRaw) {
        let mesh_idx = mesh.into().0;
        if self.dump_request.is_some() {
            self.dump_all.push((mesh_idx, instance));
        }
        self.pending_instances[mesh_idx][0].push(instance);
        if self.arena.meshes[mesh_idx].traits.casts_shadow {
            self.dynamic_casters[mesh_idx].push(instance);
        }
    }

    /// Joint offsets of a textured character, or `None` when the procedural soldier must be used.
    pub fn character_frame(&self, id: impl Into<CharacterIndex>) -> Option<Frame> {
        self.characters.as_ref().filter(|_| !self.procedural_soldiers).map(|c| c.frame(id.into().0))
    }

    /// Joints of the T-pose stored with a textured character.
    pub fn character_bind_pose(&self, id: impl Into<CharacterIndex>) -> Option<[Mat4; BONES]> {
        self.characters.as_ref().filter(|_| !self.procedural_soldiers).map(|c| c.bind_pose(id.into().0))
    }

    pub fn submit_character(&mut self, id: impl Into<CharacterIndex>, bones: &[Mat4; BONES], tint: [f32; 4], center: Vec3, radius: f32) {
        self.submit_character_inner(id.into().0, bones, None, tint, center, radius);
    }

    /// Submits a textured character with its previous-frame bone transforms for skeletal velocity vectors.
    pub fn submit_character_moving(&mut self, id: impl Into<CharacterIndex>, bones: &[Mat4; BONES], prev_bones: &[Mat4; BONES], tint: [f32; 4], center: Vec3, radius: f32) {
        let prev = (self.advanced && self.quality.uses_velocity()).then_some(prev_bones);
        self.submit_character_inner(id.into().0, bones, prev, tint, center, radius);
    }

    fn submit_character_inner(&mut self, id: usize, bones: &[Mat4; BONES], prev_bones: Option<&[Mat4; BONES]>, tint: [f32; 4], center: Vec3, radius: f32) {
        let visible = radius <= 0.0
            || (self.frustum.contains_sphere(center, radius)
                && !self.portal_culler.culls(center, radius)
                && !self.occluded(center, radius));
        if !visible {
            self.culled_count += 1;
        }
        let shadow = in_shadow_box(self.shadow_center, center, radius, NEAR_SHADOW) && self.shadow_reaches_view(center, radius);
        let distance = center.distance(self.camera_pos);
        let lod = CHARACTER_LOD_DIST.iter().filter(|&&d| distance > self.by_mode(d)).count();
        let cheap = distance * distance > self.detail2;
        if let Some(c) = self.characters.as_mut().filter(|_| visible || shadow) {
            c.push(id, bones, prev_bones, tint, visible.then_some(lod), shadow, false, cheap);
        }
    }

    /// First-person arms: only the arm triangles, never culled, without a shadow.
    pub fn submit_character_arms(&mut self, id: impl Into<CharacterIndex>, bones: &[Mat4; BONES], tint: [f32; 4]) {
        if let Some(c) = &mut self.characters {
            c.push(id.into().0, bones, None, tint, Some(0), false, true, false);
        }
    }

    /// Uploads or replaces a generic UV-textured, transmissive, or skinned glTF 2.0 PBR asset in `slot`.
    pub fn set_pbr_asset(&mut self, slot: usize, asset: Option<&crate::pbr_asset::PbrAssetData>) {
        self.pbr_assets.set_slot(&self.device, &self.queue, slot, asset);
    }

    /// Queues a generic PBR asset instance for this frame (with optional glTF animation playback).
    pub fn submit_pbr_asset(
        &mut self,
        slot: usize,
        model: Mat4,
        tint: [f32; 4],
        anim_time: Option<f32>,
        clip_index: usize,
        center: Vec3,
        radius: f32,
    ) {
        if radius > 0.0 && (!self.frustum.contains_sphere(center, radius) || self.portal_culler.culls(center, radius)) {
            self.culled_count += 1;
            return;
        }
        self.pbr_assets.submit(slot, model, tint, anim_time, clip_index);
    }

    /// Queues a GPU-animated creature.
    pub fn submit_creature(&mut self, id: impl Into<CreatureIndex>, inst: CreatureInstance, center: Vec3, radius: f32) {
        let id = id.into().0;
        let mesh = self.creatures[id].mesh_far;
        let (visible, level, shadow) = self.classify_creature(mesh, inst.pos_scale[3], center, radius);
        push_creature(&mut self.creatures[id], inst, visible, level, shadow);
    }

    /// Queues a GPU-animated creature together with its previous-frame animation state for velocity vectors.
    pub fn submit_creature_moving(&mut self, id: impl Into<CreatureIndex>, inst: CreatureInstance, prev_inst: CreatureInstance, center: Vec3, radius: f32) {
        let id = id.into().0;
        let mesh = self.creatures[id].mesh_far;
        let (visible, level, shadow) = self.classify_creature(mesh, inst.pos_scale[3], center, radius);
        let batch = &mut self.creatures[id];
        push_creature(batch, inst, visible, level, shadow);
        if visible && self.advanced && self.quality.uses_velocity() && (inst.pos_scale != prev_inst.pos_scale || inst.anim_params != prev_inst.anim_params) {
            match level {
                Some(l) => {
                    let slot = l % MAX_LODS;
                    batch.vel_far_curr[slot].push(inst);
                    batch.vel_far_prev[slot].push(prev_inst);
                }
                None => {
                    batch.vel_near_curr.push(inst);
                    batch.vel_near_prev.push(prev_inst);
                }
            }
        }
    }

    /// Returns (inside frustum, level of the LOD mesh or `None` for the detailed one, inside the
    /// shadow map).
    fn classify_creature(&mut self, mesh_far: usize, scale: f32, center: Vec3, radius: f32) -> (bool, Option<usize>, bool) {
        let visible = radius <= 0.0
            || (self.frustum.contains_sphere(center, radius)
                && !self.portal_culler.culls(center, radius)
                && !self.occluded(center, radius));
        if !visible {
            self.culled_count += 1;
        }
        let switch = self.by_mode(CREATURE_LOD_DIST);
        let d2 = center.distance_squared(self.camera_pos);
        let level = (d2 >= switch * switch).then(|| {
            let allowed = (d2.sqrt() - radius).max(0.0) * self.lod_slope / scale;
            pick_lod(&self.arena.meshes[mesh_far].lods, allowed * allowed) + if d2 > self.detail2 { MAX_LODS } else { 0 }
        });
        let shadow = in_shadow_box(self.shadow_center, center, radius, NEAR_SHADOW) && self.shadow_reaches_view(center, radius);
        (visible, level, shadow)
    }

    /// Queues a soft puff. They are drawn back to front over everything else.
    pub fn submit_sprite(&mut self, sprite: Sprite) {
        if self.sprites.len() < MAX_SPRITES && self.frustum.contains_sphere(Vec3::from(sprite.pos), sprite.size) {
            self.sprites.push(sprite);
        }
    }

    /// The simulated explosions and fires that `submit_plume` plays.
    pub fn set_smoke_sheet(&mut self, sheet: SmokeSheet<'static>) {
        self.smoke.set_sheet(sheet);
    }

    /// Whether plumes are drawn. If not, the caller makes its smoke out of soft puffs.
    pub fn draws_plumes(&self) -> bool {
        self.advanced && self.quality.smoke_sheets && self.smoke.has_sheet()
    }

    /// Queues a simulated plume. It is mixed with the soft puffs from back to front.
    pub fn submit_plume(&mut self, plume: Plume) {
        if self.draws_plumes() && self.frustum.contains_sphere(plume.pos + Vec3::Y * 7.0 * plume.scale, 12.0 * plume.scale) {
            self.smoke.push(plume);
        }
    }

    /// Waits until the next frame can start and takes its image, unless it is already held.
    /// While it is on, frames are drawn to an image of their own and the window keeps what it shows: for
    /// pictures from another place with `screenshot_request`. Draw them between `acquire` and the frame
    /// of the window.
    pub fn draw_apart(&mut self, on: bool) {
        if on == self.draws_apart {
            return;
        }
        self.draws_apart = on;
        // Neither view can use the last frame of the other.
        self.post.forget();
        if on && self.apart.is_none() {
            self.apart = Some(self.device.create_texture(&target_like(&self.config)));
        }
    }

    /// Called right after presenting, before input is read and the world moves, so a frame shows
    /// the newest state instead of one that already waited a whole refresh.
    /// Returns false when the next frame cannot be drawn.
    pub fn acquire(&mut self) -> Result<bool, wgpu::SurfaceError> {
        let Some(surface) = &self.surface else {
            return Ok(true);
        };
        if self.frame.is_some() {
            return Ok(true);
        }
        let start = web_time::Instant::now();
        // Stay one frame ahead of the GPU. With a longer queue the driver blocks the loop and then
        // releases several frames at once, which shows as 1 ms and 40 ms frames.
        // Browsers pace frames on their own and never block.
        if let Some(index) = self.submitted[0].take().filter(|_| cfg!(not(target_arch = "wasm32"))) {
            let _ = self.device.poll(wgpu::Maintain::WaitForSubmissionIndex(index));
        }
        let result = surface.get_current_texture();
        self.timings.acquire = lap(start);
        match result {
            Ok(frame) => {
                self.frame = Some(frame);
                Ok(true)
            }
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.resize(self.size.0, self.size.1);
                Ok(false)
            }
            Err(wgpu::SurfaceError::Timeout | wgpu::SurfaceError::Other) => Ok(false),
            Err(e @ wgpu::SurfaceError::OutOfMemory) => Err(e),
        }
    }

    /// Draws the submitted scene and presents the image taken by `acquire`.
    pub fn render(&mut self) -> RenderStats {
        // Lay out the instance buffer: main batches by detail level, then moving and static casters.
        self.draw_batches.clear();
        self.shadow_batches.clear();
        let mut packed = 0;
        let mut batch = |mesh_idx, lod, bucket: &[InstanceRaw]| {
            let start = packed;
            packed += bucket.len() as u32;
            (packed > start).then_some(DrawBatch { mesh_idx, lod, start, end: packed })
        };

        // Finest level first, which is roughly front to back.
        for lod in 0..BUCKETS {
            for (mesh_idx, levels) in self.pending_instances.iter().enumerate() {
                self.draw_batches.extend(batch(mesh_idx, lod, &levels[lod]));
            }
        }
        // The hidden ones are left out on the GPU, except for cost measurements that skip parts.
        let mut hiz = self.hiz.take();
        let mut culling = hiz.as_mut().filter(|_| self.skip == 0 && self.plain.as_ref().map_or(true, |p| p.readable));
        if let Some(h) = &mut culling {
            h.start();
            for b in &self.draw_batches {
                let mesh = &self.arena.meshes[b.mesh_idx];
                if mesh.chunks.is_empty() && !mesh.traits.water {
                    h.add(mesh, b.lod, b.start, b.end);
                }
            }
        }
        let mut culling = culling.filter(|h| !h.is_empty());
        let main_instances = self.draw_batches.last().map_or(0, |b| b.end);

        // Ends of the moving casters and of the static ones of the near map
        let mut ends = [0; 3];
        for (k, casters) in [&self.dynamic_casters, &self.static_casters, &self.far_casters].into_iter().enumerate() {
            for (mesh_idx, bucket) in casters.iter().enumerate() {
                self.shadow_batches.extend(batch(mesh_idx, 0, bucket));
            }
            ends[k] = self.shadow_batches.len();
        }

        let total_packed = self.shadow_batches.last().map_or(main_instances, |b| b.end) as usize;
        if total_packed > 0 {
            self.ensure_instance_capacity(total_packed);
        }
        self.velocity_batches.clear();
        let mut vel_packed = 0u32;
        for lod in 0..MAX_LODS {
            for (mesh_idx, levels) in self.pending_velocity.iter().enumerate() {
                let len = levels[lod].len() as u32;
                if len > 0 {
                    self.velocity_batches.push(DrawBatch { mesh_idx, lod, start: vel_packed, end: vel_packed + len });
                    vel_packed += len;
                }
            }
        }
        if vel_packed as usize > self.velocity_capacity {
            self.velocity_capacity = (vel_packed as usize).max(64).next_power_of_two();
            self.velocity_buffer = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("velocity_instance_buffer"),
                size: (self.velocity_capacity * std::mem::size_of::<VelocityInstance>()) as wgpu::BufferAddress,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        let eye = self.camera_pos;
        self.sprites.sort_unstable_by(|a, b| Vec3::from(b.pos).distance_squared(eye).total_cmp(&Vec3::from(a.pos).distance_squared(eye)));
        self.smoke.sort(eye);
        if !self.hud_vertices.is_empty() {
            self.ensure_hud_capacity(self.hud_vertices.len());
        }

        let mut palette = self.ocean.config().palette;
        let custom_palette = palette != WaterPalette::LEGACY;
        if self.advanced || custom_palette {
            palette.scatter = self.sea_scatter.unwrap_or(palette.scatter);
        }
        let optics = palette.lanes(custom_palette);
        [self.uniform.water_extinction, self.uniform.water_scatter, self.uniform.water_sss, self.uniform.water_foam] = optics;
        let has_refractive_water = (self.uniform.light_count[1] > 0.5
            && self.uniform.sea[13][2] == 0.0 && palette.refraction > 0.0)
            || self.water_bodies.iter().any(|body| body.optics[1][3] > 0.0);
        let refract_water = self.can_refract_water && self.advanced && self.quality.water_refraction
            && has_refractive_water && self.uniform.light_count[2] == 0.0
            && self.draw_batches.iter().any(|b| self.arena.meshes[b.mesh_idx].traits.water)
            && self.skip & ((1 << 6) | 1) == 0;
        if refract_water {
            self.prepare_water_refraction();
        } else if let Some(state) = &mut self.water_refraction {
            state.snapshot = None;
        }
        self.uniform.water_bodies[2] = u8::from(refract_water) as f32;
        self.uniform.light_count[0] = self.light_len as f32;
        self.uniform.fx[9][1] = self.materials.extra_mips() as f32;
        for (i, l) in self.lights[..self.light_len].iter().enumerate() {
            self.uniform.point_lights[i * 2] = [l[0], l[1], l[2], l[3]];
            self.uniform.point_lights[i * 2 + 1] = [l[4], l[5], l[6], l[7]];
        }
        self.uniform.fx[9][0] = self.capsule_len as f32;
        self.uniform.capsules[..self.capsule_len].copy_from_slice(&self.capsules[..self.capsule_len]);
        self.uniform.foliage_blasts[..self.foliage_blast_len].copy_from_slice(&self.foliage_blasts[..self.foliage_blast_len]);
        self.uniform.foliage_blast_strength = self.foliage_blast_strength;
        if self.advanced {
            let q = self.governor.adjust(self.quality);
            let drawn = self.post.drawn;
            let tile_cols = drawn.0.div_ceil(TILE_SIZE).max(1);
            let tile_rows = drawn.1.div_ceil(TILE_SIZE).max(1);
            let fdims = self.local_lights.froxel_dims();
            let froxel_on = self.froxel_view.is_some();
            let u = &mut self.local_lights_uniform;
            u.counts = [
                self.ext_lights.len() as u32,
                self.area_lights.len() as u32,
                self.spot_lights.len() as u32,
                q.srs_lights,
            ];
            u.params = [0.5, 130.0, self.froxel_view.as_ref().map_or(0.0, |v| v.fog_density), froxel_on as u32 as f32];
            u.tiles = [tile_cols, tile_rows, fdims.0, fdims.1];
            u.grid = [
                fdims.2,
                self.local_lights.has_tiles() as u32,
                (q.area_lights && !self.area_lights.is_empty()) as u32,
                (!self.spot_lights.is_empty()) as u32,
            ];
            for (i, l) in self.ext_lights.iter().enumerate() {
                self.light_data_cpu[i * 2] = [l[0], l[1], l[2], l[3]];
                self.light_data_cpu[i * 2 + 1] = [l[4], l[5], l[6], l[7]];
            }
            const ROW1: usize = 256;
            for (i, a) in self.area_lights.iter().enumerate() {
                let right = a.right.normalize_or(Vec3::X);
                let up = a.up.normalize_or(Vec3::Y);
                let signed_i = if a.two_sided { -a.intensity.abs() } else { a.intensity.abs() };
                self.light_data_cpu[ROW1 + i * 4] = [a.center.x, a.center.y, a.center.z, a.half_size[0].max(0.02)];
                self.light_data_cpu[ROW1 + i * 4 + 1] = [right.x, right.y, right.z, a.half_size[1].max(0.02)];
                self.light_data_cpu[ROW1 + i * 4 + 2] = [up.x, up.y, up.z, a.radius];
                self.light_data_cpu[ROW1 + i * 4 + 3] = [a.color[0], a.color[1], a.color[2], signed_i];
            }
            for (i, s) in self.spot_lights.iter().enumerate() {
                self.light_data_cpu[ROW1 + 96 + i * 4] = [s.pos.x, s.pos.y, s.pos.z, s.range];
                self.light_data_cpu[ROW1 + 96 + i * 4 + 1] = [s.dir.x, s.dir.y, s.dir.z, s.outer_cos];
                self.light_data_cpu[ROW1 + 96 + i * 4 + 2] = [s.color[0], s.color[1], s.color[2], s.intensity];
                self.light_data_cpu[ROW1 + 96 + i * 4 + 3] = [s.inner_cos, s.volumetric, 0.0, 0.0];
            }
            const ROW2: usize = 512;
            let probe_count = if q.local_probes && !self.env_probes.is_empty() {
                self.world_gi.pack_probes(&self.env_probes, &self.ext_lights, &mut self.light_data_cpu[ROW2..])
            } else {
                0
            };
            // Pack up to 16 dense smoke plumes for analytical translucent smoke shadows (row 2, texels 32..63).
            let mut smoke_count = 0u32;
            if q.smoke_shadows {
                for s in &self.sprites {
                    if smoke_count >= 16 {
                        break;
                    }
                    if s.heat <= 0.12 && s.size >= 0.85 && s.color[3] >= 35 {
                        let op = (s.color[3] as f32 / 255.0) * (1.0 - s.erosion).clamp(0.0, 1.0) * 0.58;
                        if op > 0.08 {
                            let bx = ROW2 + 32 + smoke_count as usize * 2;
                            self.light_data_cpu[bx] = [s.pos[0], s.pos[1], s.pos[2], s.size * 1.15];
                            self.light_data_cpu[bx + 1] = [s.color[0] as f32 / 255.0, s.color[1] as f32 / 255.0, s.color[2] as f32 / 255.0, op];
                            smoke_count += 1;
                        }
                    }
                }
            }
            if q.smoke_shadows {
                for p in self.smoke.plumes().iter().filter(|p| p.color[3] >= 60).take(16 - smoke_count as usize) {
                    let bx = ROW2 + 32 + smoke_count as usize * 2;
                    let at = p.pos + Vec3::Y * 4.0 * p.scale;
                    self.light_data_cpu[bx] = [at.x, at.y, at.z, 4.2 * p.scale];
                    self.light_data_cpu[bx + 1] = [p.color[0] as f32 / 255.0, p.color[1] as f32 / 255.0, p.color[2] as f32 / 255.0, 0.5 * p.color[3] as f32 / 255.0 * (1.0 - p.erosion).clamp(0.0, 1.0)];
                    smoke_count += 1;
                }
            }
            let fft_ocean_active = q.fft_ocean && self.ocean.is_active() && self.uniform.light_count[1] > 0.5 && self.uniform.sea[13][2] == 0.0;
            let flags = (q.uses_rough_ssr() as u32)
                | (((q.world_gi && self.world_gi.is_active()) as u32) << 1)
                | ((fft_ocean_active as u32) << 2)
                | (((q.parallax && q.pom_self_shadow) as u32) << 3)
                | ((q.snow_ice as u32) << 4);
            u.extra = [probe_count, smoke_count, flags, if q.snow_ice { self.snow_cover.to_bits() } else { 0 }];
            let has_row2 = probe_count > 0 || smoke_count > 0;
            let has_row1 = !self.area_lights.is_empty() || !self.spot_lights.is_empty();
            if has_row2 || has_row1 || !self.ext_lights.is_empty() {
                let rows = if has_row2 { 3 } else if has_row1 { 2 } else { 1 };
                self.local_lights.upload_data(&self.queue, &self.light_data_cpu, rows);
            }
        }
        if let Some((dir, meshes)) = self.dump_request.take() {
            match self.dump_scene(&dir, &meshes) {
                Ok(()) => println!("[console] scene written to {}", dir.display()),
                Err(e) => println!("[console] scene export failed: {e}"),
            }
        }
        let output = if self.draws_apart { None } else { self.frame.take() };
        let t_encode = web_time::Instant::now();
        let target = output.as_ref().map(|o| &o.texture)
            .or(self.apart.as_ref().filter(|_| self.draws_apart))
            .or(self.offscreen.as_ref()).expect("configured render target");
        let color_view = target
            .create_view(&wgpu::TextureViewDescriptor { format: Some(self.color_format), ..Default::default() });

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame_encoder"),
            });

        // Uploads go straight into mapped staging memory, ahead of the passes that read them.
        let (dynamic, statics) = self.shadow_batches.split_at(ends[0]);
        let (statics, far_statics) = statics.split_at(ends[1] - ends[0]);
        let buckets = self
            .draw_batches
            .iter()
            .map(|b| &self.pending_instances[b.mesh_idx][b.lod])
            .chain(dynamic.iter().map(|b| &self.dynamic_casters[b.mesh_idx]))
            .chain(statics.iter().map(|b| &self.static_casters[b.mesh_idx]))
            .chain(far_statics.iter().map(|b| &self.far_casters[b.mesh_idx]));
        let mut uploader = Uploader { belt: &mut self.belt, device: &self.device, encoder: &mut encoder };
        uploader.write(&self.instance_buffer, total_packed, buckets.map(Vec::as_slice));
        if vel_packed > 0 {
            let vel_buckets = self.velocity_batches.iter().map(|b| self.pending_velocity[b.mesh_idx][b.lod].as_slice());
            uploader.write(self.velocity_buffer.as_ref().unwrap(), vel_packed as usize, vel_buckets);
        }
        uploader.write(&self.scene_buffer, 1, [std::slice::from_ref(&self.uniform)]);
        if !self.water_bodies.is_empty() {
            uploader.write(&self.water_buffer, self.water_bodies.len(), [self.water_bodies.as_slice()]);
        }
        let count = [self.water_ripples.len() as f32, 0.0, 0.0, 0.0];
        let rings: &[[f32; 4]] = bytemuck::cast_slice(&self.water_ripples);
        uploader.write_at(&self.water_buffer, WATER_BODY_BYTES as u64, 1 + rings.len(), [std::slice::from_ref(&count), rings]);
        if self.advanced {
            uploader.write(&self.local_lights.buffer, 1, [std::slice::from_ref(&self.local_lights_uniform)]);
        }
        let far_uniform = SceneUniform { light_view_proj: self.uniform.far_light_view_proj, ..self.uniform };
        let draws_far = self.far_key.is_some() && self.far_key != self.far_shadow_key;
        if let Some(f) = self.far_shadow.as_ref().filter(|_| draws_far) {
            uploader.write(&f.uniform, 1, [std::slice::from_ref(&far_uniform)]);
        }
        uploader.write(&self.sprite_buffer, self.sprites.len(), [self.sprites.as_slice()]);
        uploader.write(&self.hud_buffer, self.hud_vertices.len(), [self.hud_vertices.as_slice()]);
        self.creatures.iter_mut().for_each(|b| b.upload(&mut uploader));
        self.belt.finish();
        if let Some(c) = &mut self.characters {
            c.upload(&self.device, &self.queue);
        }
        self.pbr_assets.upload(&self.device, &self.queue);
        if self.advanced {
            self.impostors.upload(&self.queue);
            self.decals.upload(&self.queue);
            self.smoke.upload(&self.queue);
        }
        let character_count = self.characters.as_ref().map_or(0, |c| c.visible());
        let creature_count: u32 = self.creatures.iter().map(CreatureBatch::visible).sum();

        let mut draw_calls = 0_u32;
        let mut triangles = 0_u32;
        if let Some(h) = &mut culling {
            let drawn = if self.advanced { self.post.drawn } else { self.size };
            h.upload(&self.device, &self.queue, &mut encoder, &self.instance_buffer, Mat4::from_cols_array_2d(&self.uniform.view_proj), drawn);
            h.test_first(&mut encoder);
        }

        let draws_statics = self.static_shadow.is_some() && self.draws_static_casters();
        let photoreal = self.graphics_mode == GraphicsMode::Photoreal;
        if let Some(t) = &mut self.gpu_timer {
            let (q, fancy) = (&self.quality, self.advanced);
            let plain = photoreal && !fancy;
            t.begin([
                draws_statics,
                true,
                true,
                plain,
                plain,
                plain,
                photoreal,
                q.reads_screen() && fancy,
                q.reads_screen() && fancy,
                q.light_shafts > 0 && fancy,
                q.keeps_history() && fancy,
                q.bloom_levels > 0 && fancy,
            ]);
        }

        // Pass 1: shadow map. Static casters come from the cache (or are drawn here on GL), moving
        // ones on top.
        {
            let (dynamic, statics) = self.shadow_batches.split_at(ends[0]);
            let (statics, far_statics) = statics.split_at(ends[1] - ends[0]);
            if let Some(far) = self.far_shadow.as_ref().filter(|_| draws_far) {
                let mut pass = self.begin_shadow_pass(&mut encoder, &far.view, wgpu::LoadOp::Clear(1.0), None);
                pass.set_bind_group(0, &far.group, &[]);
                let (calls, tris) = self.draw_casters(&mut pass, far_statics);
                draw_calls += calls;
                triangles += tris;
            }
            if let Some(cache) = &self.static_shadow {
                if draws_statics {
                    let mut pass = self.begin_shadow_pass(&mut encoder, &cache.view, wgpu::LoadOp::Clear(1.0), Some(0));
                    let (calls, tris) = self.draw_casters(&mut pass, statics);
                    draw_calls += calls;
                    triangles += tris;
                }
            }
            {
                let mut pass = self.begin_shadow_pass(&mut encoder, &self.shadow_view, wgpu::LoadOp::Clear(1.0), Some(1));
                let statics = match &self.static_shadow {
                    // Cheaper than a texture copy on a UHD 620, with the same depths.
                    Some(cache) => {
                        pass.set_pipeline(&cache.restore_pipeline);
                        pass.set_bind_group(0, &cache.restore_input, &[]);
                        pass.draw(0..3, 0..1);
                        pass.set_bind_group(0, &self.shadow_bind_group, &[]);
                        &[][..]
                    }
                    None => statics,
                };
                for batch in &self.creatures {
                    let (calls, tris) = batch.draw_shadow(&mut pass, &self.arena, &self.creature_shadow_pipelines[batch.rig]);
                    draw_calls += calls;
                    triangles += tris;
                }
                for (calls, tris) in [
                    self.draw_casters(&mut pass, statics),
                    self.draw_casters(&mut pass, dynamic),
                    // Last: characters bind their own vertex and index buffers.
                    self.characters.as_ref().map_or((0, 0), |c| c.draw_shadow(&mut pass)),
                ] {
                    draw_calls += calls;
                    triangles += tris;
                }
            }
        }

        // The advanced renderer knows the depth of the scene, and what it hides, before shading it.
        let skips = |bit: u32| self.skip >> bit & 1 != 0;
        let fancy = self.fancy.as_ref().filter(|_| self.advanced);
        let scene_group = match &self.fancy_groups {
            Some(groups) if self.advanced => &groups[self.post.turn()],
            _ => &self.scene_bind_group,
        };
        let depth_first = fancy.is_some() && self.quality.reads_screen();
        if let Some(f) = fancy {
            if self.quality.environment {
                let u = &self.uniform;
                self.post.draw_sky(&mut encoder, &f.sky_image, &self.scene_bind_group, &[u.sun_dir, u.sun_color, u.sky_color, u.ground_color, u.fog_color]);
            }
            if depth_first {
                // In two halves when what is hidden is left out: the first one says what hides.
                let begin = |encoder: &mut wgpu::CommandEncoder, first: bool, last: bool| {
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("depth_pass"),
                        color_attachments: &[],
                        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                            view: self.post.depth(),
                            depth_ops: Some(wgpu::Operations { load: if first { wgpu::LoadOp::Clear(1.0) } else { wgpu::LoadOp::Load }, store: wgpu::StoreOp::Store }),
                            stencil_ops: None,
                        }),
                        timestamp_writes: self.gpu_timer.as_ref().and_then(|t| t.span(7, first, last)),
                        occlusion_query_set: None,
                    }).forget_lifetime();
                    let (w, h) = self.post.drawn;
                    pass.set_viewport(0.0, 0.0, w as f32, h as f32, 0.0, 1.0);
                    // It reads nothing that this frame has yet to draw: only the vertices use the group.
                    pass.set_bind_group(0, &self.scene_bind_group, &[]);
                    pass
                };
                let mut pass = begin(&mut encoder, true, culling.is_none());
                if let Some(c) = self.characters.as_ref().filter(|_| !skips(3)) {
                    let (calls, tris) = c.draw_depth(&mut pass);
                    draw_calls += calls;
                    triangles += tris;
                }
                self.arena.bind(&mut pass);
                for batch in self.creatures.iter().filter(|_| !skips(4)) {
                    let pipe = &f.depth.creatures[batch.rig];
                    let (calls, tris) = batch.draw(&mut pass, &self.arena, pipe, pipe);
                    draw_calls += calls;
                    triangles += tris;
                }
                pass.set_pipeline(&f.depth.statics);
                if let Some(h) = &mut culling {
                    draw_calls += h.draw(&mut pass, 0, true, true);
                    drop(pass);
                    h.test_second(&self.device, &mut encoder, self.post.depth());
                    pass = begin(&mut encoder, false, true);
                    self.arena.bind(&mut pass);
                    pass.set_pipeline(&f.depth.statics);
                    draw_calls += h.draw(&mut pass, 1, true, true);
                }
                pass.set_vertex_buffer(1, self.instance_buffer.slice(..));
                for batch in &self.draw_batches {
                    let mesh = &self.arena.meshes[batch.mesh_idx];
                    if mesh.traits.water || culling.is_some() && mesh.chunks.is_empty() {
                        continue;
                    }
                    let instances = batch.start..batch.end;
                    let (calls, tris) = if mesh.chunks.is_empty() {
                        let range = mesh.lods[batch.lod % MAX_LODS].range.clone();
                        let tris = range.len() as u32 / 3 * instances.len() as u32;
                        self.arena.draw(&mut pass, mesh, range, instances);
                        (1, tris)
                    } else {
                        let view = TerrainView { frustum: &self.frustum, eye: self.camera_pos, lod_slope: self.lod_slope, from2: 0.0, to2: f32::MAX };
                        draw_terrain_chunks(&mut pass, &self.arena, mesh, &view, instances)
                    };
                    draw_calls += calls;
                    triangles += tris;
                }
            }
            self.post.draw_half_depth(&mut encoder, self.gpu_timer.as_ref());
            if let Some(gv) = &self.gi_view {
                self.world_gi.dispatch(&self.queue, &mut encoder, gv, &self.gi_occluders, self.post.turn());
            }
            self.post.draw_occlusion(&mut encoder, self.gpu_timer.as_ref());
            if self.local_lights.has_tiles() {
                self.local_lights.dispatch_tiles(
                    &self.queue,
                    &mut encoder,
                    Mat4::from_cols_array_2d(&self.uniform.view_proj),
                    self.camera_pos,
                    self.post.drawn,
                    self.quality.reads_screen(),
                );
            }
            if let Some(fv) = &self.froxel_view {
                self.local_lights.dispatch_froxels(&self.queue, &mut encoder, fv, 0.5, 130.0);
            }
            let q_now = self.governor.adjust(self.quality);
            if q_now.fft_ocean && self.ocean.is_active() && self.uniform.light_count[1] > 0.5 && self.uniform.sea[13][2] == 0.0 {
                self.ocean.dispatch_with_optics(&self.queue, &mut encoder, self.uniform.camera_pos[3], optics);
            }
            if q_now.gpu_particles && self.gpu_particles.is_active() {
                let alloc = self.post.allocated();
                self.gpu_particles.dispatch(
                    &self.queue,
                    &mut encoder,
                    Mat4::from_cols_array_2d(&self.uniform.view_proj),
                    self.camera_pos,
                    (alloc.0.div_ceil(2), alloc.1.div_ceil(2)),
                    self.uniform.camera_pos[3],
                    q_now.reads_screen(),
                );
            }
        }

        let glow = self.plain.as_ref().and_then(|p| p.bloom.as_ref());
        // Pass 2: Main forward shaded pass (Toaster -> swapchain directly; Photoreal -> offscreen HDR)
        {
            let (pass_label, target_view, pipes) = match self.graphics_mode {
                GraphicsMode::Toaster => ("main_pass", &color_view, &self.toaster),
                GraphicsMode::Photoreal => match fancy {
                    Some(f) => ("advanced_hdr_pass", self.post.hdr(), &f.near),
                    None => ("photoreal_hdr_pass", &glow.expect("made by begin_frame").hdr_view, self.photoreal.as_ref().expect("made by begin_frame")),
                },
            };

            let pipes = match self.variant {
                Some(v) => &self.variants[v][(self.graphics_mode == GraphicsMode::Photoreal) as usize],
                None => pipes,
            };
            let depth_view = if fancy.is_some() { self.post.depth() } else { &self.plain.as_ref().expect("made by begin_frame").depth };
            // In two halves when what is hidden is left out and the depth is not known yet.
            let begin = |encoder: &mut wgpu::CommandEncoder, first: bool, last: bool, read_only: bool| {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some(pass_label),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: target_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: if !first { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color {
                                r: self.clear_color[0] as f64,
                                g: self.clear_color[1] as f64,
                                b: self.clear_color[2] as f64,
                                a: 1.0,
                            }) },
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: depth_view,
                        depth_ops: (!read_only).then_some(wgpu::Operations {
                            load: if depth_first || !first { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(1.0) },
                            store: if fancy.is_some() || !last { wgpu::StoreOp::Store } else { wgpu::StoreOp::Discard },
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: self.gpu_timer.as_ref().and_then(|t| t.span(2, first, last)),
                    occlusion_query_set: None,
                }).forget_lifetime();
                if fancy.is_some() {
                    let (w, h) = self.post.drawn;
                    pass.set_viewport(0.0, 0.0, w as f32, h as f32, 0.0, 1.0);
                }
                pass.set_bind_group(0, scene_group, &[]);
                pass
            };
            let split = culling.is_some() && !depth_first;
            let mut main_pass = begin(&mut encoder, true, !split && !refract_water, false);

            // Shaders for what is far away
            let cheap = fancy.map_or(pipes, |f| &f.far);
            if skips(6) {
                main_pass.set_scissor_rect(0, 0, 1, 1);
            }
            let kind = |mesh: &GpuMesh| match mesh.traits.kind {
                _ if !mesh.chunks.is_empty() => 0,
                MeshKind::Grass => 1,
                _ => 2,
            };
            // Depth of the instanced meshes, so each of their pixels is shaded about once. The
            // terrain goes last and hides nothing, so it stays out.
            let prepass = pipes.prepass.as_ref().filter(|_| !depth_first && !skips(7) && !self.draw_batches.is_empty());
            if let Some(p) = prepass {
                self.arena.bind(&mut main_pass);
                main_pass.set_pipeline(&p.depth);
                if let Some(h) = &mut culling {
                    draw_calls += h.draw(&mut main_pass, 0, true, true);
                    drop(main_pass);
                    h.test_second(&self.device, &mut encoder, depth_view);
                    main_pass = begin(&mut encoder, false, !refract_water, false);
                    self.arena.bind(&mut main_pass);
                    main_pass.set_pipeline(&p.depth);
                    draw_calls += h.draw(&mut main_pass, 1, true, true);
                }
                main_pass.set_vertex_buffer(1, self.instance_buffer.slice(..));
                for batch in self.draw_batches.iter().filter(|_| culling.is_none()) {
                    let mesh = &self.arena.meshes[batch.mesh_idx];
                    if !mesh.chunks.is_empty() || mesh.traits.water || skips(kind(mesh)) {
                        continue;
                    }
                    let range = mesh.lods[batch.lod % MAX_LODS].range.clone();
                    triangles += range.len() as u32 / 3 * (batch.end - batch.start);
                    self.arena.draw(&mut main_pass, mesh, range, batch.start..batch.end);
                    draw_calls += 1;
                }
            }
            // Characters bind their own vertex and index buffers, so they go before the arena.
            if let Some(c) = self.characters.as_ref().filter(|_| !skips(3)) {
                let (calls, tris) = c.draw(&mut main_pass, self.graphics_mode == GraphicsMode::Photoreal, fancy.is_some());
                draw_calls += calls;
                triangles += tris;
            }
            // Opaque generic PBR assets (UV-textured / skinned) also bind their own buffers.
            {
                let (calls, tris) = self.pbr_assets.draw_opaque(&mut main_pass, self.graphics_mode == GraphicsMode::Photoreal);
                draw_calls += calls;
                triangles += tris;
            }
            self.arena.bind(&mut main_pass);
            for batch in self.creatures.iter().filter(|_| !skips(4)) {
                let (calls, tris) = batch.draw(&mut main_pass, &self.arena, &pipes.creatures[batch.rig], &cheap.creatures[batch.rig]);
                draw_calls += calls;
                triangles += tris;
            }
            // Front-to-back friendly order: animated creatures, then props, terrain LAST.
            // The terrain covers most of the screen; drawing it after everything else lets
            // early-Z reject every ground pixel hidden under props/creatures (no double shading).
            if !self.draw_batches.is_empty() {
                let full = prepass.map_or(&pipes.statics, |p| &p.shade);
                let plain = prepass.and(cheap.prepass.as_ref()).map_or(&cheap.statics, |p| &p.shade);
                if let Some(h) = &mut culling {
                    let halves = if split && prepass.is_none() { 0..1 } else { 0..2 };
                    for (pipe, near) in [(full, true), (plain, false)] {
                        main_pass.set_pipeline(pipe);
                        for phase in halves.clone() {
                            draw_calls += h.draw(&mut main_pass, phase, near, !near);
                        }
                    }
                    if halves.end == 1 {
                        drop(main_pass);
                        h.test_second(&self.device, &mut encoder, depth_view);
                        main_pass = begin(&mut encoder, false, !refract_water, false);
                        self.arena.bind(&mut main_pass);
                        for (pipe, near) in [(full, true), (plain, false)] {
                            main_pass.set_pipeline(pipe);
                            draw_calls += h.draw(&mut main_pass, 1, near, !near);
                        }
                    }
                }
                main_pass.set_pipeline(full);
                main_pass.set_vertex_buffer(1, self.instance_buffer.slice(..));
                let mut on_plain = false;

                // Grounds go from the last mesh to the first: those that lie over another one hide it
                // before its pixels are shaded.
                let last = self.draw_batches.len();
                for terrain_pass in [false, true] {
                    for k in 0..last {
                        let batch = &self.draw_batches[if terrain_pass && !skips(8) { last - 1 - k } else { k }];
                        let mesh = &self.arena.meshes[batch.mesh_idx];
                        if mesh.chunks.is_empty() == terrain_pass || mesh.traits.water || culling.is_some() && !terrain_pass {
                            continue;
                        }
                        if skips(kind(mesh)) {
                            continue;
                        }
                        let instances = batch.start..batch.end;
                        if terrain_pass {
                            // Each block of ground with the shader that its distance deserves
                            for (pipe, from2, to2) in [(full, 0.0, self.detail2), (plain, self.detail2, f32::MAX)] {
                                if from2 == f32::MAX {
                                    continue;
                                }
                                main_pass.set_pipeline(pipe);
                                let view = TerrainView { frustum: &self.frustum, eye: self.camera_pos, lod_slope: self.lod_slope, from2, to2 };
                                let (calls, tris) = draw_terrain_chunks(&mut main_pass, &self.arena, mesh, &view, instances.clone());
                                draw_calls += calls;
                                triangles += tris;
                            }
                        } else {
                            if on_plain != (batch.lod >= MAX_LODS) {
                                on_plain = !on_plain;
                                main_pass.set_pipeline(if on_plain { plain } else { full });
                            }
                            let range = mesh.lods[batch.lod % MAX_LODS].range.clone();
                            triangles += range.len() as u32 / 3 * (batch.end - batch.start);
                            self.arena.draw(&mut main_pass, mesh, range, instances);
                            draw_calls += 1;
                        }
                    }
                }
            }

            // Octahedral impostors (distant trees/palms/clouds) and projected surface decals.
            if self.advanced {
                let (ic, it) = self.impostors.draw(&mut main_pass);
                draw_calls += ic;
                triangles += it;
                let (dc, dt) = self.decals.draw(&mut main_pass);
                draw_calls += dc;
                triangles += dt;
                if ic > 0 || dc > 0 {
                    // Restore arena vertex/index buffers before subsequent water draws.
                    self.arena.bind(&mut main_pass);
                }
            }

            // Sky last at the far plane: only pixels not covered by geometry are shaded.
            if !skips(5) {
                main_pass.set_pipeline(&pipes.sky);
                main_pass.draw(0..3, 0..1);
                draw_calls += 1;
            }

            let refraction = self.water_refraction.as_ref().and_then(|state| state.snapshot.as_ref().map(|source| (state, source)));
            if let Some((_, source)) = refraction {
                drop(main_pass);
                let (width, height) = self.post.drawn;
                encoder.copy_texture_to_texture(
                    self.post.hdr_texture().as_image_copy(),
                    source.color.as_image_copy(),
                    wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                );
                main_pass = begin(&mut encoder, false, true, true);
                self.arena.bind(&mut main_pass);
            }

            // Water lets everything already drawn show through.
            let use_fft_water = fancy.is_some()
                && self.governor.adjust(self.quality).fft_ocean
                && self.ocean.is_active()
                && self.uniform.light_count[1] > 0.5
                && self.uniform.sea[13][2] == 0.0;
            for batch in self.draw_batches.iter().filter(|b| self.arena.meshes[b.mesh_idx].traits.water && !skips(0)) {
                let mesh = &self.arena.meshes[batch.mesh_idx];
                let range = mesh.lods[batch.lod % MAX_LODS].range.clone();
                if let Some((state, source)) = refraction {
                    if use_fft_water {
                        main_pass.set_pipeline(&state.fft);
                        main_pass.set_bind_group(1, self.ocean.render_bind_group().unwrap(), &[]);
                    } else {
                        main_pass.set_pipeline(&state.analytic);
                        main_pass.set_bind_group(1, &state.empty_group, &[]);
                    }
                    main_pass.set_bind_group(2, &source.bind_group, &[]);
                } else if use_fft_water {
                    let f = fancy.unwrap();
                    main_pass.set_pipeline(&f.water_fft);
                    main_pass.set_bind_group(1, self.ocean.render_bind_group().unwrap(), &[]);
                } else {
                    main_pass.set_pipeline(&pipes.water);
                }
                main_pass.set_vertex_buffer(1, self.instance_buffer.slice(..));
                triangles += range.len() as u32 / 3 * (batch.end - batch.start);
                self.arena.draw(&mut main_pass, mesh, range, batch.start..batch.end);
                draw_calls += 1;
            }

            // Transmissive glass primitives of PBR assets blend over the opaque scene and water.
            {
                let (calls, tris) = self.pbr_assets.draw_glass(&mut main_pass, self.graphics_mode == GraphicsMode::Photoreal);
                draw_calls += calls;
                triangles += tris;
            }

            // Soft puffs, with the simulated plumes in their place among them
            let puffs = self.sprites.len() as u32;
            let plumes: &[Plume] = if self.advanced && self.smoke.ready() { self.smoke.plumes() } else { &[] };
            let mut done = 0;
            for k in 0..=plumes.len() {
                let until = plumes.get(k).map_or(puffs, |p| {
                    let d = p.pos.distance_squared(self.camera_pos);
                    done + self.sprites[done as usize..].partition_point(|s| Vec3::from(s.pos).distance_squared(self.camera_pos) > d) as u32
                });
                if until > done {
                    main_pass.set_pipeline(&pipes.sprites);
                    main_pass.set_vertex_buffer(0, self.sprite_buffer.slice(..));
                    main_pass.draw(0..4, done..until);
                    draw_calls += 1;
                    done = until;
                }
                if k < plumes.len() {
                    self.smoke.draw(&mut main_pass, k as u32..k as u32 + 1);
                    draw_calls += 1;
                }
            }
            triangles += 2 * (puffs + plumes.len() as u32);

            if self.advanced && self.governor.adjust(self.quality).gpu_particles && self.gpu_particles.is_active() {
                let (pc, pt) = self.gpu_particles.draw(&mut main_pass);
                draw_calls += pc;
                triangles += pt;
            }

            if self.graphics_mode == GraphicsMode::Toaster {
                draw_calls += self.draw_hud(&mut main_pass, &self.hud_toaster_pipeline);
            }
        }

        if self.advanced {
            if let (Some(f), Some(vel_view)) = (fancy, self.post.velocity()) {
                let mut vel_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("velocity_pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: vel_view,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: self.post.depth(),
                        depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                let (w, h) = self.post.drawn;
                vel_pass.set_viewport(0.0, 0.0, w as f32, h as f32, 0.0, 1.0);
                vel_pass.set_bind_group(0, &self.scene_bind_group, &[]);
                if let Some(c) = self.characters.as_ref().filter(|_| !skips(3)) {
                    let (calls, tris) = c.draw_velocity(&mut vel_pass);
                    draw_calls += calls;
                    triangles += tris;
                }
                self.arena.bind(&mut vel_pass);
                for batch in self.creatures.iter().filter(|_| !skips(4)) {
                    let (calls, tris) = batch.draw_velocity(&mut vel_pass, &self.arena, &f.velocity.creatures[batch.rig]);
                    draw_calls += calls;
                    triangles += tris;
                }
                if let Some(vel_buf) = self.velocity_buffer.as_ref().filter(|_| !self.velocity_batches.is_empty()) {
                    vel_pass.set_pipeline(&f.velocity.statics);
                    vel_pass.set_vertex_buffer(1, vel_buf.slice(..));
                    for batch in &self.velocity_batches {
                        let mesh = &self.arena.meshes[batch.mesh_idx];
                        let range = mesh.lods[batch.lod % MAX_LODS].range.clone();
                        triangles += range.len() as u32 / 3 * (batch.end - batch.start);
                        self.arena.draw(&mut vel_pass, mesh, range, batch.start..batch.end);
                        draw_calls += 1;
                    }
                }
            }
            self.post.draw_shafts(&mut encoder, self.gpu_timer.as_ref());
            self.post.draw_resolve(&mut encoder, self.gpu_timer.as_ref());
            let mut pass = self.post.composite(&mut encoder, &color_view, self.gpu_timer.as_ref());
            draw_calls += 4 + self.draw_hud(&mut pass, &self.hud_photoreal_pipeline);
        }

        // Optional HDR Bloom post-process pipeline (Photoreal mode only)
        if self.graphics_mode == GraphicsMode::Photoreal && !self.advanced {
            let glow = glow.expect("made by begin_frame");
            let timer = |p| self.gpu_timer.as_ref().and_then(|t| t.writes(p));
            run_fullscreen_pass(
                &mut encoder,
                "bloom_bright_pass",
                &glow.bloom_a_view,
                &self.bloom_bright_pipeline,
                &glow.bright_bg,
                timer(3),
            );
            run_fullscreen_pass(
                &mut encoder,
                "bloom_blur_h_pass",
                &glow.bloom_b_view,
                &self.bloom_blur_h_pipeline,
                &glow.blur_h_bg,
                timer(4),
            );
            run_fullscreen_pass(
                &mut encoder,
                "bloom_blur_v_pass",
                &glow.bloom_a_view,
                &self.bloom_blur_v_pipeline,
                &glow.blur_v_bg,
                timer(5),
            );
            let mut composite_pass = run_fullscreen_pass(
                &mut encoder,
                "bloom_composite_pass",
                &color_view,
                &self.bloom_composite_pipeline,
                &glow.composite_bg,
                timer(6),
            );
            draw_calls += 4 + self.draw_hud(&mut composite_pass, &self.hud_photoreal_pipeline);
        }

        let capture = match self.screenshot_request.take() {
            Some(path) if self.can_capture || self.draws_apart => {
                let w = target.width();
                let h = target.height();
                let padded = (w * 4 + 255) & !255;
                let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("screenshot_readback"),
                    size: (padded * h) as u64,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                });
                encoder.copy_texture_to_buffer(
                    target.as_image_copy(),
                    wgpu::TexelCopyBufferInfo {
                        buffer: &buf,
                        layout: wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(padded),
                            rows_per_image: Some(h),
                        },
                    },
                    wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                );
                Some((path, buf, w, h, padded))
            }
            Some(path) => {
                eprintln!("[console] screenshot unsupported by this surface: {}", path.display());
                None
            }
            None => None,
        };

        if let Some(t) = &self.gpu_timer {
            t.resolve(&mut encoder);
        }
        let commands = encoder.finish();
        self.timings.encode = lap(t_encode);
        let t_submit = web_time::Instant::now();
        let index = self.queue.submit(std::iter::once(commands));
        self.submitted = [self.submitted[1].take(), Some(index)];
        if self.surface.is_none() {
            // `acquire` does this when there is a window. Without it, frames pile up in memory.
            if let Some(index) = self.submitted[0].take().filter(|_| cfg!(not(target_arch = "wasm32"))) {
                let _ = self.device.poll(wgpu::Maintain::WaitForSubmissionIndex(index));
            }
        }
        self.timings.submit = lap(t_submit);
        self.belt.recall();
        if let Some(t) = &mut self.gpu_timer {
            t.end();
        }
        self.hiz = hiz;
        self.static_shadow_key = Some(self.shadow_key);
        if self.far_key.is_some() {
            self.far_shadow_key = self.far_key;
        }

        if let Some((path, buf, w, h, padded)) = capture {
            let slice = buf.slice(..);
            slice.map_async(wgpu::MapMode::Read, |_| {});
            let _ = self.device.poll(wgpu::Maintain::Wait);
            let data = slice.get_mapped_range();
            let bgra = matches!(
                self.config.format,
                wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
            );
            let mut rgba = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h as usize {
                let row = &data[y * padded as usize..y * padded as usize + w as usize * 4];
                for px in row.chunks_exact(4) {
                    if bgra {
                        rgba.extend_from_slice(&[px[2], px[1], px[0], 255]);
                    } else {
                        rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
                    }
                }
            }
            drop(data);
            buf.unmap();
            match crate::png::write_rgba_png(&path, w, h, &rgba) {
                Ok(()) => println!("[console] screenshot saved {}", path.display()),
                Err(e) => println!("[console] screenshot failed {}: {e}", path.display()),
            }
        }

        if let Some(frame) = output {
            let t_present = web_time::Instant::now();
            frame.present();
            self.timings.present = lap(t_present);
        }

        RenderStats {
            draw_calls,
            total_instances: main_instances + creature_count + character_count,
            culled_instances: self.culled_count,
            triangles,
        }
    }

    fn begin_shadow_pass<'e>(
        &self,
        encoder: &'e mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        load: wgpu::LoadOp<f32>,
        timer_pass: Option<usize>,
    ) -> wgpu::RenderPass<'e> {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("shadow_pass"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view,
                depth_ops: Some(wgpu::Operations { load, store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            timestamp_writes: self.gpu_timer.as_ref().and_then(|t| t.writes(timer_pass?)),
            occlusion_query_set: None,
        });
        pass.set_bind_group(0, &self.shadow_bind_group, &[]);
        self.arena.bind(&mut pass);
        pass
    }

    /// Returns (draw calls, triangles).
    fn draw_casters(&self, pass: &mut wgpu::RenderPass<'_>, batches: &[DrawBatch]) -> (u32, u32) {
        let mut triangles = 0;
        if !batches.is_empty() {
            pass.set_pipeline(&self.shadow_pipeline);
            pass.set_vertex_buffer(1, self.instance_buffer.slice(..));
            for batch in batches {
                let mesh = &self.arena.meshes[batch.mesh_idx];
                self.arena.draw(pass, mesh, mesh.shadow.clone(), batch.start..batch.end);
                triangles += mesh.shadow.len() as u32 / 3 * (batch.end - batch.start);
            }
        }
        (batches.len() as u32, triangles)
    }

    /// One draw for all HUD rects. Returns the draw calls issued.
    fn draw_hud(&self, pass: &mut wgpu::RenderPass<'_>, pipeline: &wgpu::RenderPipeline) -> u32 {
        if self.hud_vertices.is_empty() {
            return 0;
        }
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.hud_bind_group, &[]);
        pass.set_vertex_buffer(0, self.hud_buffer.slice(..));
        pass.draw(0..self.hud_vertices.len() as u32, 0..1);
        1
    }

    fn ensure_instance_capacity(&mut self, required: usize) {
        if required <= self.instance_capacity {
            return;
        }
        let new_cap = required.max(self.instance_capacity * 2).next_power_of_two();
        self.instance_buffer = create_instance_buffer(&self.device, new_cap, self.can_cull);
        self.instance_capacity = new_cap;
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

/// Texture layers that the vertices of `meshes` sample.
fn used_materials(meshes: &[OptimizedMesh]) -> impl Iterator<Item = usize> {
    let mut used = [false; 256];
    meshes.iter().flat_map(|m| &m.vertices).for_each(|v| used[v.color[3] as usize] = true);
    if used[MAT_WATER as usize] || used[MAT_SEABED as usize] {
        for m in [MAT_RIPPLE, MAT_ROCK, MAT_TERRAIN] {
            used[m as usize] = true;
        }
    }
    for (k, m) in crate::types::GROUND_MATERIALS.iter().enumerate() {
        let n = crate::types::GROUND_MATERIALS.len();
        let first = crate::types::MAT_GROUND as usize;
        used[*m as usize] |= (0..n).any(|j| used[first + k * n + j] || used[first + j * n + k]);
    }
    used[crate::textures::CUTICLE_LAYER as usize] = used[crate::types::MAT_FOLIAGE as usize];
    // The ids of these two layers belong to materials without a texture.
    let [snow, ice] = [crate::types::MAT_SNOW, crate::types::MAT_ICE].map(|m| used[m as usize]);
    used[crate::textures::SNOW_LAYER as usize] = snow || ice;
    used[crate::textures::ICE_LAYER as usize] = ice;
    used[crate::textures::SAND_LAYER as usize] = used[crate::types::MAT_SAND as usize];
    used[crate::textures::ASPHALT_LAYER as usize] = used[crate::types::MAT_ASPHALT as usize];
    used[crate::textures::POLISHED_FLOOR_LAYER as usize] = used[crate::types::MAT_POLISHED_FLOOR as usize];
    used[crate::textures::WOOD_FINE_LAYER as usize] = used[crate::types::MAT_WOOD_FINE as usize];
    used[crate::types::MAT_PLAIN as usize] |= snow || ice;
    (0..256).filter(move |&m| used[m])
}

struct TerrainView<'a> {
    frustum: &'a Frustum,
    eye: Vec3,
    lod_slope: f32,
    /// Only the blocks between these squared distances.
    from2: f32,
    to2: f32,
}

/// Draws the terrain chunks inside the frustum at their own detail level, merging ranges that
/// are contiguous in the index buffer into one call. Returns (draw calls, triangles).
fn draw_terrain_chunks(
    pass: &mut wgpu::RenderPass<'_>,
    arena: &GeometryArena,
    mesh: &GpuMesh,
    view: &TerrainView<'_>,
    instances: std::ops::Range<u32>,
) -> (u32, u32) {
    let (mut calls, mut tris) = (0, 0);
    visible_terrain_ranges(mesh, view, |range| {
        tris += range.len() as u32 / 3 * instances.len() as u32;
        arena.draw(pass, mesh, range, instances.clone());
        calls += 1;
    });
    (calls, tris)
}

/// Index ranges of the visible chunks, contiguous ones merged.
fn visible_terrain_ranges(mesh: &GpuMesh, view: &TerrainView<'_>, mut draw: impl FnMut(std::ops::Range<u32>)) {
    let mut run: Option<std::ops::Range<u32>> = None;
    for (k, chunk) in mesh.chunks.iter().enumerate() {
        let center = (chunk.min + chunk.max) * 0.5;
        if !view.frustum.contains_sphere(center, chunk.max.distance(center)) {
            continue;
        }
        let d2 = view.eye.distance_squared(view.eye.clamp(chunk.min, chunk.max));
        if d2 < view.from2 || d2 >= view.to2 {
            continue;
        }
        let level = if mesh.is_whole(k) { 0 } else { pick_lod(&chunk.lods, d2 * view.lod_slope * view.lod_slope) };
        let range = chunk.lods[level].range.clone();
        match &mut run {
            Some(r) if r.end == range.start => r.end = range.end,
            _ => {
                if let Some(r) = run.replace(range) {
                    draw(r);
                }
            }
        }
    }
    if let Some(r) = run {
        draw(r);
    }
}

/// Camera target snapped to the `SHADOW_CELL` grid, at most half a cell away per axis.
fn snap_shadow_center(target: Vec3, map: ShadowBox) -> Vec3 {
    let snap = |v: f32| (v / map.cell).round() * map.cell;
    Vec3::new(snap(target.x), SHADOW_CENTER_Y, snap(target.z))
}

/// Whether a caster's bounding sphere overlaps the area covered by the shadow map.
fn in_shadow_box(box_center: Vec3, center: Vec3, radius: f32, map: ShadowBox) -> bool {
    let extent = map.half + radius.max(0.0);
    (center.x - box_center.x).abs() <= extent && (center.z - box_center.z).abs() <= extent
}

/// Sweeps a caster's bounding sphere away from the sun until it is wholly below the ground and
/// tests the swept volume against the view frustum. `sun_dir` points to the sun, above the horizon.
fn shadow_in_view(frustum: &Frustum, sun_dir: Vec3, center: Vec3, radius: f32) -> bool {
    let length = (center.y + radius - GROUND_FLOOR).max(0.0) / sun_dir.y;
    frustum.intersects_capsule(center, center - sun_dir * length, radius + SHADOW_FILTER_MARGIN)
}

fn compute_snapped_light_view_proj(camera_target: Vec3, sun_dir: Vec3, map: ShadowBox, size: u32) -> Mat4 {
    let up = if sun_dir.y.abs() > 0.99 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    let light_view_origin = Mat4::look_to_rh(Vec3::ZERO, -sun_dir, up);
    let target_light = light_view_origin.transform_point3(camera_target);

    let texel_size = (map.half * 2.0) / size as f32;
    let snapped_x = (target_light.x / texel_size).floor() * texel_size;
    let snapped_y = (target_light.y / texel_size).floor() * texel_size;
    let snapped_target = light_view_origin
        .inverse()
        .transform_point3(Vec3::new(snapped_x, snapped_y, target_light.z));

    let light_pos = snapped_target + sun_dir * map.dist;
    let light_view = Mat4::look_at_rh(light_pos, snapped_target, up);
    let light_proj = Mat4::orthographic_rh(
        -map.half,
        map.half,
        -map.half,
        map.half,
        SHADOW_NEAR,
        map.far,
    );
    light_proj * light_view
}

async fn request_adapter_with_fallback(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'_>>,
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
                compatible_surface: surface,
                force_fallback_adapter,
            })
            .await
        {
            return adapter;
        }
    }

    panic!("No compatible wgpu adapter found");
}

fn create_shadow_map(device: &wgpu::Device, label: &str, size: u32) -> wgpu::TextureView {
    TargetKey::new((size, size), SHADOW_FORMAT).create(device, label).create_view(&Default::default())
}

fn create_bloom_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    label: &str,
    src_view: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
    bloom_view: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(src_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(bloom_view),
            },
        ],
    })
}

fn create_bloom_resources(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    hdr_view: wgpu::TextureView,
    bloom_a_view: wgpu::TextureView,
    bloom_b_view: wgpu::TextureView,
) -> BloomResources {
    // Keep unused bloom_tex distinct from each pass's active color attachment to satisfy wgpu hazards.
    let bright_bg = create_bloom_bind_group(
        device,
        layout,
        "bloom_bright_bg",
        &hdr_view,
        sampler,
        &bloom_b_view,
    );
    let blur_h_bg = create_bloom_bind_group(
        device,
        layout,
        "bloom_blur_h_bg",
        &bloom_a_view,
        sampler,
        &hdr_view,
    );
    let blur_v_bg = create_bloom_bind_group(
        device,
        layout,
        "bloom_blur_v_bg",
        &bloom_b_view,
        sampler,
        &hdr_view,
    );
    let composite_bg = create_bloom_bind_group(
        device,
        layout,
        "bloom_composite_bg",
        &hdr_view,
        sampler,
        &bloom_a_view,
    );

    BloomResources {
        hdr_view,
        bloom_a_view,
        bloom_b_view,
        bright_bg,
        blur_h_bg,
        blur_v_bg,
        composite_bg,
    }
}

impl StaticShadow {
    fn resize(&mut self, device: &wgpu::Device, size: u32) {
        if self.size != size {
            self.size = size;
            self.view = create_shadow_map(device, "static_shadow_map", size);
            self.restore_input = restore_input(device, &self.restore_pipeline, &self.view);
        }
    }
}

fn restore_input(device: &wgpu::Device, pipeline: &wgpu::RenderPipeline, view: &wgpu::TextureView) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("shadow_restore_bind_group"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) }],
    })
}

fn create_far_shadow(device: &wgpu::Device, layout: &wgpu::BindGroupLayout) -> FarShadow {
    let uniform = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("far_shadow_uniform"),
        size: std::mem::size_of::<SceneUniform>() as wgpu::BufferAddress,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("far_shadow_bind_group"),
        layout,
        entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }],
    });
    FarShadow { view: create_shadow_map(device, "far_shadow_map", FAR_SHADOW_SIZE), uniform, group }
}

/// A plain 2D image in the scene layout.
fn flat_texture(binding: u32, filterable: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

/// Everything that the shaders of a scene read.
struct SceneInputs<'a> {
    water_buffer: &'a wgpu::Buffer,
    buffer: &'a wgpu::Buffer,
    shadow: &'a wgpu::TextureView,
    shadow_sampler: &'a wgpu::Sampler,
    materials: &'a ProceduralTextures,
    material_sampler: &'a wgpu::Sampler,
    screen_light: &'a wgpu::TextureView,
    screen_depth: &'a wgpu::TextureView,
    last_frame: &'a wgpu::TextureView,
    far_shadow: &'a wgpu::TextureView,
    /// Not the real one while it is being drawn.
    sky: &'a wgpu::TextureView,
    screen_gi: &'a wgpu::TextureView,
    post: &'a Post,
    local_lights_buf: &'a wgpu::Buffer,
    tile_lights: &'a wgpu::TextureView,
    ltc_lut: &'a wgpu::TextureView,
    froxel_vol: &'a wgpu::TextureView,
    light_data: &'a wgpu::TextureView,
}

fn create_scene_group(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, i: &SceneInputs<'_>) -> wgpu::BindGroup {
    let view = |binding, view| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) };
    let sampler = |binding, sampler| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::Sampler(sampler) };
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("scene_bind_group"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: i.buffer.as_entire_binding() },
            view(1, i.shadow),
            sampler(2, i.shadow_sampler),
            view(3, &i.materials.albedo_roughness_view),
            view(4, &i.materials.normal_height_view),
            sampler(5, i.material_sampler),
            view(6, i.screen_light),
            view(7, i.screen_depth),
            view(8, i.last_frame),
            view(9, i.sky),
            sampler(10, &i.post.sampler),
            view(11, i.far_shadow),
            view(12, i.shadow),
            view(13, i.screen_gi),
            wgpu::BindGroupEntry { binding: 14, resource: i.local_lights_buf.as_entire_binding() },
            view(15, i.tile_lights),
            view(16, i.ltc_lut),
            view(17, i.froxel_vol),
            view(18, i.light_data),
            wgpu::BindGroupEntry { binding: 19, resource: i.water_buffer.as_entire_binding() },
        ],
    })
}

fn create_static_shadow(device: &wgpu::Device, size: u32) -> StaticShadow {
    let view = create_shadow_map(device, "static_shadow_map", size);
    let module = shaders::module(device, "shadow_restore", wgsl!("shadow_restore.wgsl"));
    let restore_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("shadow_restore_pipeline"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_restore"),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_restore"),
            targets: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: SHADOW_FORMAT,
            depth_write_enabled: true,
            depth_compare: wgpu::CompareFunction::Always,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    });
    let restore_input = restore_input(device, &restore_pipeline, &view);
    StaticShadow { view, size, restore_pipeline, restore_input }
}

fn create_fullscreen_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    label: &str,
    fs_entry: &str,
    target_format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    create_fullscreen(device, layout, shader, label, ("vs_fullscreen", fs_entry), target_format)
}

fn create_fullscreen(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    label: &str,
    (vs_entry, fs_entry): (&str, &str),
    target_format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(vs_entry),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fs_entry),
            targets: &[Some(wgpu::ColorTargetState {
                format: target_format,
                blend: None,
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
    })
}

/// Records a fullscreen triangle and returns the still open pass.
fn run_fullscreen_pass<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    label: &str,
    target_view: &wgpu::TextureView,
    pipeline: &wgpu::RenderPipeline,
    bind_group: &wgpu::BindGroup,
    timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'_>>,
) -> wgpu::RenderPass<'e> {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target_view,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes,
        occlusion_query_set: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, bind_group, &[]);
    pass.draw(0..3, 0..1);
    pass
}

struct SceneModules {
    statics: wgpu::ShaderModule,
    sprites: wgpu::ShaderModule,
    /// One per rig.
    creatures: Vec<wgpu::ShaderModule>,
}

/// Modules of one graphics mode.
fn scene_modules(device: &wgpu::Device, mode: GraphicsMode, rigs: &[Rig], dir: Option<&str>) -> SceneModules {
    let label = dir.unwrap_or("scene_shader");
    let statics = shaders::assemble_from(dir, &[shader_file!("common.wgsl"), shader_file!("vs_static.wgsl"), fragment_stage(mode)]);
    SceneModules {
        statics: shaders::module(device, label, statics),
        sprites: shaders::module(device, label, wgsl!(in dir; "common.wgsl", "sprite.wgsl")),
        creatures: rigs.iter().map(|r| shaders::module(device, label, r.module(mode, dir))).collect(),
    }
}

fn scene_pipelines(
    device: &wgpu::Device,
    mode: GraphicsMode,
    layout: &wgpu::PipelineLayout,
    modules: &SceneModules,
    sky: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    shading: Shading,
) -> ScenePipelines {
    // The advanced renderer may have drawn the depth of the whole scene before.
    let opaque = if shading == Shading::Plain { Stage::Opaque } else { Stage::AfterPrepass };
    let geo = |module: &wgpu::ShaderModule, instances: wgpu::VertexBufferLayout<'static>| {
        geometry_pipeline(device, layout, module, instances, Some(format), opaque, shading)
    };
    let statics = |stage| geometry_pipeline(device, layout, &modules.statics, InstanceRaw::desc(), Some(format), stage, shading);
    ScenePipelines {
        statics: statics(opaque),
        prepass: (mode == GraphicsMode::Photoreal).then(|| PrepassPipelines {
            depth: statics(Stage::DepthPrepass),
            shade: statics(Stage::AfterPrepass),
        }),
        creatures: modules.creatures.iter().map(|m| geo(m, CreatureInstance::desc())).collect(),
        sky: create_sky_pipeline(device, layout, sky, format, shading),
        sprites: create_sprite_pipeline(device, layout, &modules.sprites, format, shading),
        water: statics(Stage::Water),
    }
}

fn create_instance_buffer(device: &wgpu::Device, capacity: usize, storage: bool) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("instance_buffer"),
        size: (capacity * std::mem::size_of::<InstanceRaw>()) as wgpu::BufferAddress,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST | if storage { wgpu::BufferUsages::STORAGE } else { wgpu::BufferUsages::empty() },
        mapped_at_creation: false,
    })
}

fn create_creature_buffer(device: &wgpu::Device, label: &str, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: (capacity * std::mem::size_of::<CreatureInstance>()) as wgpu::BufferAddress,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

#[inline]
fn push_creature(batch: &mut CreatureBatch, inst: CreatureInstance, visible: bool, level: Option<usize>, shadow: bool) {
    if visible {
        match level {
            Some(level) => batch.far[level].push(inst),
            None => batch.near.push(inst),
        }
    }
    if shadow {
        batch.shadow.push(inst);
    }
}

/// Opaque depth-tested pipeline. `color == None` builds the front-face-culled, biased shadow variant.
fn create_geometry_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    instances: wgpu::VertexBufferLayout<'static>,
    color: Option<wgpu::TextureFormat>,
) -> wgpu::RenderPipeline {
    let stage = if color.is_some() { Stage::Opaque } else { Stage::Shadow };
    geometry_pipeline(device, layout, module, instances, color, stage, Shading::Plain)
}

fn geometry_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    instances: wgpu::VertexBufferLayout<'static>,
    color: Option<wgpu::TextureFormat>,
    stage: Stage,
    shading: Shading,
) -> wgpu::RenderPipeline {
    let constants = shading.constants();
    let water = stage == Stage::Water;
    let depth_only = stage == Stage::DepthPrepass;
    let targets = [color.map(|format| wgpu::ColorTargetState {
        format,
        blend: water.then_some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        write_mask: if depth_only { wgpu::ColorWrites::empty() } else { wgpu::ColorWrites::ALL },
    })];
    let is_shadow = stage == Stage::Shadow;
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(if is_shadow { "shadow_geometry" } else { "scene_geometry" }),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(if is_shadow { "vs_shadow" } else { "vs_main" }),
            buffers: &[Vertex::desc(), instances],
            compilation_options: wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() },
        },
        fragment: color.map(|_| wgpu::FragmentState {
            module,
            entry_point: Some(match stage {
                Stage::Water => "fs_water",
                Stage::DepthPrepass => "fs_depth",
                _ => "fs_main",
            }),
            targets: &targets,
            compilation_options: wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() },
        }),
        primitive: wgpu::PrimitiveState {
            cull_mode: Some(if is_shadow { wgpu::Face::Front } else { wgpu::Face::Back }),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: if is_shadow { SHADOW_FORMAT } else { DEPTH_FORMAT },
            depth_write_enabled: !water,
            depth_compare: if is_shadow || stage == Stage::AfterPrepass { wgpu::CompareFunction::LessEqual } else { wgpu::CompareFunction::Less },
            stencil: wgpu::StencilState::default(),
            bias: if is_shadow {
                wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 1.0,
                    clamp: 0.0,
                }
            } else {
                wgpu::DepthBiasState::default()
            },
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    })
}

/// Fullscreen triangle at depth 1.0, tested `LessEqual` and never written.
fn create_sky_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    shading: Shading,
) -> wgpu::RenderPipeline {
    let constants = shading.constants();
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("sky_pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_sky"),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() },
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs_sky"),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() },
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: false,
            depth_compare: wgpu::CompareFunction::LessEqual,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    })
}

fn create_sky_image_pipeline(device: &wgpu::Device, layout: &wgpu::PipelineLayout, module: &wgpu::ShaderModule, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    create_fullscreen(device, layout, module, "sky_image_pipeline", ("vs_sky", "fs_sky_image"), format)
}

fn create_water_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    entries: (&str, &str),
) -> wgpu::RenderPipeline {
    let constants = Shading::Near.constants();
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(entries.1),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(entries.0),
            buffers: &[Vertex::desc(), InstanceRaw::desc()],
            compilation_options: wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() },
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(entries.1),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() },
        }),
        primitive: wgpu::PrimitiveState {
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: false,
            depth_compare: wgpu::CompareFunction::Less,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    })
}

/// Camera-facing quads: tested against the depth of the scene and never written to it.
fn create_sprite_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    shading: Shading,
) -> wgpu::RenderPipeline {
    let constants = shading.constants();
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("sprite_pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_sprite"),
            buffers: &[Sprite::desc()],
            compilation_options: wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() },
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs_sprite"),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() },
        }),
        primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: false,
            depth_compare: wgpu::CompareFunction::Less,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    })
}

/// Texture with the letters and shapes of the HUD, and how the shader reads it.
fn create_hud_atlas(device: &wgpu::Device, queue: &wgpu::Queue) -> (wgpu::BindGroupLayout, wgpu::BindGroup) {
    use crate::hud::glyphs::{HEIGHT, WIDTH};
    use wgpu::util::DeviceExt;
    let texture = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("hud_atlas"),
            size: wgpu::Extent3d { width: WIDTH, height: HEIGHT, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        &crate::hud::atlas(),
    );
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("hud_sampler"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None };
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("hud_bgl"),
        entries: &[
            entry(0, wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            }),
            entry(1, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
        ],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("hud_bind_group"),
        layout: &layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
        ],
    });
    (layout, group)
}

fn create_hud_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    depth_stencil: Option<wgpu::DepthStencilState>,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("hud_pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_main"),
            buffers: &[HudVertex::desc()],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil,
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    })
}

fn velocity_differs(v: &VelocityInstance) -> bool {
    let mut d = 0.0f32;
    for r in 0..3 {
        for c in 0..4 {
            let x = v.curr_rows[r][c] - v.prev_rows[r][c];
            d += x * x;
        }
    }
    d > 1e-9
}

fn create_velocity_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    buffers: &[wgpu::VertexBufferLayout<'static>],
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("velocity_pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_velocity"),
            buffers,
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs_velocity"),
            targets: &[Some(wgpu::ColorTargetState {
                format: crate::post::VELOCITY_FORMAT,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState {
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: false,
            depth_compare: wgpu::CompareFunction::LessEqual,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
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

fn configure_target(
    surface: Option<&wgpu::Surface<'_>>,
    device: &wgpu::Device,
    config: &wgpu::SurfaceConfiguration,
) -> Option<wgpu::Texture> {
    if let Some(surface) = surface {
        surface.configure(device, config);
        return None;
    }
    Some(device.create_texture(&target_like(config)))
}

/// An image with the size and the format of the window, that can be read.
fn target_like(config: &wgpu::SurfaceConfiguration) -> wgpu::TextureDescriptor<'_> {
    wgpu::TextureDescriptor {
        label: Some("sandbox_capture"),
        size: wgpu::Extent3d {
            width: config.width,
            height: config.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: config.format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &config.view_formats,
    }
}

#[cfg(test)]
mod shader_tests {
    use crate::shaders;
    use crate::shaders::wgsl;

    #[test]
    fn shader_layers_of_snow_and_ice_match() {
        use crate::textures::{ICE_LAYER, SNOW_LAYER};
        use crate::types::{MAT_ICE, MAT_SNOW};
        let (fs, common) = (include_str!("shaders/fs_photoreal.wgsl"), include_str!("shaders/common.wgsl"));
        for (name, layer, id) in [("SNOW", SNOW_LAYER, MAT_SNOW), ("ICE", ICE_LAYER, MAT_ICE)] {
            assert!(fs.contains(&format!("const {name}_LAYER: i32 = {layer};")));
            assert!(common.contains(&format!("const MAT_{name}: u32 = {id}u;")));
        }
    }

    #[test]
    fn shader_shadow_map_size_matches() {
        let constant = format!("const SHADOW_SIZE: f32 = {}.0;", super::SHADOW_MAP_SIZE);
        assert!(wgsl!("common.wgsl").contains(&constant));
    }

    /// The shader reads the place of a corner of a window as `Vertex::room_part` writes it.
    #[test]
    fn room_corners_survive_the_part_id() {
        assert!(wgsl!("common.wgsl").contains("const ROOM_COLUMNS: f32 = 9.0;"));
        let mut seen = std::collections::HashSet::new();
        for row in 0..13 {
            for column in 0..9 {
                let (x, y) = (column as f32 * 0.5, row as f32 * 0.25);
                let part = crate::types::Vertex::room_part(x, y);
                assert!(part < 0 && seen.insert(part));
                // As in `room_corner`, from the normalized byte
                let c = (part as f32 / 127.0 * -127.0).round() - 1.0;
                let r = (c / 9.0).floor();
                assert_eq!(((c - r * 9.0) * 0.5, r * 0.25), (x, y));
            }
        }
    }

    /// The shader reads the pairs of materials as `Vertex::ground` writes them, and does not take them for windows.
    #[test]
    fn grounds_match_the_shader() {
        use crate::types::{Vertex, GROUND_MATERIALS, MAT_CONCRETE, MAT_GROUND, MAT_ROCK};
        let common = include_str!("shaders/common.wgsl");
        assert!(common.contains(&format!("const MAT_GROUND: u32 = {MAT_GROUND}u;")));
        assert!(common.contains(&format!("const GROUND_SLOTS: u32 = {}u;", GROUND_MATERIALS.len())));
        assert!(include_str!("shaders/vs_static.wgsl").contains("code >= 1.0 && out.mat_id != MAT_GROUND"));
        let v = Vertex::ground([0.0; 3], [0.0, 1.0, 0.0], [0.5; 3], MAT_CONCRETE, MAT_ROCK, 0.5);
        assert_eq!((v.color[3], v.normal[3]), (MAT_GROUND + 5 + 2, -64));
    }

    #[test]
    fn scene_shaders_validate() {
        let modules = [
            wgsl!("common.wgsl", "vs_static.wgsl", "fs_toaster.wgsl"),
            wgsl!("common.wgsl", "vs_static.wgsl", "fs_photoreal.wgsl"),
            wgsl!("common.wgsl", "vs_static.wgsl", "velocity_static.wgsl"),
            wgsl!("common.wgsl", "character_vs.wgsl", "fs_toaster.wgsl", "fs_character_toaster.wgsl"),
            wgsl!("common.wgsl", "character_vs.wgsl", "fs_photoreal.wgsl", "fs_character_photoreal.wgsl"),
            wgsl!("common.wgsl", "character_vs.wgsl", "velocity_character.wgsl"),
            wgsl!("common.wgsl", "sky.wgsl"),
            wgsl!("common.wgsl", "sprite.wgsl"),
            wgsl!("shadow_restore.wgsl"),
        ];
        for source in &modules {
            shaders::validate(source).unwrap_or_else(|e| panic!("{e}"));
        }
    }
}

#[cfg(test)]
mod shadow_tests {
    use glam::{Mat4, Vec3};

    use super::{shadow_in_view, snap_shadow_center, NEAR_SHADOW, SHADOW_CELL};
    use crate::math::Frustum;

    /// Looks straight down at a 20 m square of ground around the origin.
    fn top_down() -> Frustum {
        let view = Mat4::look_at_rh(Vec3::new(0.0, 30.0, 0.0), Vec3::ZERO, Vec3::NEG_Z);
        let proj = Mat4::orthographic_rh(-10.0, 10.0, -10.0, 10.0, 1.0, 40.0);
        Frustum::from_view_proj(proj * view)
    }

    #[test]
    fn casters_off_screen_keep_shadows_that_fall_into_view() {
        let sun = Vec3::new(1.0, 0.3, 0.0).normalize();
        let casts = |x, y| shadow_in_view(&top_down(), sun, Vec3::new(x, y, 0.0), 1.0);
        assert!(casts(0.0, 1.0), "on screen");
        // 5 m up, a low sun throws the shadow about 17 to 23 m toward -x.
        assert!(casts(25.0, 5.0), "off screen toward the sun");
        assert!(!casts(40.0, 5.0), "shadow ends before the view");
        assert!(!casts(-25.0, 5.0), "shadow points away from the view");
        assert!(casts(-10.9, 5.0), "sphere touches the edge");
        let side = Vec3::new(0.0, 1.0, 14.0);
        assert!(!shadow_in_view(&top_down(), sun, side, 1.0), "beside the view");
    }

    #[test]
    fn shadow_center_stays_within_half_a_cell() {
        for i in -100..=100 {
            let target = Vec3::new(i as f32 * 0.37, 2.5, i as f32 * -0.53);
            let off = snap_shadow_center(target, NEAR_SHADOW) - target;
            assert!(off.x.abs() <= SHADOW_CELL * 0.5 && off.z.abs() <= SHADOW_CELL * 0.5);
        }
    }
}
