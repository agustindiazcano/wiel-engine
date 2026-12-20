use bytemuck::{Pod, Zeroable};

/// Vertex format for all 3D static and instanced meshes.
/// Compact 36 bytes per vertex for cache-friendly toaster performance.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
}

impl Vertex {
    pub const ATTRIBS: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32x3,
        2 => Float32x3,
    ];

    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRIBS,
        }
    }
}

/// Per-instance GPU data: 4x4 model matrix + RGBA tint/flash color.
/// 80 bytes per instance.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct InstanceRaw {
    pub model: [[f32; 4]; 4],
    pub color: [f32; 4],
}

impl InstanceRaw {
    pub const ATTRIBS: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
        3 => Float32x4,
        4 => Float32x4,
        5 => Float32x4,
        6 => Float32x4,
        7 => Float32x4,
    ];

    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<InstanceRaw>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &Self::ATTRIBS,
        }
    }
}

/// Camera & scene lighting uniform sent once per frame.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct SceneUniform {
    pub view_proj: [[f32; 4]; 4],
    pub light_view_proj: [[f32; 4]; 4],
    pub camera_pos: [f32; 4],
    pub sun_dir: [f32; 4],      // xyz normalized direction TO sun, w = ambient strength
    pub sun_color: [f32; 4],    // rgb sun color, w = fog start
    pub fog_color: [f32; 4],    // rgb fog color, w = fog end
}

/// Lightweight 2D HUD vertex (screen NDC -1..1, RGBA color).
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct HudVertex {
    pub pos: [f32; 2],
    pub color: [f32; 4],
}

impl HudVertex {
    pub const ATTRIBS: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![
        0 => Float32x2,
        1 => Float32x4,
    ];

    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<HudVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRIBS,
        }
    }
}

/// Built-in procedural mesh identifiers.
#[repr(usize)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum MeshId {
    Terrain = 0,
    Box = 1,
    Cylinder = 2,
    Tree = 3,
    Sandbag = 4,
    Crate = 5,
    RuinWall = 6,
    HumanoidBody = 7,
    HumanoidHead = 8,
    HumanoidLimb = 9,
    WeaponRifle = 10,
    Tracer = 11,
    Particle = 12,
    COUNT = 13,
}

impl MeshId {
    pub const ALL_COUNT: usize = MeshId::COUNT as usize;
}

/// Raw CPU mesh before upload to GPU.
#[derive(Clone, Debug)]
pub struct MeshData {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

/// Frame render statistics for HUD / window title telemetry.
#[derive(Copy, Clone, Debug, Default)]
pub struct RenderStats {
    pub draw_calls: u32,
    pub total_instances: u32,
    pub culled_instances: u32,
}
