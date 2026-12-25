//! Wiel Engine: a renderer for slow PCs built on `wgpu`, plus the pieces around it (camera,
//! input, sound mixer, frame pacing, procedural meshes).
//!
//! A game registers its meshes, creatures and characters in a [`content::Content`], creates a
//! [`renderer::Renderer`] and, every frame, calls `acquire`, `begin_frame`, the `submit_*` methods
//! and `render`.

pub use {glam, wgpu, winit};

// Optional standalone visual-art studies; no renderer registration.
pub mod art_birefringence;
pub mod art_cloth_drape;
pub mod art_crackle;
pub mod art_drop;
pub mod art_glaze;
pub mod art_leaf_growth;
pub mod art_materials;
pub mod art_mips;
pub mod art_pigments;
pub mod art_porcelain;
pub mod art_rainbow;
pub mod art_slope_filter;
pub mod art_strata;
pub mod art_thinfilm;
pub mod art_wear;
pub mod art_weave;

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
mod occlusion;
pub mod os;
pub mod png;
pub mod renderer;
pub mod sea;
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
