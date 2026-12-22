//! Deterministic, renderer-agnostic simulation shared by every pipeline (Wiel native, Wiel WASM,
//! Three.js). Three.js never solves anything: it only renders the transforms produced here.
pub mod phys;
pub mod rng;
pub mod sea;
pub mod water;

/// Fixed simulation step (60 Hz) used by every scene and every engine.
pub const DT: f32 = 1.0 / 60.0;

pub const MESH_SPHERE: u32 = 0;
pub const MESH_CUBE: u32 = 1;

/// One instanced draw group: `mats` holds 16 f32 (column-major) per instance, `colors` holds 4 f32
/// (rgb + a, where a > 1.0 means HDR emissive, Wiel convention) per instance.
#[derive(Default, Clone)]
pub struct DrawGroup {
    pub mesh: u32,
    pub mats: Vec<f32>,
    pub colors: Vec<f32>,
    /// Instances [0, n_static) never change after construction.
    pub n_static: u32,
}

impl DrawGroup {
    pub fn count(&self) -> usize {
        self.mats.len() / 16
    }
}

#[derive(Default, Clone, Copy, Debug)]
pub struct SimStats {
    pub bodies: u32,
    pub active: u32,
    pub contacts: u32,
}

/// Phase label for the measurement windows of a scene (inclusive start, exclusive end in steps).
#[derive(Clone, Debug)]
pub struct Phase {
    pub name: &'static str,
    pub start: u32,
    pub end: u32,
}

pub trait Scene {
    fn step(&mut self);
    fn groups(&self) -> &[DrawGroup];
    /// Optional dynamic triangle mesh (water surface): interleaved pos3 nrm3 col3 per vertex.
    fn dynamic_vertices(&self) -> Option<&[f32]> {
        None
    }
    /// Optional static triangle mesh (sea floor), same layout as `dynamic_vertices`.
    fn static_vertices(&self) -> Option<&[f32]> {
        None
    }
    fn stats(&self) -> SimStats;
    fn step_index(&self) -> u32;
    fn phases(&self) -> Vec<Phase>;
    /// Total steps of the recorded timeline (warm-up included).
    fn total_steps(&self) -> u32;
}

pub fn make_scene(name: &str, n: u32, seed: u32) -> Option<Box<dyn Scene>> {
    match name {
        "balls" => Some(Box::new(phys::PhysScene::balls(n, seed))),
        "boxes" => Some(Box::new(phys::PhysScene::boxes(seed))),
        "ragdolls" => Some(Box::new(phys::PhysScene::ragdolls(n, seed))),
        "water" => Some(Box::new(water::WaterScene::new(n.max(32), seed))),
        "sea" => Some(Box::new(sea::SeaScene::new(n, seed))),
        "ref" => Some(Box::new(crate::scenes::RefScene::new(n, seed))),
        "game" => Some(Box::new(crate::scenes::GameScene::new(if n == 0 { 60 } else { n }, seed))),
        _ => None,
    }
}

/// Column-major model matrix from translation, quaternion (x,y,z,w) and non-uniform scale.
pub fn compose(t: [f32; 3], q: [f32; 4], s: [f32; 3]) -> [f32; 16] {
    let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
    let (x2, y2, z2) = (x + x, y + y, z + z);
    let (xx, xy, xz) = (x * x2, x * y2, x * z2);
    let (yy, yz, zz) = (y * y2, y * z2, z * z2);
    let (wx, wy, wz) = (w * x2, w * y2, w * z2);
    [
        (1.0 - (yy + zz)) * s[0], (xy + wz) * s[0], (xz - wy) * s[0], 0.0,
        (xy - wz) * s[1], (1.0 - (xx + zz)) * s[1], (yz + wx) * s[1], 0.0,
        (xz + wy) * s[2], (yz - wx) * s[2], (1.0 - (xx + yy)) * s[2], 0.0,
        t[0], t[1], t[2], 1.0,
    ]
}
