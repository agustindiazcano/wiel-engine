//! Wiel Engine: a renderer for slow PCs built on `wgpu`, plus the pieces around it (camera,
//! input, sound mixer, frame pacing, procedural meshes).
//!
//! A game registers its meshes, creatures and characters in a [`content::Content`], creates a
//! [`renderer::Renderer`] and, every frame, calls `acquire`, `begin_frame`, the `submit_*` methods
//! and `render`.

pub use {glam, wgpu, winit};

pub mod audio;
pub mod bc7;
pub mod camera;
pub mod characters;
pub mod content;
pub mod decals;
pub mod font;
pub mod frame_clock;
pub mod geometry;
pub mod gi;
pub mod gpu_timer;
pub mod hiz;
pub mod hud;
pub mod impostors;
pub mod shaders;
pub mod input;
pub mod lighting;
pub mod lights;
pub mod math;
pub mod memory;
pub mod mesh;
pub mod ocean;
mod occlusion;
pub mod os;
pub mod particles;
pub mod pbr_asset;
pub mod png;
mod post;
pub mod quality;
pub mod renderer;
pub mod sea;
pub mod smoke;
pub mod spatial;
pub mod targets;
pub mod textures;
pub mod types;

pub use camera::TacticalCamera;
pub use input::InputState;
pub use math::{Aabb, Frustum, Ray, Transform};
pub use quality::Quality;
pub use renderer::Renderer;
pub use spatial::SpatialGrid;
pub use types::{
    GraphicsMode, HudVertex, InstanceRaw, MeshData, RenderStats, SceneUniform, TimeOfDay,
    Vertex, CreatureInstance,
};
