use bytemuck::{Pod, Zeroable};

/// Vertex format for all 3D static and instanced meshes.
/// Compact 20 bytes per vertex for cache-friendly toaster performance.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3], // 12 bytes -> @location(0) Float32x3
    pub normal: [i8; 4],    // 4 bytes  -> @location(1) Snorm8x4 (xyz = normal, w = part_id)
    pub color: [u8; 4],     // 4 bytes  -> @location(2) Unorm8x4 (rgb = linear color, a = 255)
}

const _: () = assert!(std::mem::size_of::<Vertex>() == 20);

impl Vertex {
    pub const ATTRIBS: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Snorm8x4,
        2 => Unorm8x4,
    ];

    #[inline]
    pub fn pack(pos: [f32; 3], normal: [f32; 3], color: [f32; 3]) -> Self {
        Self::pack_with_part(pos, normal, color, 0)
    }

    #[inline]
    pub fn pack_with_part(pos: [f32; 3], normal: [f32; 3], color: [f32; 3], part_id: i8) -> Self {
        let pack_snorm = |v: f32| (v.clamp(-1.0, 1.0) * 127.0).round() as i8;
        let pack_unorm = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        Self {
            position: pos,
            normal: [
                pack_snorm(normal[0]),
                pack_snorm(normal[1]),
                pack_snorm(normal[2]),
                part_id,
            ],
            color: [
                pack_unorm(color[0]),
                pack_unorm(color[1]),
                pack_unorm(color[2]),
                255,
            ],
        }
    }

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

/// Per-instance GPU data for unified GPU-animated zombies.
/// Compact 32 bytes per zombie.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct ZombieInstanceRaw {
    pub pos_scale: [f32; 4],   // @location(3) Float32x4: xyz = world base pos (y = terrain height), w = uniform scale
    pub anim_params: [f32; 3], // @location(4) Float32x3: x = yaw (rad), y = walk_phase (rad), z = death_t (0.0 = alive, 0..1 = collapsing)
    pub color: [u8; 4],        // @location(5) Unorm8x4: rgb = linear zombie tint, a = hit_flash (0..255 -> 0..1)
}

const _: () = assert!(std::mem::size_of::<ZombieInstanceRaw>() == 32);

impl ZombieInstanceRaw {
    pub const ATTRIBS: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![
        3 => Float32x4,
        4 => Float32x3,
        5 => Unorm8x4,
    ];

    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<ZombieInstanceRaw>() as wgpu::BufferAddress,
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
    ZombieUnified = 13,
    COUNT = 14,
}

impl MeshId {
    pub const ALL_COUNT: usize = MeshId::COUNT as usize;
}

/// Raw CPU mesh before upload to GPU.
#[derive(Clone, Debug)]
pub struct MeshData {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u16>,
}

/// Frame render statistics for HUD / window title telemetry.
#[derive(Copy, Clone, Debug, Default)]
pub struct RenderStats {
    pub draw_calls: u32,
    pub total_instances: u32,
    pub culled_instances: u32,
}
