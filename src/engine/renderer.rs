use std::sync::Arc;

#[path = "scene_dump.rs"]
mod scene_dump;

use glam::{Mat4, Vec3};
use wgpu::util::StagingBelt;

use crate::engine::shaders;
use crate::wgsl;

use crate::engine::gpu_timer::GpuTimer;
use winit::window::Window;

use crate::engine::geometry::{GeometryArena, GpuMesh};
use crate::engine::characters::{CharacterId, Characters, Frame, Targets, BONES};
use crate::engine::math::Frustum;
use crate::engine::textures::ProceduralTextures;
use crate::engine::mesh::{Lod, OptimizedMesh, MAX_LODS};
use crate::engine::types::{
    GraphicsMode, HudVertex, InstanceRaw, MapId, MeshId, RenderStats, SceneUniform,
    TimeOfDay, Vertex, ZombieInstanceRaw, MAX_POINT_LIGHTS,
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
/// Below the lowest terrain point: nothing under it receives a shadow.
const GROUND_FLOOR: f32 = -0.2;
/// Reach of the shadow filter around the exact shadow of a caster.
const SHADOW_FILTER_MARGIN: f32 = 0.25;
/// Pebbles and small debris do not cast shadows: they are thinner than a few shadow texels.
const MIN_CASTER_RADIUS: f32 = 0.60;
const INITIAL_HUD_VERTEX_CAPACITY: usize = 1024;
/// Holds a typical frame of instances, HUD vertices and the scene uniform.
const UPLOAD_CHUNK_SIZE: u64 = 256 * 1024;
/// Beast rigs in draw order, starting at `MeshId::Raptor`.
const BEASTS: [MeshId; 7] =
    [MeshId::Raptor, MeshId::Rex, MeshId::Squid, MeshId::Android, MeshId::Juggernaut, MeshId::Sentinel, MeshId::Walker];

struct LightingPreset {
    sun_dir: Vec3,
    sun_color: [f32; 3],
    ambient: f32,
    sky_color: [f32; 3],
    ground_color: [f32; 3],
    fog_color: [f32; 3],
    fog_start: f32,
    fog_end: f32,
    flashlight: f32,
}

fn lighting_preset(time_of_day: TimeOfDay, map_id: MapId) -> LightingPreset {
    match map_id {
        MapId::EarthOutpost => match time_of_day {
            TimeOfDay::Day => LightingPreset {
                sun_dir: Vec3::new(0.55, 0.78, 0.30).normalize(),
                sun_color: [1.05, 0.96, 0.82],
                ambient: 0.44,
                sky_color: [0.48, 0.60, 0.78],
                ground_color: [0.24, 0.19, 0.13],
                fog_color: [0.58, 0.64, 0.70],
                fog_start: 48.0,
                fog_end: 148.0,
                flashlight: 0.0,
            },
            TimeOfDay::Sunset => LightingPreset {
                sun_dir: Vec3::new(0.84, 0.27, -0.47).normalize(),
                sun_color: [1.25, 0.66, 0.36],
                ambient: 0.34,
                sky_color: [0.55, 0.32, 0.44],
                ground_color: [0.20, 0.12, 0.09],
                fog_color: [0.52, 0.30, 0.26],
                fog_start: 38.0,
                fog_end: 130.0,
                flashlight: 0.45,
            },
            TimeOfDay::Night => LightingPreset {
                sun_dir: Vec3::new(-0.42, 0.72, -0.55).normalize(),
                sun_color: [0.22, 0.34, 0.58],
                ambient: 0.18,
                sky_color: [0.08, 0.13, 0.24],
                ground_color: [0.03, 0.04, 0.06],
                fog_color: [0.04, 0.06, 0.11],
                fog_start: 26.0,
                fog_end: 105.0,
                flashlight: 1.0,
            },
        },
        MapId::NeonCity => match time_of_day {
            TimeOfDay::Day => LightingPreset {
                sun_dir: Vec3::new(0.35, 0.82, 0.45).normalize(),
                sun_color: [0.92, 0.90, 0.86],
                ambient: 0.50,
                sky_color: [0.55, 0.60, 0.70],
                ground_color: [0.20, 0.20, 0.22],
                fog_color: [0.58, 0.61, 0.67],
                fog_start: 50.0,
                fog_end: 170.0,
                flashlight: 0.0,
            },
            TimeOfDay::Sunset => LightingPreset {
                sun_dir: Vec3::new(0.82, 0.30, -0.48).normalize(),
                sun_color: [1.30, 0.55, 0.35],
                ambient: 0.32,
                sky_color: [0.50, 0.28, 0.45],
                ground_color: [0.16, 0.10, 0.12],
                fog_color: [0.42, 0.22, 0.32],
                fog_start: 40.0,
                fog_end: 150.0,
                flashlight: 0.5,
            },
            TimeOfDay::Night => LightingPreset {
                sun_dir: Vec3::new(-0.30, 0.80, -0.52).normalize(),
                sun_color: [0.26, 0.27, 0.44],
                ambient: 0.36,
                sky_color: [0.26, 0.17, 0.38],
                ground_color: [0.15, 0.08, 0.15],
                fog_color: [0.07, 0.04, 0.11],
                fog_start: 36.0,
                fog_end: 140.0,
                flashlight: 1.0,
            },
        },
        // Clear pre-strike sky; `Renderer::storm` blends toward `storm_preset()`.
        MapId::Blackstorm => LightingPreset {
            sun_dir: Vec3::new(0.30, 0.80, 0.52).normalize(),
            sun_color: [1.12, 1.04, 0.92],
            ambient: 0.46,
            sky_color: [0.62, 0.68, 0.78],
            ground_color: [0.25, 0.22, 0.18],
            fog_color: [0.60, 0.67, 0.78],
            fog_start: 70.0,
            fog_end: 215.0,
            flashlight: 0.0,
        },
        // Jungle: humid green air.
        MapId::Jungle => match time_of_day {
            TimeOfDay::Day => LightingPreset {
                sun_dir: Vec3::new(0.38, 0.80, 0.34).normalize(),
                sun_color: [1.16, 1.06, 0.80],
                ambient: 0.46,
                sky_color: [0.52, 0.62, 0.56],
                ground_color: [0.20, 0.22, 0.12],
                fog_color: [0.55, 0.64, 0.54],
                fog_start: 30.0,
                fog_end: 140.0,
                flashlight: 0.0,
            },
            TimeOfDay::Sunset => LightingPreset {
                sun_dir: Vec3::new(0.76, 0.32, -0.50).normalize(),
                sun_color: [1.32, 0.68, 0.34],
                ambient: 0.34,
                sky_color: [0.46, 0.36, 0.38],
                ground_color: [0.18, 0.13, 0.08],
                fog_color: [0.52, 0.36, 0.24],
                fog_start: 28.0,
                fog_end: 125.0,
                flashlight: 0.4,
            },
            TimeOfDay::Night => LightingPreset {
                sun_dir: Vec3::new(-0.40, 0.72, -0.50).normalize(),
                sun_color: [0.20, 0.32, 0.42],
                ambient: 0.20,
                sky_color: [0.09, 0.15, 0.20],
                ground_color: [0.03, 0.05, 0.04],
                fog_color: [0.03, 0.06, 0.065],
                fog_start: 20.0,
                fog_end: 95.0,
                flashlight: 1.0,
            },
        },
        // Antarctica: low sun and blowing snow.
        MapId::Antarctica => match time_of_day {
            TimeOfDay::Day => LightingPreset {
                sun_dir: Vec3::new(0.62, 0.50, 0.44).normalize(),
                sun_color: [0.92, 0.88, 0.82],
                ambient: 0.46,
                sky_color: [0.56, 0.68, 0.86],
                ground_color: [0.38, 0.42, 0.48],
                fog_color: [0.72, 0.79, 0.87],
                fog_start: 34.0,
                fog_end: 165.0,
                flashlight: 0.0,
            },
            TimeOfDay::Sunset => LightingPreset {
                sun_dir: Vec3::new(0.80, 0.26, -0.46).normalize(),
                sun_color: [1.20, 0.62, 0.42],
                ambient: 0.36,
                sky_color: [0.44, 0.42, 0.62],
                ground_color: [0.28, 0.24, 0.32],
                fog_color: [0.60, 0.46, 0.50],
                fog_start: 30.0,
                fog_end: 150.0,
                flashlight: 0.35,
            },
            TimeOfDay::Night => LightingPreset {
                sun_dir: Vec3::new(-0.42, 0.66, -0.52).normalize(),
                sun_color: [0.22, 0.34, 0.50],
                ambient: 0.26,
                sky_color: [0.10, 0.18, 0.28],
                ground_color: [0.07, 0.10, 0.14],
                fog_color: [0.05, 0.085, 0.13],
                fog_start: 24.0,
                fog_end: 115.0,
                flashlight: 1.0,
            },
        },
        // Open sea: clear air, so the ship is seen from far away.
        MapId::Carrier => match time_of_day {
            TimeOfDay::Day => LightingPreset {
                sun_dir: Vec3::new(0.46, 0.66, 0.52).normalize(),
                sun_color: [1.22, 1.14, 1.00],
                ambient: 0.50,
                sky_color: [0.52, 0.66, 0.86],
                ground_color: [0.16, 0.22, 0.26],
                fog_color: [0.62, 0.72, 0.82],
                fog_start: 260.0,
                fog_end: 1150.0,
                flashlight: 0.0,
            },
            TimeOfDay::Sunset => LightingPreset {
                sun_dir: Vec3::new(0.62, 0.22, 0.75).normalize(),
                sun_color: [1.45, 0.70, 0.34],
                ambient: 0.38,
                sky_color: [0.52, 0.40, 0.52],
                ground_color: [0.16, 0.12, 0.14],
                fog_color: [0.72, 0.42, 0.30],
                fog_start: 220.0,
                fog_end: 1050.0,
                flashlight: 0.3,
            },
            TimeOfDay::Night => LightingPreset {
                sun_dir: Vec3::new(-0.42, 0.62, 0.66).normalize(),
                sun_color: [0.26, 0.36, 0.56],
                ambient: 0.24,
                sky_color: [0.10, 0.16, 0.28],
                ground_color: [0.03, 0.05, 0.08],
                fog_color: [0.035, 0.055, 0.10],
                fog_start: 140.0,
                fog_end: 760.0,
                flashlight: 1.0,
            },
        },
        // LV-2: thin ochre air by day, cold and industrial by night.
        MapId::Refinery => match time_of_day {
            TimeOfDay::Day => LightingPreset {
                sun_dir: Vec3::new(-0.48, 0.70, -0.52).normalize(),
                sun_color: [1.08, 0.94, 0.76],
                ambient: 0.42,
                sky_color: [0.50, 0.52, 0.58],
                ground_color: [0.26, 0.20, 0.15],
                fog_color: [0.58, 0.50, 0.42],
                fog_start: 55.0,
                fog_end: 190.0,
                flashlight: 0.25,
            },
            TimeOfDay::Sunset => LightingPreset {
                sun_dir: Vec3::new(-0.66, 0.42, -0.62).normalize(),
                sun_color: [1.22, 0.70, 0.42],
                ambient: 0.36,
                sky_color: [0.38, 0.36, 0.50],
                ground_color: [0.20, 0.13, 0.10],
                fog_color: [0.40, 0.27, 0.25],
                fog_start: 45.0,
                fog_end: 175.0,
                flashlight: 0.55,
            },
            TimeOfDay::Night => LightingPreset {
                sun_dir: Vec3::new(-0.40, 0.74, -0.54).normalize(),
                sun_color: [0.24, 0.30, 0.46],
                ambient: 0.24,
                sky_color: [0.12, 0.15, 0.26],
                ground_color: [0.06, 0.05, 0.06],
                fog_color: [0.05, 0.055, 0.09],
                fog_start: 32.0,
                fog_end: 130.0,
                flashlight: 1.0,
            },
        },
        MapId::AlienHive => match time_of_day {
            TimeOfDay::Day => LightingPreset {
                sun_dir: Vec3::new(0.45, 0.72, 0.38).normalize(),
                sun_color: [0.68, 0.86, 0.84],
                ambient: 0.34,
                sky_color: [0.18, 0.34, 0.38],
                ground_color: [0.06, 0.09, 0.08],
                fog_color: [0.14, 0.24, 0.26],
                fog_start: 30.0,
                fog_end: 115.0,
                flashlight: 0.45,
            },
            TimeOfDay::Sunset => LightingPreset {
                sun_dir: Vec3::new(0.80, 0.28, -0.52).normalize(),
                sun_color: [1.15, 0.38, 0.48],
                ambient: 0.26,
                sky_color: [0.34, 0.16, 0.36],
                ground_color: [0.08, 0.05, 0.07],
                fog_color: [0.22, 0.12, 0.20],
                fog_start: 26.0,
                fog_end: 105.0,
                flashlight: 0.65,
            },
            TimeOfDay::Night => LightingPreset {
                sun_dir: Vec3::new(-0.38, 0.70, -0.58).normalize(),
                sun_color: [0.14, 0.32, 0.36],
                ambient: 0.14,
                sky_color: [0.04, 0.11, 0.14],
                ground_color: [0.02, 0.04, 0.04],
                fog_color: [0.02, 0.05, 0.06],
                fog_start: 20.0,
                fog_end: 90.0,
                flashlight: 1.0,
            },
        },
    }
}

/// Sky scorched by the nanite cloud: almost no sun, fires bounce red light off the ground.
fn storm_preset() -> LightingPreset {
    LightingPreset {
        sun_dir: Vec3::new(0.20, 0.90, 0.36).normalize(),
        sun_color: [0.12, 0.12, 0.15],
        ambient: 0.40,
        sky_color: [0.16, 0.15, 0.19],
        ground_color: [0.16, 0.06, 0.04],
        fog_color: [0.035, 0.034, 0.042],
        fog_start: 24.0,
        fog_end: 125.0,
        flashlight: 1.0,
    }
}

/// Vacuum: hard sun, no haze.
fn space_preset() -> LightingPreset {
    LightingPreset {
        sun_dir: Vec3::new(0.52, 0.46, 0.72).normalize(),
        sun_color: [1.25, 1.18, 1.08],
        ambient: 0.34,
        sky_color: [0.34, 0.40, 0.50],
        ground_color: [0.16, 0.16, 0.18],
        fog_color: [0.0, 0.0, 0.0],
        fog_start: 4000.0,
        fog_end: 5000.0,
        flashlight: 0.0,
    }
}

fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// Blends `a` toward `b` by `t`, then adds a lightning flash to the sky terms.
fn blend_preset(a: LightingPreset, b: LightingPreset, t: f32, flash: f32) -> LightingPreset {
    let bolt = [0.85 * flash, 0.90 * flash, 1.15 * flash];
    let add = |c: [f32; 3]| [c[0] + bolt[0], c[1] + bolt[1], c[2] + bolt[2]];
    LightingPreset {
        sun_dir: a.sun_dir.lerp(b.sun_dir, t).normalize(),
        sun_color: add(mix3(a.sun_color, b.sun_color, t)),
        ambient: a.ambient + (b.ambient - a.ambient) * t + 0.25 * flash,
        sky_color: add(mix3(a.sky_color, b.sky_color, t)),
        ground_color: mix3(a.ground_color, b.ground_color, t),
        fog_color: { let f = mix3(a.fog_color, b.fog_color, t); [f[0] + 0.25 * bolt[0], f[1] + 0.25 * bolt[1], f[2] + 0.25 * bolt[2]] },
        fog_start: a.fog_start + (b.fog_start - a.fog_start) * t,
        fog_end: a.fog_end + (b.fog_end - a.fog_end) * t,
        flashlight: a.flashlight + (b.flashlight - a.flashlight) * t,
    }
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
pub const SKIP_NAMES: [&str; 7] = ["terrain", "grass", "props", "characters", "creatures", "sky", "pixels"];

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

fn lap(since: std::time::Instant) -> f32 {
    since.elapsed().as_secs_f32() * 1000.0
}

/// Coarsest level whose error stays within the allowed one (squared, in mesh units).
fn pick_lod(lods: &[Lod], max_error_sq: f32) -> usize {
    lods.iter().rposition(|l| l.error * l.error <= max_error_sq).unwrap_or(0)
}

/// Forward pipelines of one graphics mode (static meshes, creatures, sky).
pub struct ScenePipelines {
    statics: wgpu::RenderPipeline,
    zombie: wgpu::RenderPipeline,
    xeno: wgpu::RenderPipeline,
    beast: wgpu::RenderPipeline,
    sky: wgpu::RenderPipeline,
    /// Blends over the opaque scene, without writing depth.
    water: wgpu::RenderPipeline,
}

/// Writes per-frame data through the staging belt, which reuses its mapped chunks.
struct Uploader<'a> {
    belt: &'a mut StagingBelt,
    device: &'a wgpu::Device,
    encoder: &'a mut wgpu::CommandEncoder,
}

impl Uploader<'_> {
    /// Fills the start of `target` with `parts` back to back, `len` items in total.
    fn write<'p, T: bytemuck::Pod>(&mut self, target: &wgpu::Buffer, len: usize, parts: impl IntoIterator<Item = &'p [T]>) {
        let Some(size) = wgpu::BufferSize::new((len * std::mem::size_of::<T>()) as u64) else {
            return;
        };
        let mut view = self.belt.write_buffer(self.encoder, target, 0, size, self.device);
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
    label: &'static str,
    mesh_near: usize,
    mesh_far: usize,
    near: Vec<ZombieInstanceRaw>,
    far: [Vec<ZombieInstanceRaw>; MAX_LODS],
    shadow: Vec<ZombieInstanceRaw>,
    buffer: wgpu::Buffer,
    capacity: usize,
}

impl CreatureBatch {
    fn new(device: &wgpu::Device, label: &'static str, mesh_near: MeshId, mesh_far: MeshId) -> Self {
        let cap = INITIAL_CREATURE_CAPACITY;
        Self {
            label,
            mesh_near: mesh_near as usize,
            mesh_far: mesh_far as usize,
            near: Vec::with_capacity(cap),
            far: std::array::from_fn(|_| Vec::with_capacity(cap)),
            shadow: Vec::with_capacity(cap),
            buffer: create_creature_buffer(device, label, cap),
            capacity: cap,
        }
    }

    fn clear(&mut self) {
        self.near.clear();
        self.far.iter_mut().for_each(Vec::clear);
        self.shadow.clear();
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
    }

    /// Returns (draw calls, triangles).
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, arena: &GeometryArena, pipeline: &wgpu::RenderPipeline) -> (u32, u32) {
        let near = &arena.meshes[self.mesh_near];
        let far = &arena.meshes[self.mesh_far];
        let mut start = self.near.len() as u32;
        let levels = self.far.iter().zip(&far.lods).map(|(bucket, lod)| {
            let range = start..start + bucket.len() as u32;
            start = range.end;
            (far, lod.range.clone(), range)
        });
        let detailed = (near, near.lods[0].range.clone(), 0..self.near.len() as u32);
        self.draw_ranges(pass, arena, pipeline, std::iter::once(detailed).chain(levels))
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
    restore_pipeline: wgpu::RenderPipeline,
    restore_input: wgpu::BindGroup,
}

pub struct Renderer {
    /// Swapchain image of the current frame, from `acquire` until `render` presents it.
    frame: Option<wgpu::SurfaceTexture>,
    /// The last two submissions, oldest first.
    submitted: [Option<wgpu::SubmissionIndex>; 2],
    surface: Option<wgpu::Surface<'static>>,
    offscreen: Option<wgpu::Texture>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    /// Debug console: write the next presented frame to this PNG path.
    pub screenshot_request: Option<std::path::PathBuf>,
    /// Debug console: export the next frame to this folder (see `scene_dump.rs`).
    pub dump_request: Option<std::path::PathBuf>,
    dump_all: Vec<(usize, InstanceRaw)>,
    /// CPU time of the blocking or driver-heavy steps of the last frame.
    pub timings: FrameTimings,
    /// Parts of the main pass left out for cost measurements (console `omit`, see `SKIP_NAMES`).
    pub skip: u32,
    /// Scene pipelines built from other shader folders, for A/B timing (console `abshaders`).
    pub variants: Vec<[ScenePipelines; 2]>,
    pub variant: Option<usize>,
    hdr_format: wgpu::TextureFormat,
    scene_layout: wgpu::PipelineLayout,
    /// Per-pass GPU times (`--gpu-timing`).
    pub gpu_timer: Option<GpuTimer>,
    can_capture: bool,
    size: (u32, u32),

    // Depth, shadow & offscreen HDR/bloom resources
    depth_view: wgpu::TextureView,
    shadow_view: wgpu::TextureView,
    /// Depth of the static casters alone, and the draw that starts `shadow_map` from it every
    /// frame. `None` on GL, where static casters are drawn every frame instead.
    static_shadow: Option<StaticShadow>,
    /// Light matrix and map of the current frame, and those `static_shadow` was drawn with.
    shadow_key: (Mat4, MapId),
    static_shadow_key: Option<(Mat4, MapId)>,
    /// `Rg11b10Ufloat` where renderable (half the bandwidth), else `Rgba16Float`.
    bloom_bgl: wgpu::BindGroupLayout,
    bloom_sampler: wgpu::Sampler,
    bloom: BloomResources,

    // Shared uniform & bind groups
    uniform: SceneUniform,
    scene_buffer: wgpu::Buffer,
    shadow_bind_group: wgpu::BindGroup,
    scene_bind_group: wgpu::BindGroup,

    // Pipelines
    shadow_pipeline: wgpu::RenderPipeline,
    zombie_shadow_pipeline: wgpu::RenderPipeline,
    xeno_shadow_pipeline: wgpu::RenderPipeline,
    beast_shadow_pipeline: wgpu::RenderPipeline,
    toaster: ScenePipelines,
    photoreal: ScenePipelines,
    bloom_bright_pipeline: wgpu::RenderPipeline,
    bloom_blur_h_pipeline: wgpu::RenderPipeline,
    bloom_blur_v_pipeline: wgpu::RenderPipeline,
    bloom_composite_pipeline: wgpu::RenderPipeline,
    /// The HUD goes into the last color pass: the main one (with depth) in TOASTER, the
    /// composite one in PHOTOREAL.
    hud_toaster_pipeline: wgpu::RenderPipeline,
    hud_photoreal_pipeline: wgpu::RenderPipeline,

    belt: StagingBelt,

    // Uploaded procedural meshes indexed by MeshId as usize
    arena: GeometryArena,

    // Dynamic instance batching, per mesh and detail level
    pending_instances: [[Vec<InstanceRaw>; MAX_LODS]; MeshId::ALL_COUNT],
    /// Moving casters, and static ones gathered only in frames that draw them.
    dynamic_casters: [Vec<InstanceRaw>; MeshId::ALL_COUNT],
    static_casters: [Vec<InstanceRaw>; MeshId::ALL_COUNT],
    draw_batches: Vec<DrawBatch>,
    shadow_batches: Vec<DrawBatch>,
    instance_buffer: wgpu::Buffer,
    instance_capacity: usize,

    // GPU-animated creatures
    zombies: CreatureBatch,
    xenos: CreatureBatch,
    characters: Option<Characters>,
    /// Console switch that forces the procedural soldiers.
    pub procedural_soldiers: bool,

    /// Dinosaurs, squids and machines, one batch per species in `BEASTS` order.
    beasts: [CreatureBatch; BEASTS.len()],

    // Dynamic 2D HUD batching
    hud_vertices: Vec<HudVertex>,
    hud_buffer: wgpu::Buffer,
    hud_capacity: usize,

    // Per-frame culling & mode state
    frustum: Frustum,
    camera_pos: Vec3,
    /// Geometric error allowed per meter of distance (see `LOD_ERROR_PX`).
    lod_slope: f32,
    shadow_center: Vec3,
    sun_dir: Vec3,
    culled_count: u32,
    graphics_mode: GraphicsMode,
    clear_color: [f32; 3],
    /// BLACKSTORM sky darkening (0 = clear, 1 = scorched) and lightning flash (0..1).
    pub storm: f32,
    pub lightning: f32,
    /// Angular radius (sine) of the planet when the scene is in space.
    pub space: Option<f32>,
    // Point lights of the frame: [pos, radius, color, intensity] and squared distance to the target.
    lights: [[f32; 8]; MAX_POINT_LIGHTS],
    light_dist2: [f32; MAX_POINT_LIGHTS],
    light_len: usize,
}

impl Renderer {
    pub async fn new(window: Option<Arc<Window>>, meshes: &[OptimizedMesh]) -> Self {
        let win_size = window.as_ref().map_or_else(
            || crate::engine::arg_size().unwrap_or(winit::dpi::PhysicalSize::new(1280, 720)),
            |w| w.inner_size(),
        );
        let width = win_size.width.max(1);
        let height = win_size.height.max(1);

        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            // `WGPU_BACKEND=vulkan|dx12|gl` overrides the choice.
            backends: wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY | wgpu::Backends::GL),
            ..Default::default()
        });

        let surface = window.map(|window| instance
            .create_surface(window)
            .expect("Failed to create wgpu surface"));

        let adapter = request_adapter_with_fallback(&instance, surface.as_ref()).await;
        let info = adapter.get_info();
        println!("[renderer] {} ({:?})", info.name, info.backend);
        let gpu_timing = std::env::args().any(|a| a == "--gpu-timing");
        let timing_features = if gpu_timing { adapter.features() & wgpu::Features::TIMESTAMP_QUERY } else { wgpu::Features::empty() };

        let rg11b10 = adapter.features() & wgpu::Features::RG11B10UFLOAT_RENDERABLE;
        let hdr_format = if rg11b10.is_empty() {
            wgpu::TextureFormat::Rgba16Float
        } else {
            wgpu::TextureFormat::Rg11b10Ufloat
        };

        let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("toaster_engine_device"),
                    // Textured characters need BC; without it soldiers use the procedural models.
                    required_features: rg11b10 | timing_features | (adapter.features() & wgpu::Features::TEXTURE_COMPRESSION_BC),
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

        // `--novsync` uncaps the frame rate for benchmarking (Immediate > Mailbox > Fifo).
        let novsync = std::env::args().any(|a| a == "--novsync");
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
            format: surface_format,
            width,
            height,
            present_mode,
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        let offscreen = configure_target(surface.as_ref(), &device, &config);

        let depth_view = create_depth_view(&device, width, height);
        let static_shadow = (info.backend != wgpu::Backend::Gl).then(|| create_static_shadow(&device));
        let shadow_view = create_shadow_map(&device, "shadow_map");
        let proc_textures = ProceduralTextures::generate(&device, &queue);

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

        let gpu_timer = (!timing_features.is_empty()).then(|| GpuTimer::new(&device, &queue));
        let default_preset = lighting_preset(TimeOfDay::Day, MapId::EarthOutpost);
        let scene_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene_uniform_buffer"),
            size: std::mem::size_of::<SceneUniform>() as wgpu::BufferAddress,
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
            ],
        });
        let scene_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene_bind_group"),
            layout: &scene_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: scene_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&shadow_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&shadow_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(
                        &proc_textures.albedo_roughness_view,
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&proc_textures.normal_height_view),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(&proc_textures.sampler),
                },
            ],
        });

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
        let bloom = create_bloom_resources(&device, &bloom_bgl, &bloom_sampler, hdr_format, width, height);

        // Shaders: every module is `common + vertex stage + fragment stage` (no duplicated WGSL).
        let shader = |label: &str, src| shaders::module(&device, label, src);
        let sky_shader = shader("sky_shader", wgsl!("common.wgsl", "sky.wgsl"));
        let bloom_shader = shader("bloom_shader", wgsl!("bloom.wgsl"));
        let hud_shader = shader("hud_shader", wgsl!("hud.wgsl"));

        let shader_dir = crate::engine::arg_value("--shader-dir");
        let toaster_shaders = scene_modules(&device, GraphicsMode::Toaster, shader_dir.as_deref());
        let photoreal_shaders = scene_modules(&device, GraphicsMode::Photoreal, shader_dir.as_deref());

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
        let shadow_pipeline = shadow_pipe(&toaster_shaders[0], InstanceRaw::desc());
        let zombie_shadow_pipeline = shadow_pipe(&toaster_shaders[1], ZombieInstanceRaw::desc());
        let xeno_shadow_pipeline = shadow_pipe(&toaster_shaders[2], ZombieInstanceRaw::desc());
        let beast_shadow_pipeline = shadow_pipe(&toaster_shaders[3], ZombieInstanceRaw::desc());

        let toaster = scene_pipelines(&device, &scene_pipeline_layout, &toaster_shaders, &sky_shader, surface_format);
        let photoreal = scene_pipelines(&device, &scene_pipeline_layout, &photoreal_shaders, &sky_shader, hdr_format);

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
        let hud_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("hud_pipeline_layout"),
            bind_group_layouts: &[],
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

        let instance_buffer = create_instance_buffer(&device, INITIAL_INSTANCE_CAPACITY);
        let zombies = CreatureBatch::new(&device, "zombie_instances", MeshId::ZombieUnified, MeshId::ZombieLod);
        let xenos = CreatureBatch::new(&device, "xeno_instances", MeshId::XenomorphUnified, MeshId::XenomorphLod);
        let beasts = BEASTS.map(|m| CreatureBatch::new(&device, "beast_instances", m, m));
        let characters = Characters::new(
            &device,
            &queue,
            &Targets { shadow_bgl: &shadow_bgl, scene_bgl: &scene_bgl, depth: DEPTH_FORMAT, shadow_depth: SHADOW_FORMAT, surface: surface_format, hdr: hdr_format },
        );
        let hud_buffer = create_hud_buffer(&device, INITIAL_HUD_VERTEX_CAPACITY);

        Self {
            screenshot_request: None,
            dump_request: None,
            dump_all: Vec::new(),
            skip: 0,
            variants: Vec::new(),
            variant: None,
            hdr_format,
            scene_layout: scene_pipeline_layout,
            timings: FrameTimings::default(),
            gpu_timer,
            can_capture,
            frame: None,
            submitted: [None, None],
            surface,
            offscreen,
            device,
            queue,
            config,
            size: (width, height),
            depth_view,
            shadow_view,
            static_shadow,
            shadow_key: (Mat4::IDENTITY, MapId::EarthOutpost),
            static_shadow_key: None,
            bloom_bgl,
            bloom_sampler,
            bloom,
            uniform: bytemuck::Zeroable::zeroed(),
            scene_buffer,
            shadow_bind_group,
            scene_bind_group,
            shadow_pipeline,
            zombie_shadow_pipeline,
            xeno_shadow_pipeline,
            beast_shadow_pipeline,
            toaster,
            photoreal,
            bloom_bright_pipeline,
            bloom_blur_h_pipeline,
            bloom_blur_v_pipeline,
            bloom_composite_pipeline,
            hud_toaster_pipeline,
            hud_photoreal_pipeline,
            belt: StagingBelt::new(UPLOAD_CHUNK_SIZE),
            arena,
            pending_instances: std::array::from_fn(|_| std::array::from_fn(|_| Vec::new())),
            dynamic_casters: std::array::from_fn(|_| Vec::new()),
            static_casters: std::array::from_fn(|_| Vec::new()),
            draw_batches: Vec::with_capacity(MeshId::ALL_COUNT * MAX_LODS),
            shadow_batches: Vec::with_capacity(MeshId::ALL_COUNT),
            instance_buffer,
            instance_capacity: INITIAL_INSTANCE_CAPACITY,
            zombies,
            xenos,
            beasts,
            characters,
            procedural_soldiers: false,
            hud_vertices: Vec::with_capacity(INITIAL_HUD_VERTEX_CAPACITY),
            hud_buffer,
            hud_capacity: INITIAL_HUD_VERTEX_CAPACITY,
            frustum: Frustum::from_view_proj(Mat4::IDENTITY),
            camera_pos: Vec3::ZERO,
            lod_slope: 0.0,
            shadow_center: Vec3::ZERO,
            sun_dir: default_preset.sun_dir,
            culled_count: 0,
            graphics_mode: GraphicsMode::Toaster,
            clear_color: default_preset.fog_color,
            storm: 0.0,
            lightning: 0.0,
            space: None,
            lights: [[0.0; 8]; MAX_POINT_LIGHTS],
            light_dist2: [0.0; MAX_POINT_LIGHTS],
            light_len: 0,
        }
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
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
        self.depth_view = create_depth_view(&self.device, width, height);
        self.bloom = create_bloom_resources(
            &self.device,
            &self.bloom_bgl,
            &self.bloom_sampler,
            self.hdr_format,
            width,
            height,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn begin_frame(
        &mut self,
        camera_pos: Vec3,
        camera_target: Vec3,
        view_proj: Mat4,
        frustum: Frustum,
        graphics_mode: GraphicsMode,
        time_of_day: TimeOfDay,
        map_id: MapId,
        elapsed_time: f32,
        flash_pos: Vec3,
        flash_dir: Vec3,
        muzzle_intensity: f32,
    ) {
        for bucket in self.pending_instances.iter_mut().flatten() {
            bucket.clear();
        }
        for bucket in self.dynamic_casters.iter_mut().chain(&mut self.static_casters) {
            bucket.clear();
        }
        self.zombies.clear();
        self.xenos.clear();
        self.beasts.iter_mut().for_each(CreatureBatch::clear);
        if let Some(c) = &mut self.characters {
            c.clear();
        }
        self.hud_vertices.clear();
        self.culled_count = 0;
        self.frustum = frustum;
        self.camera_pos = camera_pos;
        self.shadow_center = snap_shadow_center(camera_target);
        self.graphics_mode = graphics_mode;
        // The length of the second row of view-projection is cot(fov_y / 2).
        let cot = view_proj.row(1).truncate().length();
        let pixels_per_radian = cot * self.size.1 as f32 * 0.5;
        self.lod_slope = self.by_mode(LOD_ERROR_PX) / pixels_per_radian.max(1.0);

        let mut preset = lighting_preset(time_of_day, map_id);
        if map_id == MapId::Blackstorm {
            preset = blend_preset(preset, storm_preset(), self.storm.clamp(0.0, 1.0), self.lightning.clamp(0.0, 1.5));
        }
        if self.space.is_some() {
            preset = space_preset();
        }
        self.clear_color = preset.fog_color;
        self.sun_dir = preset.sun_dir;

        let light_view_proj = compute_snapped_light_view_proj(self.shadow_center, preset.sun_dir);
        self.shadow_key = (light_view_proj, map_id);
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
                time_of_day as u32 as f32,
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
                (map_id == MapId::AlienHive) as u32 as f32,
                if map_id == MapId::Blackstorm { self.storm.clamp(0.0, 1.0) } else { 0.0 },
                self.space.is_some() as u32 as f32,
                self.space.unwrap_or(0.0),
            ],
            light_count: [0.0, (map_id == MapId::Carrier) as u32 as f32, 0.0, 0.0],
            point_lights: [[0.0; 4]; MAX_POINT_LIGHTS * 2],
        };
        self.light_len = 0;
    }

    /// Queues a dynamic point light for this frame. Lights outside the view are dropped; when
    /// the budget is full the light farthest from the camera target is replaced.
    pub fn push_point_light(&mut self, pos: Vec3, radius: f32, color: [f32; 3], intensity: f32) {
        if intensity <= 0.0 || !self.frustum.contains_sphere(pos, radius) {
            return;
        }
        let d2 = pos.distance_squared(self.shadow_center);
        let slot = if self.light_len < MAX_POINT_LIGHTS {
            self.light_len += 1;
            self.light_len - 1
        } else {
            let (far, far_d2) = self
                .light_dist2
                .iter()
                .copied()
                .enumerate()
                .fold((0, f32::MIN), |best, (i, d)| if d > best.1 { (i, d) } else { best });
            if d2 >= far_d2 {
                return;
            }
            far
        };
        self.light_dist2[slot] = d2;
        self.lights[slot] = [pos.x, pos.y, pos.z, radius, color[0], color[1], color[2], intensity];
    }

    /// Adds the scene pipelines of the shaders in `dir` as a variant for A/B timing.
    pub fn add_shader_variant(&mut self, dir: &str) {
        let sky = shaders::module(&self.device, "sky_variant", wgsl!(in Some(dir); "common.wgsl", "sky.wgsl"));
        let build = |mode, format| {
            let modules = scene_modules(&self.device, mode, Some(dir));
            scene_pipelines(&self.device, &self.scene_layout, &modules, &sky, format)
        };
        let set = [build(GraphicsMode::Toaster, self.config.format), build(GraphicsMode::Photoreal, self.hdr_format)];
        self.variants.push(set);
    }

    /// Forgets the cached static shadows. Call before `begin_frame` when world props change.
    pub fn invalidate_static_shadows(&mut self) {
        self.static_shadow_key = None;
    }

    /// Whether this frame has to rasterize the static casters.
    fn draws_static_casters(&self) -> bool {
        self.static_shadow.is_none() || self.static_shadow_key != Some(self.shadow_key)
    }

    /// Submits an instance that may move from one frame to the next.
    pub fn submit(&mut self, mesh: MeshId, instance: InstanceRaw, center: Vec3, radius: f32) {
        self.submit_visible(mesh, instance, center, radius);
        if self.casts_into_shadow_map(mesh, center, radius) && self.shadow_reaches_view(center, radius) {
            push_caster(&mut self.dynamic_casters, mesh, instance);
        }
    }

    /// Submits an instance that never changes: its shadow is cached.
    pub fn submit_static(&mut self, mesh: MeshId, instance: InstanceRaw, center: Vec3, radius: f32) {
        self.submit_visible(mesh, instance, center, radius);
        if self.draws_static_casters() && self.casts_into_shadow_map(mesh, center, radius) {
            push_caster(&mut self.static_casters, mesh, instance);
        }
    }

    /// The shadow of a static instance that is not drawn itself.
    pub fn submit_static_shadow(&mut self, mesh: MeshId, instance: InstanceRaw, center: Vec3, radius: f32) {
        if self.draws_static_casters() && self.casts_into_shadow_map(mesh, center, radius) {
            push_caster(&mut self.static_casters, mesh, instance);
        }
    }

    fn submit_visible(&mut self, mesh: MeshId, instance: InstanceRaw, center: Vec3, radius: f32) {
        if self.dump_request.is_some() {
            self.dump_all.push((mesh as usize, instance));
        }
        if radius > 0.0 && !self.frustum.contains_sphere(center, radius) {
            self.culled_count += 1;
            return;
        }
        let d2 = center.distance_squared(self.camera_pos);
        if radius > 0.0 && radius * radius < d2 * MIN_ANGULAR_RADIUS * MIN_ANGULAR_RADIUS {
            self.culled_count += 1;
            return;
        }
        let mesh_idx = mesh as usize;
        let lod = if radius > 0.0 {
            let mesh = &self.arena.meshes[mesh_idx];
            let scale = instance.max_scale();
            // Culling radii are generous, so the mesh's own bound decides the detail.
            let surface = (d2.sqrt() - radius.min(mesh.radius * scale)).max(0.0) * self.lod_slope / scale;
            pick_lod(&mesh.lods, surface * surface)
        } else {
            0
        };
        self.pending_instances[mesh_idx][lod].push(instance);
    }

    /// Whether a moving caster's shadow can be on screen. Static casters skip this test, since
    /// their cached map outlives the current view.
    fn shadow_reaches_view(&self, center: Vec3, radius: f32) -> bool {
        radius <= 0.0 || shadow_in_view(&self.frustum, self.sun_dir, center, radius)
    }

    fn casts_into_shadow_map(&self, mesh: MeshId, center: Vec3, radius: f32) -> bool {
        casts_shadow(mesh as usize)
            && !(radius > 0.0 && radius < MIN_CASTER_RADIUS)
            && in_shadow_box(self.shadow_center, center, radius)
    }

    /// Camera position of the current frame, for distance-based detail selection.
    pub fn camera_pos(&self) -> Vec3 {
        self.camera_pos
    }

    /// Picks the TOASTER or PHOTOREAL variant of a quality constant.
    pub fn by_mode(&self, values: [f32; 2]) -> f32 {
        values[(self.graphics_mode == GraphicsMode::Photoreal) as usize]
    }

    pub fn submit_uncullable(&mut self, mesh: MeshId, instance: InstanceRaw) {
        let mesh_idx = mesh as usize;
        if self.dump_request.is_some() {
            self.dump_all.push((mesh_idx, instance));
        }
        self.pending_instances[mesh_idx][0].push(instance);
        if casts_shadow(mesh_idx) {
            self.dynamic_casters[mesh_idx].push(instance);
        }
    }

    /// Joint offsets of a textured character, or `None` when the procedural soldier must be used.
    pub fn character_frame(&self, id: CharacterId) -> Option<Frame> {
        self.characters.as_ref().filter(|_| !self.procedural_soldiers).map(|c| c.frame(id))
    }

    /// Joints of the T-pose stored with a textured character.
    pub fn character_bind_pose(&self, id: CharacterId) -> Option<[Mat4; BONES]> {
        self.characters.as_ref().filter(|_| !self.procedural_soldiers).map(|c| c.bind_pose(id))
    }

    pub fn submit_character(&mut self, id: CharacterId, bones: &[Mat4; BONES], tint: [f32; 4], center: Vec3, radius: f32) {
        let visible = radius <= 0.0 || self.frustum.contains_sphere(center, radius);
        if !visible {
            self.culled_count += 1;
        }
        let shadow = in_shadow_box(self.shadow_center, center, radius) && self.shadow_reaches_view(center, radius);
        let distance = center.distance(self.camera_pos);
        let lod = CHARACTER_LOD_DIST.iter().filter(|&&d| distance > self.by_mode(d)).count();
        if let Some(c) = self.characters.as_mut().filter(|_| visible || shadow) {
            c.push(id, bones, tint, visible.then_some(lod), shadow, false);
        }
    }

    /// First-person arms: only the arm triangles, never culled, without a shadow.
    pub fn submit_character_arms(&mut self, id: CharacterId, bones: &[Mat4; BONES], tint: [f32; 4]) {
        if let Some(c) = &mut self.characters {
            c.push(id, bones, tint, Some(0), false, true);
        }
    }

    pub fn submit_zombie(&mut self, inst: ZombieInstanceRaw, center: Vec3, radius: f32) {
        let mesh = self.zombies.mesh_far;
        let (visible, level, shadow) = self.classify_creature(mesh, inst.pos_scale[3], center, radius);
        push_creature(&mut self.zombies, inst, visible, level, shadow);
    }

    pub fn submit_xenomorph(&mut self, inst: ZombieInstanceRaw, center: Vec3, radius: f32) {
        let mesh = self.xenos.mesh_far;
        let (visible, level, shadow) = self.classify_creature(mesh, inst.pos_scale[3], center, radius);
        push_creature(&mut self.xenos, inst, visible, level, shadow);
    }

    /// Returns (inside frustum, level of the LOD mesh or `None` for the detailed one, inside the
    /// shadow map).
    fn classify_creature(&mut self, mesh_far: usize, scale: f32, center: Vec3, radius: f32) -> (bool, Option<usize>, bool) {
        let visible = radius <= 0.0 || self.frustum.contains_sphere(center, radius);
        if !visible {
            self.culled_count += 1;
        }
        let switch = self.by_mode(CREATURE_LOD_DIST);
        let d2 = center.distance_squared(self.camera_pos);
        let level = (d2 >= switch * switch).then(|| {
            let allowed = (d2.sqrt() - radius).max(0.0) * self.lod_slope / scale;
            pick_lod(&self.arena.meshes[mesh_far].lods, allowed * allowed)
        });
        let shadow = in_shadow_box(self.shadow_center, center, radius) && self.shadow_reaches_view(center, radius);
        (visible, level, shadow)
    }

    /// Queues a GPU-animated beast rig (one of `BEASTS`).
    pub fn submit_beast(&mut self, mesh: MeshId, inst: ZombieInstanceRaw, center: Vec3, radius: f32) {
        let Some(k) = BEASTS.iter().position(|&m| m == mesh) else {
            debug_assert!(false, "not a beast mesh: {mesh:?}");
            return;
        };
        let (visible, level, shadow) = self.classify_creature(mesh as usize, inst.pos_scale[3], center, radius);
        push_creature(&mut self.beasts[k], inst, visible, level, shadow);
    }

    /// Appends a solid 2D rectangle specified in normalized top-left `(0..1, 0..1)` coordinates.
    pub fn submit_hud_rect(&mut self, x01: f32, y01: f32, w01: f32, h01: f32, color: [f32; 4]) {
        let x0 = x01 * 2.0 - 1.0;
        let x1 = (x01 + w01) * 2.0 - 1.0;
        let y0 = 1.0 - y01 * 2.0;
        let y1 = 1.0 - (y01 + h01) * 2.0;
        let color = color.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);

        self.hud_vertices.extend_from_slice(&[
            HudVertex { pos: [x0, y0], color },
            HudVertex { pos: [x0, y1], color },
            HudVertex { pos: [x1, y1], color },
            HudVertex { pos: [x0, y0], color },
            HudVertex { pos: [x1, y1], color },
            HudVertex { pos: [x1, y0], color },
        ]);
    }

    /// Waits until the next frame can start and takes its image, unless it is already held.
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
        let start = std::time::Instant::now();
        // Stay one frame ahead of the GPU. With a longer queue the driver blocks the loop and then
        // releases several frames at once, which shows as 1 ms and 40 ms frames.
        if let Some(index) = self.submitted[0].take() {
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
        for lod in 0..MAX_LODS {
            for (mesh_idx, levels) in self.pending_instances.iter().enumerate() {
                self.draw_batches.extend(batch(mesh_idx, lod, &levels[lod]));
            }
        }
        let main_instances = self.draw_batches.last().map_or(0, |b| b.end);

        let mut dynamic_batches = 0;
        for casters in [&self.dynamic_casters, &self.static_casters] {
            dynamic_batches = self.shadow_batches.len();
            for (mesh_idx, bucket) in casters.iter().enumerate() {
                self.shadow_batches.extend(batch(mesh_idx, 0, bucket));
            }
        }

        let total_packed = self.shadow_batches.last().map_or(main_instances, |b| b.end) as usize;
        if total_packed > 0 {
            self.ensure_instance_capacity(total_packed);
        }
        if !self.hud_vertices.is_empty() {
            self.ensure_hud_capacity(self.hud_vertices.len());
        }

        self.uniform.light_count[0] = self.light_len as f32;
        for (i, l) in self.lights[..self.light_len].iter().enumerate() {
            self.uniform.point_lights[i * 2] = [l[0], l[1], l[2], l[3]];
            self.uniform.point_lights[i * 2 + 1] = [l[4], l[5], l[6], l[7]];
        }
        if let Some(dir) = self.dump_request.take() {
            match self.dump_scene(&dir) {
                Ok(()) => println!("[console] scene written to {}", dir.display()),
                Err(e) => println!("[console] scene export failed: {e}"),
            }
        }
        let output = self.frame.take();
        let t_encode = std::time::Instant::now();
        let target = output.as_ref().map(|o| &o.texture)
            .or(self.offscreen.as_ref()).expect("configured render target");
        let color_view = target
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame_encoder"),
            });

        // Uploads go straight into mapped staging memory, ahead of the passes that read them.
        let (dynamic, statics) = self.shadow_batches.split_at(dynamic_batches);
        let buckets = self
            .draw_batches
            .iter()
            .map(|b| &self.pending_instances[b.mesh_idx][b.lod])
            .chain(dynamic.iter().map(|b| &self.dynamic_casters[b.mesh_idx]))
            .chain(statics.iter().map(|b| &self.static_casters[b.mesh_idx]));
        let mut uploader = Uploader { belt: &mut self.belt, device: &self.device, encoder: &mut encoder };
        uploader.write(&self.instance_buffer, total_packed, buckets.map(Vec::as_slice));
        uploader.write(&self.scene_buffer, 1, [std::slice::from_ref(&self.uniform)]);
        uploader.write(&self.hud_buffer, self.hud_vertices.len(), [self.hud_vertices.as_slice()]);
        self.zombies.upload(&mut uploader);
        self.xenos.upload(&mut uploader);
        self.beasts.iter_mut().for_each(|b| b.upload(&mut uploader));
        self.belt.finish();
        if let Some(c) = &mut self.characters {
            c.upload(&self.device, &self.queue);
        }
        let character_count = self.characters.as_ref().map_or(0, |c| c.visible());
        let zombie_main_count = self.zombies.visible();
        let xeno_main_count = self.xenos.visible();
        let beast_main_count: u32 = self.beasts.iter().map(CreatureBatch::visible).sum();

        let mut draw_calls = 0_u32;
        let mut triangles = 0_u32;

        let draws_statics = self.static_shadow.is_some() && self.draws_static_casters();
        let photoreal = self.graphics_mode == GraphicsMode::Photoreal;
        if let Some(t) = &mut self.gpu_timer {
            t.begin([draws_statics, true, true, photoreal, photoreal, photoreal, photoreal]);
        }

        // Pass 1: shadow map. Static casters come from the cache (or are drawn here on GL), moving
        // ones on top.
        {
            let (dynamic, statics) = self.shadow_batches.split_at(dynamic_batches);
            if let Some(cache) = &self.static_shadow {
                if draws_statics {
                    let mut pass = self.begin_shadow_pass(&mut encoder, &cache.view, wgpu::LoadOp::Clear(1.0), 0);
                    let (calls, tris) = self.draw_casters(&mut pass, statics);
                    draw_calls += calls;
                    triangles += tris;
                }
            }
            {
                let mut pass = self.begin_shadow_pass(&mut encoder, &self.shadow_view, wgpu::LoadOp::Clear(1.0), 1);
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
                for beast in &self.beasts {
                    let (calls, tris) = beast.draw_shadow(&mut pass, &self.arena, &self.beast_shadow_pipeline);
                    draw_calls += calls;
                    triangles += tris;
                }
                for (calls, tris) in [
                    self.draw_casters(&mut pass, statics),
                    self.draw_casters(&mut pass, dynamic),
                    self.zombies.draw_shadow(&mut pass, &self.arena, &self.zombie_shadow_pipeline),
                    self.xenos.draw_shadow(&mut pass, &self.arena, &self.xeno_shadow_pipeline),
                    // Last: characters bind their own vertex and index buffers.
                    self.characters.as_ref().map_or((0, 0), |c| c.draw_shadow(&mut pass)),
                ] {
                    draw_calls += calls;
                    triangles += tris;
                }
            }
        }

        // Pass 2: Main forward shaded pass (Toaster -> swapchain directly; Photoreal -> offscreen HDR)
        {
            let (pass_label, target_view, pipes) = match self.graphics_mode {
                GraphicsMode::Toaster => ("main_pass", &color_view, &self.toaster),
                GraphicsMode::Photoreal => ("photoreal_hdr_pass", &self.bloom.hdr_view, &self.photoreal),
            };

            let pipes = match self.variant {
                Some(v) => &self.variants[v][(self.graphics_mode == GraphicsMode::Photoreal) as usize],
                None => pipes,
            };
            let mut main_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(pass_label),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: self.clear_color[0] as f64,
                            g: self.clear_color[1] as f64,
                            b: self.clear_color[2] as f64,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: self.gpu_timer.as_ref().and_then(|t| t.writes(2)),
                occlusion_query_set: None,
            });

            main_pass.set_bind_group(0, &self.scene_bind_group, &[]);
            let skips = |bit: u32| self.skip >> bit & 1 != 0;
            if skips(6) {
                main_pass.set_scissor_rect(0, 0, 1, 1);
            }
            // Characters bind their own vertex and index buffers, so they go before the arena.
            if let Some(c) = self.characters.as_ref().filter(|_| !skips(3)) {
                let (calls, tris) = c.draw(&mut main_pass, self.graphics_mode == GraphicsMode::Photoreal);
                draw_calls += calls;
                triangles += tris;
            }
            self.arena.bind(&mut main_pass);
            for beast in self.beasts.iter().filter(|_| !skips(4)) {
                let (calls, tris) = beast.draw(&mut main_pass, &self.arena, &pipes.beast);
                draw_calls += calls;
                triangles += tris;
            }
            for (batch, pipe) in [(&self.zombies, &pipes.zombie), (&self.xenos, &pipes.xeno)] {
                if skips(4) {
                    break;
                }
                let (calls, tris) = batch.draw(&mut main_pass, &self.arena, pipe);
                draw_calls += calls;
                triangles += tris;
            }
            // Front-to-back friendly order: animated creatures, then props, terrain LAST.
            // The terrain covers most of the screen; drawing it after everything else lets
            // early-Z reject every ground pixel hidden under props/creatures (no double shading).
            if !self.draw_batches.is_empty() {
                main_pass.set_pipeline(&pipes.statics);
                main_pass.set_vertex_buffer(1, self.instance_buffer.slice(..));

                for terrain_pass in [false, true] {
                    for batch in &self.draw_batches {
                        let mesh = &self.arena.meshes[batch.mesh_idx];
                        if mesh.chunks.is_empty() == terrain_pass || is_water(batch.mesh_idx) {
                            continue;
                        }
                        let kind = match batch.mesh_idx {
                            _ if terrain_pass => 0,
                            m if m == MeshId::GrassPatch as usize => 1,
                            _ => 2,
                        };
                        if skips(kind) {
                            continue;
                        }
                        let instances = batch.start..batch.end;
                        if terrain_pass {
                            let view = TerrainView { frustum: &self.frustum, eye: self.camera_pos, lod_slope: self.lod_slope };
                            let (calls, tris) = draw_terrain_chunks(&mut main_pass, &self.arena, mesh, &view, instances);
                            draw_calls += calls;
                            triangles += tris;
                        } else {
                            let range = mesh.lods[batch.lod].range.clone();
                            triangles += range.len() as u32 / 3 * (batch.end - batch.start);
                            self.arena.draw(&mut main_pass, mesh, range, instances);
                            draw_calls += 1;
                        }
                    }
                }
            }

            // Sky last at the far plane: only pixels not covered by geometry are shaded.
            if !skips(5) {
                main_pass.set_pipeline(&pipes.sky);
                main_pass.draw(0..3, 0..1);
                draw_calls += 1;
            }

            // Water lets everything already drawn show through.
            for batch in self.draw_batches.iter().filter(|b| is_water(b.mesh_idx) && !skips(0)) {
                let mesh = &self.arena.meshes[batch.mesh_idx];
                let range = mesh.lods[batch.lod].range.clone();
                main_pass.set_pipeline(&pipes.water);
                main_pass.set_vertex_buffer(1, self.instance_buffer.slice(..));
                triangles += range.len() as u32 / 3 * (batch.end - batch.start);
                self.arena.draw(&mut main_pass, mesh, range, batch.start..batch.end);
                draw_calls += 1;
            }

            if self.graphics_mode == GraphicsMode::Toaster {
                draw_calls += self.draw_hud(&mut main_pass, &self.hud_toaster_pipeline);
            }
        }

        // Optional HDR Bloom post-process pipeline (Photoreal mode only)
        if self.graphics_mode == GraphicsMode::Photoreal {
            let timer = |p| self.gpu_timer.as_ref().and_then(|t| t.writes(p));
            run_fullscreen_pass(
                &mut encoder,
                "bloom_bright_pass",
                &self.bloom.bloom_a_view,
                &self.bloom_bright_pipeline,
                &self.bloom.bright_bg,
                timer(3),
            );
            run_fullscreen_pass(
                &mut encoder,
                "bloom_blur_h_pass",
                &self.bloom.bloom_b_view,
                &self.bloom_blur_h_pipeline,
                &self.bloom.blur_h_bg,
                timer(4),
            );
            run_fullscreen_pass(
                &mut encoder,
                "bloom_blur_v_pass",
                &self.bloom.bloom_a_view,
                &self.bloom_blur_v_pipeline,
                &self.bloom.blur_v_bg,
                timer(5),
            );
            let mut composite_pass = run_fullscreen_pass(
                &mut encoder,
                "bloom_composite_pass",
                &color_view,
                &self.bloom_composite_pipeline,
                &self.bloom.composite_bg,
                timer(6),
            );
            draw_calls += 4 + self.draw_hud(&mut composite_pass, &self.hud_photoreal_pipeline);
        }

        let capture = match self.screenshot_request.take() {
            Some(path) if self.can_capture => {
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
        let t_submit = std::time::Instant::now();
        let index = self.queue.submit(std::iter::once(commands));
        self.submitted = [self.submitted[1].take(), Some(index)];
        self.timings.submit = lap(t_submit);
        self.belt.recall();
        if let Some(t) = &mut self.gpu_timer {
            t.end();
        }
        self.static_shadow_key = Some(self.shadow_key);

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
            match crate::engine::png::write_rgba_png(&path, w, h, &rgba) {
                Ok(()) => println!("[console] screenshot saved {}", path.display()),
                Err(e) => println!("[console] screenshot failed {}: {e}", path.display()),
            }
        }

        if let Some(frame) = output {
            let t_present = std::time::Instant::now();
            frame.present();
            self.timings.present = lap(t_present);
        }

        RenderStats {
            draw_calls,
            total_instances: main_instances + zombie_main_count + xeno_main_count + beast_main_count + character_count,
            culled_instances: self.culled_count,
            triangles,
        }
    }

    fn begin_shadow_pass<'e>(
        &self,
        encoder: &'e mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        load: wgpu::LoadOp<f32>,
        timer_pass: usize,
    ) -> wgpu::RenderPass<'e> {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("shadow_pass"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view,
                depth_ops: Some(wgpu::Operations { load, store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            timestamp_writes: self.gpu_timer.as_ref().and_then(|t| t.writes(timer_pass)),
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
        pass.set_vertex_buffer(0, self.hud_buffer.slice(..));
        pass.draw(0..self.hud_vertices.len() as u32, 0..1);
        1
    }

    fn ensure_instance_capacity(&mut self, required: usize) {
        if required <= self.instance_capacity {
            return;
        }
        let new_cap = required.max(self.instance_capacity * 2).next_power_of_two();
        self.instance_buffer = create_instance_buffer(&self.device, new_cap);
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

struct TerrainView<'a> {
    frustum: &'a Frustum,
    eye: Vec3,
    lod_slope: f32,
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
    for chunk in &mesh.chunks {
        let center = (chunk.min + chunk.max) * 0.5;
        if !view.frustum.contains_sphere(center, chunk.max.distance(center)) {
            continue;
        }
        let d2 = view.eye.distance_squared(view.eye.clamp(chunk.min, chunk.max));
        let range = chunk.lods[pick_lod(&chunk.lods, d2 * view.lod_slope * view.lod_slope)].range.clone();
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

fn is_water(mesh_idx: usize) -> bool {
    mesh_idx == MeshId::Sea as usize || mesh_idx == MeshId::RiverWater as usize
}

fn casts_shadow(mesh_idx: usize) -> bool {
    mesh_idx != MeshId::Terrain as usize
        && mesh_idx != MeshId::TerrainAlien as usize
        && mesh_idx != MeshId::TerrainCity as usize
        && mesh_idx != MeshId::TerrainWaste as usize
        && mesh_idx != MeshId::TerrainRefinery as usize
        && mesh_idx != MeshId::ColonyGround as usize
        && mesh_idx != MeshId::Islet as usize
        && mesh_idx != MeshId::TerrainJungle as usize
        && mesh_idx != MeshId::TerrainIce as usize
        && mesh_idx != MeshId::Sea as usize
        && mesh_idx != MeshId::Seabed as usize
        && mesh_idx != MeshId::SelectRing as usize
        && mesh_idx != MeshId::RiverWater as usize
        && mesh_idx != MeshId::Fern as usize
        && mesh_idx != MeshId::StormCloud as usize
        && mesh_idx != MeshId::Tracer as usize
        && mesh_idx != MeshId::Particle as usize
        && mesh_idx != MeshId::GrassPatch as usize
        && mesh_idx != MeshId::HiveTendrils as usize
        && mesh_idx != MeshId::BarbedWire as usize
        && mesh_idx != MeshId::Rubble as usize
}

fn push_caster(casters: &mut [Vec<InstanceRaw>; MeshId::ALL_COUNT], mesh: MeshId, instance: InstanceRaw) {
    // Conifer shadows are soft blobs at 8 cm per texel: the LOD tree is enough.
    let caster = if mesh == MeshId::Tree { MeshId::TreeLod } else { mesh };
    casters[caster as usize].push(instance);
}

/// Camera target snapped to the `SHADOW_CELL` grid, at most half a cell away per axis.
fn snap_shadow_center(target: Vec3) -> Vec3 {
    let snap = |v: f32| (v / SHADOW_CELL).round() * SHADOW_CELL;
    Vec3::new(snap(target.x), SHADOW_CENTER_Y, snap(target.z))
}

/// Whether a caster's bounding sphere overlaps the area covered by the shadow map.
fn in_shadow_box(box_center: Vec3, center: Vec3, radius: f32) -> bool {
    let extent = SHADOW_HALF_EXTENT + radius.max(0.0);
    (center.x - box_center.x).abs() <= extent && (center.z - box_center.z).abs() <= extent
}

/// Sweeps a caster's bounding sphere away from the sun until it is wholly below the ground and
/// tests the swept volume against the view frustum. `sun_dir` points to the sun, above the horizon.
fn shadow_in_view(frustum: &Frustum, sun_dir: Vec3, center: Vec3, radius: f32) -> bool {
    let length = (center.y + radius - GROUND_FLOOR).max(0.0) / sun_dir.y;
    frustum.intersects_capsule(center, center - sun_dir * length, radius + SHADOW_FILTER_MARGIN)
}

fn compute_snapped_light_view_proj(camera_target: Vec3, sun_dir: Vec3) -> Mat4 {
    let up = if sun_dir.y.abs() > 0.99 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    let light_view_origin = Mat4::look_to_rh(Vec3::ZERO, -sun_dir, up);
    let target_light = light_view_origin.transform_point3(camera_target);

    let texel_size = (SHADOW_HALF_EXTENT * 2.0) / SHADOW_MAP_SIZE as f32;
    let snapped_x = (target_light.x / texel_size).floor() * texel_size;
    let snapped_y = (target_light.y / texel_size).floor() * texel_size;
    let snapped_target = light_view_origin
        .inverse()
        .transform_point3(Vec3::new(snapped_x, snapped_y, target_light.z));

    let light_pos = snapped_target + sun_dir * SHADOW_DIST;
    let light_view = Mat4::look_at_rh(light_pos, snapped_target, up);
    let light_proj = Mat4::orthographic_rh(
        -SHADOW_HALF_EXTENT,
        SHADOW_HALF_EXTENT,
        -SHADOW_HALF_EXTENT,
        SHADOW_HALF_EXTENT,
        SHADOW_NEAR,
        SHADOW_FAR,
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

fn create_depth_view(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("main_depth_texture"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

fn create_shadow_map(device: &wgpu::Device, label: &str) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: SHADOW_MAP_SIZE,
            height: SHADOW_MAP_SIZE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: SHADOW_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

fn create_hdr_view(
    device: &wgpu::Device,
    label: &str,
    format: wgpu::TextureFormat,
    width: u32,
    height: u32,
) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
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
    format: wgpu::TextureFormat,
    width: u32,
    height: u32,
) -> BloomResources {
    let w = width.max(1);
    let h = height.max(1);
    let qw = (w / 4).max(1);
    let qh = (h / 4).max(1);

    let hdr_view = create_hdr_view(device, "hdr_scene_texture", format, w, h);
    let bloom_a_view = create_hdr_view(device, "bloom_a_texture", format, qw, qh);
    let bloom_b_view = create_hdr_view(device, "bloom_b_texture", format, qw, qh);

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

fn create_static_shadow(device: &wgpu::Device) -> StaticShadow {
    let view = create_shadow_map(device, "static_shadow_map");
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
    let restore_input = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("shadow_restore_bind_group"),
        layout: &restore_pipeline.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) }],
    });
    StaticShadow { view, restore_pipeline, restore_input }
}

fn create_fullscreen_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    label: &str,
    fs_entry: &str,
    target_format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_fullscreen"),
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

/// Static, zombie, xenomorph and beast modules of one graphics mode.
fn scene_modules(device: &wgpu::Device, mode: GraphicsMode, dir: Option<&str>) -> [wgpu::ShaderModule; 4] {
    macro_rules! modules {
        ($fs:literal) => {
            [
                wgsl!(in dir; "common.wgsl", "vs_static.wgsl", $fs),
                wgsl!(in dir; "common.wgsl", "anim_zombie.wgsl", "creature_vs.wgsl", $fs),
                wgsl!(in dir; "common.wgsl", "anim_xeno.wgsl", "creature_vs.wgsl", $fs),
                wgsl!(in dir; "common.wgsl", "anim_beast.wgsl", "creature_vs.wgsl", $fs),
            ]
        };
    }
    let sources = match mode {
        GraphicsMode::Toaster => modules!("fs_toaster.wgsl"),
        GraphicsMode::Photoreal => modules!("fs_photoreal.wgsl"),
    };
    let label = dir.unwrap_or("scene_shader");
    sources.map(|src| shaders::module(device, label, src))
}

fn scene_pipelines(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    modules: &[wgpu::ShaderModule; 4],
    sky: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
) -> ScenePipelines {
    let geo = |module: &wgpu::ShaderModule, instances: wgpu::VertexBufferLayout<'static>| {
        create_geometry_pipeline(device, layout, module, instances, Some(format))
    };
    ScenePipelines {
        statics: geo(&modules[0], InstanceRaw::desc()),
        zombie: geo(&modules[1], ZombieInstanceRaw::desc()),
        xeno: geo(&modules[2], ZombieInstanceRaw::desc()),
        beast: geo(&modules[3], ZombieInstanceRaw::desc()),
        sky: create_sky_pipeline(device, layout, sky, format),
        water: geometry_pipeline(device, layout, &modules[0], InstanceRaw::desc(), Some(format), true),
    }
}

fn create_instance_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("instance_buffer"),
        size: (capacity * std::mem::size_of::<InstanceRaw>()) as wgpu::BufferAddress,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn create_creature_buffer(device: &wgpu::Device, label: &str, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: (capacity * std::mem::size_of::<ZombieInstanceRaw>()) as wgpu::BufferAddress,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

#[inline]
fn push_creature(batch: &mut CreatureBatch, inst: ZombieInstanceRaw, visible: bool, level: Option<usize>, shadow: bool) {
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
    geometry_pipeline(device, layout, module, instances, color, false)
}

/// `water` selects the blended surface stage.
fn geometry_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    instances: wgpu::VertexBufferLayout<'static>,
    color: Option<wgpu::TextureFormat>,
    water: bool,
) -> wgpu::RenderPipeline {
    let targets = [color.map(|format| wgpu::ColorTargetState {
        format,
        blend: water.then_some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        write_mask: wgpu::ColorWrites::ALL,
    })];
    let is_shadow = color.is_none();
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(if is_shadow { "shadow_geometry" } else { "scene_geometry" }),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(if is_shadow { "vs_shadow" } else { "vs_main" }),
            buffers: &[Vertex::desc(), instances],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: color.map(|_| wgpu::FragmentState {
            module,
            entry_point: Some(if water { "fs_water" } else { "fs_main" }),
            targets: &targets,
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState {
            cull_mode: Some(if is_shadow { wgpu::Face::Front } else { wgpu::Face::Back }),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: if is_shadow { SHADOW_FORMAT } else { DEPTH_FORMAT },
            depth_write_enabled: !water,
            depth_compare: if is_shadow { wgpu::CompareFunction::LessEqual } else { wgpu::CompareFunction::Less },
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
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("sky_pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_sky"),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs_sky"),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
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
    Some(device.create_texture(&wgpu::TextureDescriptor {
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
        usage: config.usage,
        view_formats: &[],
    }))
}

#[cfg(test)]
mod shader_tests {
    use wgpu::naga;

    use crate::wgsl;

    #[test]
    fn shader_shadow_map_size_matches() {
        let constant = format!("const SHADOW_SIZE: f32 = {}.0;", super::SHADOW_MAP_SIZE);
        assert!(wgsl!("common.wgsl").contains(&constant));
    }

    #[test]
    fn scene_shaders_validate() {
        let modules = [
            wgsl!("common.wgsl", "vs_static.wgsl", "fs_toaster.wgsl"),
            wgsl!("common.wgsl", "anim_zombie.wgsl", "creature_vs.wgsl", "fs_toaster.wgsl"),
            wgsl!("common.wgsl", "anim_xeno.wgsl", "creature_vs.wgsl", "fs_toaster.wgsl"),
            wgsl!("common.wgsl", "anim_beast.wgsl", "creature_vs.wgsl", "fs_toaster.wgsl"),
            wgsl!("common.wgsl", "vs_static.wgsl", "fs_photoreal.wgsl"),
            wgsl!("common.wgsl", "anim_zombie.wgsl", "creature_vs.wgsl", "fs_photoreal.wgsl"),
            wgsl!("common.wgsl", "anim_xeno.wgsl", "creature_vs.wgsl", "fs_photoreal.wgsl"),
            wgsl!("common.wgsl", "anim_beast.wgsl", "creature_vs.wgsl", "fs_photoreal.wgsl"),
            wgsl!("common.wgsl", "character_vs.wgsl", "fs_toaster.wgsl", "fs_character_toaster.wgsl"),
            wgsl!("common.wgsl", "character_vs.wgsl", "fs_photoreal.wgsl", "fs_character_photoreal.wgsl"),
            wgsl!("common.wgsl", "sky.wgsl"),
            wgsl!("shadow_restore.wgsl"),
        ];
        for source in &modules {
            let module = naga::front::wgsl::parse_str(source).unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
                .validate(&module)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
        }
    }
}

#[cfg(test)]
mod shadow_tests {
    use glam::{Mat4, Vec3};

    use super::{shadow_in_view, snap_shadow_center, GROUND_FLOOR, SHADOW_CELL};
    use crate::engine::math::Frustum;
    use crate::engine::mesh::terrain_height;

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
    fn ground_floor_is_below_the_terrain() {
        for i in -700..=700 {
            for j in -700..=700 {
                assert!(terrain_height(i as f32 * 0.1, j as f32 * 0.1) >= GROUND_FLOOR);
            }
        }
    }

    #[test]
    fn shadow_center_stays_within_half_a_cell() {
        for i in -100..=100 {
            let target = Vec3::new(i as f32 * 0.37, 2.5, i as f32 * -0.53);
            let off = snap_shadow_center(target) - target;
            assert!(off.x.abs() <= SHADOW_CELL * 0.5 && off.z.abs() <= SHADOW_CELL * 0.5);
        }
    }
}
