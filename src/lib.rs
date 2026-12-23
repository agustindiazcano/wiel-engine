//! Toaster Engine 3D: a renderer for slow PCs built on `wgpu`, plus the pieces around it (camera,
//! input, sound mixer, frame pacing, procedural meshes).
//!
//! A game registers its meshes, creatures and characters in a [`content::Content`], creates a
//! [`renderer::Renderer`] and, every frame, calls `acquire`, `begin_frame`, the `submit_*` methods
//! and `render`.

pub use {glam, wgpu, winit};

pub mod audio;
pub mod camera;
pub mod characters;
pub mod content;
pub mod font;
pub mod frame_clock;
pub mod geometry;
pub mod gpu_timer;
pub mod shaders;
pub mod input;
pub mod lighting;
pub mod math;
pub mod mesh;
pub mod os;
pub mod png;
pub mod renderer;
pub mod spatial;
pub mod textures;
pub mod types;

pub use camera::TacticalCamera;
pub use input::InputState;
pub use math::{Aabb, Frustum, Ray, Transform};
pub use renderer::Renderer;
pub use spatial::SpatialGrid;
pub use types::{
    GraphicsMode, HudVertex, InstanceRaw, MeshData, RenderStats, SceneUniform, TimeOfDay,
    Vertex, CreatureInstance,
};

/// Value following `name` on the command line.
pub fn arg_value(name: &str) -> Option<String> {
    let mut args = std::env::args().skip_while(|a| a != name);
    args.next().and_then(|_| args.next())
}

/// `--size WxH`: window or offscreen size in physical pixels.
pub fn arg_size() -> Option<winit::dpi::PhysicalSize<u32>> {
    let value = arg_value("--size")?;
    let (w, h) = value.split_once('x')?;
    Some(winit::dpi::PhysicalSize::new(w.parse().ok()?, h.parse().ok()?))
}
