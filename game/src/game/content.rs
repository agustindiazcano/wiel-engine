//! What the game registers with the engine: animation rigs, creatures and textured characters.

use toaster_engine::characters::CharacterFiles;
use toaster_engine::content::{CharacterIndex, Content, Creature, CreatureIndex, Rig};
use toaster_engine::mesh::OptimizedMesh;
use toaster_engine::types::MeshIndex;
use crate::game::ids::MeshId;

macro_rules! rig {
    ($file:literal) => {
        Rig { file: $file, source: include_str!(concat!("shaders/", $file)) }
    };
}

const BEAST: usize = 0;
const INFECTED: usize = 1;
const XENO: usize = 2;
const RIGS: [Rig; 3] = [rig!("anim_beast.wgsl"), rig!("anim_zombie.wgsl"), rig!("anim_xeno.wgsl")];

/// GPU-animated creatures, in the order of `CREATURES`.
#[repr(usize)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CreatureId {
    Raptor,
    Rex,
    Squid,
    Android,
    Juggernaut,
    Sentinel,
    Walker,
    Infected,
    Xenomorph,
}

impl From<CreatureId> for CreatureIndex {
    fn from(id: CreatureId) -> Self {
        Self(id as usize)
    }
}

const fn creature(label: &'static str, rig: usize, near: MeshId, far: MeshId) -> Creature {
    Creature { label, rig, near: MeshIndex(near as usize), far: MeshIndex(far as usize) }
}

const CREATURES: [Creature; 9] = [
    creature("raptor", BEAST, MeshId::Raptor, MeshId::Raptor),
    creature("rex", BEAST, MeshId::Rex, MeshId::Rex),
    creature("squid", BEAST, MeshId::Squid, MeshId::Squid),
    creature("android", BEAST, MeshId::Android, MeshId::Android),
    creature("juggernaut", BEAST, MeshId::Juggernaut, MeshId::Juggernaut),
    creature("sentinel", BEAST, MeshId::Sentinel, MeshId::Sentinel),
    creature("walker", BEAST, MeshId::Walker, MeshId::Walker),
    creature("infected", INFECTED, MeshId::ZombieUnified, MeshId::ZombieLod),
    creature("xenomorph", XENO, MeshId::XenomorphUnified, MeshId::XenomorphLod),
];

/// Textured characters, in the order of `CHARACTERS`.
#[repr(usize)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CharacterId {
    Officer,
    Marine,
    ScientistM,
    ScientistF,
    Worker,
}

impl From<CharacterId> for CharacterIndex {
    fn from(id: CharacterId) -> Self {
        Self(id as usize)
    }
}

macro_rules! character {
    ($name:literal) => {
        CharacterFiles {
            mesh: include_bytes!(concat!("../../assets/characters/", $name, ".chr")),
            textures: include_bytes!(concat!("../../assets/characters/", $name, ".tex")),
        }
    };
}

const CHARACTERS: [CharacterFiles; 5] =
    [character!("officer"), character!("marine"), character!("scientist_m"), character!("scientist_f"), character!("worker")];

/// `meshes` come from `build_all_meshes`.
pub fn content(meshes: &[OptimizedMesh]) -> Content<'_> {
    Content { meshes, rigs: &RIGS, creatures: &CREATURES, characters: &CHARACTERS }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;
    use toaster_engine::characters::Bone;
    use crate::game::models::soldier::{BOOT, FOREARM, PALM, SHIN, THIGH, UPPER_ARM};

    #[test]
    fn rigs_validate() {
        for rig in &RIGS {
            rig.validate().unwrap_or_else(|e| panic!("{}: {e}", rig.file));
        }
    }

    #[test]
    fn embedded_characters_are_complete() {
        for files in &CHARACTERS {
            files.validate().unwrap();
        }
    }

    /// The bind pose stands on the ground, and its joints match the skeleton that poses it.
    #[test]
    fn bind_pose_matches_the_shared_skeleton() {
        for files in &CHARACTERS {
            let p = files.parse().unwrap();
            let joint = |b: Bone| p.inverse_bind[b as usize].inverse().transform_point3(Vec3::ZERO);
            let hips = Vec3::Y * (THIGH + SHIN + BOOT);
            assert!(joint(Bone::Body).distance(hips) < 1e-4);
            assert!(joint(Bone::UpperArmL).distance(hips + p.frame.shoulder) < 1e-4);
            assert!((joint(Bone::ForearmL).distance(joint(Bone::UpperArmL)) - UPPER_ARM).abs() < 1e-4);
            assert!((joint(Bone::ShinR).distance(joint(Bone::ThighR)) - THIGH).abs() < 1e-4);
            let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
            for v in p.positions() {
                (lo, hi) = (lo.min(v), hi.max(v));
            }
            assert!(lo.y.abs() < 0.03, "soles at {}", lo.y);
            // Closed hands end a little past the palm contact.
            let palm = p.frame.shoulder.x + UPPER_ARM + FOREARM + PALM;
            assert!(hi.x > palm && hi.x < palm + 0.11 && (hi.x + lo.x).abs() < 0.08, "{lo} {hi}");
        }
    }
}
