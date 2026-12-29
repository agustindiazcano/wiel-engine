//! Everything a game registers with the renderer: meshes, GPU-animated creatures and skinned
//! characters. The engine only knows their positions in these lists.

use std::borrow::Cow;

use crate::characters::CharacterFiles;
use crate::mesh::OptimizedMesh;
use crate::shaders::{self, shader_file};
use crate::types::{GraphicsMode, MeshIndex};

/// WGSL that animates a family of creatures on the GPU. It defines
/// `fn animate(vert: VertexInput, inst: CreatureInstance) -> Posed` and may use everything in
/// `common.wgsl` and `creature_vs.wgsl`.
#[derive(Copy, Clone, Debug)]
pub struct Rig {
    /// Name looked for in `Options::shader_dir`.
    pub file: &'static str,
    pub source: &'static str,
}

impl Rig {
    /// Module of the rig with the lighting of `mode`.
    pub(crate) fn module(&self, mode: GraphicsMode, dir: Option<&str>) -> Cow<'static, str> {
        let parts = [shader_file!("common.wgsl"), (self.file, self.source), shader_file!("creature_vs.wgsl"), fragment_stage(mode)];
        shaders::assemble_from(dir, &parts)
    }

    /// Module of the rig for the per-object velocity pass.
    pub(crate) fn velocity_module(&self, dir: Option<&str>) -> Cow<'static, str> {
        let parts = [shader_file!("common.wgsl"), (self.file, self.source), shader_file!("velocity_creature.wgsl")];
        shaders::assemble_from(dir, &parts)
    }

    /// Compiles the rig against the engine shaders without a GPU. Meant for tests.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn validate(&self) -> Result<(), String> {
        [GraphicsMode::Toaster, GraphicsMode::Photoreal]
            .into_iter()
            .try_for_each(|mode| shaders::validate(&self.module(mode, None)))?;
        shaders::validate(&self.velocity_module(None))
    }
}

/// Fragment stage shared by static meshes and creatures.
pub(crate) fn fragment_stage(mode: GraphicsMode) -> (&'static str, &'static str) {
    match mode {
        GraphicsMode::Toaster => shader_file!("fs_toaster.wgsl"),
        GraphicsMode::Photoreal => shader_file!("fs_photoreal.wgsl"),
    }
}

/// A creature drawn in batches of 32 bytes per instance.
#[derive(Copy, Clone, Debug)]
pub struct Creature {
    pub label: &'static str,
    /// Position in `Content::rigs`.
    pub rig: usize,
    /// Detailed mesh for close views.
    pub near: MeshIndex,
    /// Mesh whose levels are used farther away and for shadows. It can be the same one.
    pub far: MeshIndex,
}

/// Position of a creature in `Content::creatures`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CreatureIndex(pub usize);

/// Position of a character in `Content::characters`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CharacterIndex(pub usize);

#[derive(Copy, Clone)]
pub struct Content<'a> {
    pub meshes: &'a [OptimizedMesh],
    pub rigs: &'a [Rig],
    pub creatures: &'a [Creature],
    pub characters: &'a [CharacterFiles],
}
