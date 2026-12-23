use bytemuck::{Pod, Zeroable};

/// Rendering quality preset switchable live from the Escape menu.
/// `Toaster` is the default ultra-fast bare-metal path; `Photoreal` enables
/// procedural PBR textures, Parallax Occlusion Mapping (POM), GGX lighting, and HDR Bloom.
#[repr(u32)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum GraphicsMode {
    #[default]
    Toaster = 0,
    Photoreal = 1,
}

impl GraphicsMode {
    pub fn toggle(self) -> Self {
        match self {
            Self::Toaster => Self::Photoreal,
            Self::Photoreal => Self::Toaster,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Toaster => "TOASTER (OPTIMAL)",
            Self::Photoreal => "PHOTOREAL (EXPERIMENTAL)",
        }
    }
}

/// Time-of-day atmospheric lighting preset switchable live from the Escape menu.
#[repr(u32)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum TimeOfDay {
    #[default]
    Day = 0,
    Sunset = 1,
    Night = 2,
}

impl TimeOfDay {
    pub fn next(self) -> Self {
        match self {
            Self::Day => Self::Sunset,
            Self::Sunset => Self::Night,
            Self::Night => Self::Day,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Day => Self::Night,
            Self::Sunset => Self::Day,
            Self::Night => Self::Sunset,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Day => "DAY",
            Self::Sunset => "SUNSET",
            Self::Night => "NIGHT",
        }
    }
}

/// Selectable battlefield maps switchable from the Escape menu.
#[repr(u32)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum MapId {
    #[default]
    EarthOutpost = 0,
    AlienHive = 1,
    NeonCity = 2,
    Blackstorm = 3,
    /// LV-2: a refinery with a contaminated warehouse.
    Refinery = 4,
    /// Aircraft carrier at sea: vehicles, no hostiles.
    Carrier = 5,
    /// Jungle with dinosaurs.
    Jungle = 6,
    /// Research station with infected.
    Antarctica = 7,
}

impl MapId {
    /// Cycles through all maps (Escape menu MAP entry).
    pub fn next(self) -> Self {
        match self {
            Self::EarthOutpost => Self::AlienHive,
            Self::AlienHive => Self::NeonCity,
            Self::NeonCity => Self::Blackstorm,
            Self::Blackstorm => Self::Refinery,
            Self::Refinery => Self::Carrier,
            Self::Carrier => Self::Jungle,
            Self::Jungle => Self::Antarctica,
            Self::Antarctica => Self::EarthOutpost,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::EarthOutpost => "EARTH OUTPOST",
            Self::AlienHive => "LV-426 ALIEN HIVE",
            Self::NeonCity => "NEON SQUARE",
            Self::Blackstorm => "BLACKSTORM FRONT",
            Self::Refinery => "LV-2 REFINERY",
            Self::Carrier => "OPEN SEA CARRIER",
            Self::Jungle => "LOST VALLEY",
            Self::Antarctica => "ANTARCTICA",
        }
    }
}

/// Procedural PBR material layer index encoded in `Vertex.color[3]`.
pub const MAT_TERRAIN: u8 = 0;
pub const MAT_STONE: u8 = 1;
pub const MAT_WOOD: u8 = 2;
pub const MAT_CLOTH: u8 = 3;
/// Fine-grained polymer / rubber / glass.
pub const MAT_PLAIN: u8 = 4;
/// Painted sheet metal: chipped edges, streaks, grime.
pub const MAT_PAINT: u8 = 5;
pub const MAT_CONCRETE: u8 = 6;
pub const MAT_FOLIAGE: u8 = 7;
/// Biomechanical hive resin.
pub const MAT_RESIN: u8 = 8;
pub const MAT_SKIN: u8 = 9;
pub const MAT_GUNMETAL: u8 = 10;
pub const MAT_BARK: u8 = 11;
/// Volcanic basalt.
pub const MAT_ROCK: u8 = 12;
/// Camouflage ripstop.
pub const MAT_CAMO: u8 = 13;
/// Wet xenomorph exoskeleton.
pub const MAT_CHITIN: u8 = 14;
/// Fine uniform twill: one thread per millimeter.
pub const MAT_TWILL: u8 = 15;
/// Weapon polymer: fine molded grain with handling sheen.
pub const MAT_MOLDED: u8 = 16;
/// Black anodized metal: matte micro-blast finish.
pub const MAT_ANODIZED: u8 = 17;
/// Wind waves: only the water samples it.
pub const MAT_RIPPLE: u8 = 18;
/// Texture array layers (material id == layer index). Keep in sync with `common.wgsl`.
pub const MAT_COUNT: usize = 19;
/// Self-lit surface (neon, lit windows, lamp heads, machine eyes): takes the emissive path and
/// blooms in PHOTOREAL. It has no texture layer.
pub const MAT_GLOW: u8 = MAT_COUNT as u8;
/// Animated water, drawn with blending after everything opaque.
pub const MAT_WATER: u8 = MAT_GLOW + 1;
/// Sandy bottom of the clear sea.
pub const MAT_SEABED: u8 = MAT_WATER + 1;

/// Maximum dynamic point lights (sirens, neon spill) uploaded per frame.
pub const MAX_POINT_LIGHTS: usize = 12;

/// Vertex format for all 3D static and instanced meshes.
/// Compact 20 bytes per vertex for cache-friendly toaster performance.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3], // 12 bytes -> @location(0) Float32x3
    pub normal: [i8; 4],    // 4 bytes  -> @location(1) Snorm8x4 (xyz = normal, w = part_id)
    pub color: [u8; 4],     // 4 bytes  -> @location(2) Unorm8x4 (rgb = linear color, a = material_id / 255)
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
        Self::pack_full(pos, normal, color, 0, MAT_STONE)
    }

    #[inline]
    pub fn pack_with_part(pos: [f32; 3], normal: [f32; 3], color: [f32; 3], part_id: i8) -> Self {
        Self::pack_full(pos, normal, color, part_id, MAT_CLOTH)
    }

    #[inline]
    pub fn pack_full(
        pos: [f32; 3],
        normal: [f32; 3],
        color: [f32; 3],
        part_id: i8,
        material_id: u8,
    ) -> Self {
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
                material_id,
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

/// Per-instance GPU data: the first three rows of the affine model matrix and an RGBA tint.
/// The tint is half float because emissive alpha exceeds 1. 56 bytes per instance.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct InstanceRaw {
    rows: [[f32; 4]; 3],
    color: [u16; 4],
}

const _: () = assert!(std::mem::size_of::<InstanceRaw>() == 56);

impl InstanceRaw {
    pub const ATTRIBS: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
        3 => Float32x4,
        4 => Float32x4,
        5 => Float32x4,
        6 => Float16x4,
    ];

    /// `model` must be affine: its last row is dropped.
    #[inline]
    pub fn new(model: glam::Mat4, color: [f32; 4]) -> Self {
        Self {
            rows: [model.row(0).to_array(), model.row(1).to_array(), model.row(2).to_array()],
            color: color.map(f32_to_f16),
        }
    }

    /// The same placement with another tint.
    #[inline]
    pub fn with_color(mut self, color: [f32; 4]) -> Self {
        self.color = color.map(f32_to_f16);
        self
    }

    #[inline]
    pub fn translation(&self) -> glam::Vec3 {
        glam::Vec3::new(self.rows[0][3], self.rows[1][3], self.rows[2][3])
    }

    /// Largest axis scale (column length) of the model matrix.
    #[inline]
    pub fn max_scale(&self) -> f32 {
        let [a, b, c] = self.rows.map(|r| glam::Vec3::new(r[0] * r[0], r[1] * r[1], r[2] * r[2]));
        (a + b + c).max_element().sqrt()
    }

    /// Scales the local Y axis (the second column of the model matrix).
    #[inline]
    pub fn scale_local_y(&mut self, k: f32) {
        for row in &mut self.rows {
            row[1] *= k;
        }
    }

    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<InstanceRaw>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &Self::ATTRIBS,
        }
    }
}

/// IEEE binary32 to binary16, round to nearest even.
#[inline]
fn f32_to_f16(v: f32) -> u16 {
    let bits = v.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let abs = bits & 0x7fff_ffff;
    let half = if abs > 0x7f80_0000 {
        0x7e00 // NaN
    } else if abs >= 0x4780_0000 {
        0x7c00 // overflow to infinity
    } else if abs < 0x3880_0000 {
        // Below 2^-14: subnormal, in units of 2^-24.
        (f32::from_bits(abs) * 16_777_216.0).round_ties_even() as u16
    } else {
        // Rebias the exponent (127 -> 15) and round the 13 dropped mantissa bits.
        ((abs - 0x3800_0000 + 0x0fff + ((abs >> 13) & 1)) >> 13) as u16
    };
    sign | half
}

/// Compact 32-byte GPU-animated zombie instance (vs 6 * 80 = 480 bytes previously — 15x reduction).
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct ZombieInstanceRaw {
    pub pos_scale: [f32; 4],   // @location(3) Float32x4: xyz = world base pos, w = uniform scale
    pub anim_params: [f32; 3], // @location(4) Float32x3: x = yaw (rad), y = walk_phase (rad), z = death_t (0..1)
    pub color: [u8; 4],        // @location(5) Unorm8x4: rgb = linear tint, a = hit_flash (0..255 -> 0..1)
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

/// Camera, atmosphere, time-of-day, and dynamic tactical lighting uniform sent once per frame.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct SceneUniform {
    pub view_proj: [[f32; 4]; 4],
    pub light_view_proj: [[f32; 4]; 4],
    pub camera_pos: [f32; 4],     // xyz = camera world pos, w = elapsed time
    pub sun_dir: [f32; 4],        // xyz = normalized direction TO sun/moon, w = ambient strength
    pub sun_color: [f32; 4],      // rgb = sun/moon color, w = fog start
    pub fog_color: [f32; 4],      // rgb = fog color, w = fog end
    pub sky_color: [f32; 4],      // rgb = sky hemisphere ambient, w = graphics_mode (0.0 Toaster, 1.0 Photoreal)
    pub ground_color: [f32; 4],   // rgb = ground bounce ambient, w = time_of_day (0 Day, 1 Sunset, 2 Night)
    pub flash_pos: [f32; 4],      // xyz = player flashlight / muzzle world pos, w = muzzle flash intensity (0..1)
    pub flash_dir: [f32; 4],      // xyz = player aim dir normalized, w = flashlight strength (0..1)
    pub inv_view_proj: [[f32; 4]; 4], // sky ray reconstruction
    pub map_params: [f32; 4],     // x = 1 on LV-426, y = BLACKSTORM sky (0 clear, 1 scorched), z = in space, w = angular radius of the planet
    pub light_count: [f32; 4],    // x = active point lights, yzw = reserved
    /// Per light: [pos.xyz, radius] then [color.rgb, intensity].
    pub point_lights: [[f32; 4]; MAX_POINT_LIGHTS * 2],
}

/// Lightweight 2D HUD vertex (screen NDC -1..1, linear RGBA color). 12 bytes.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct HudVertex {
    pub pos: [f32; 2],
    pub color: [u8; 4],
}

const _: () = assert!(std::mem::size_of::<HudVertex>() == 12);

impl HudVertex {
    pub const ATTRIBS: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![
        0 => Float32x2,
        1 => Unorm8x4,
    ];

    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<HudVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRIBS,
        }
    }
}

/// Position of a mesh in the list given to `Renderer::new`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct MeshIndex(pub usize);

impl From<MeshId> for MeshIndex {
    fn from(id: MeshId) -> Self {
        Self(id as usize)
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
    HumanoidUpperArm = 9,
    WeaponRifle = 10,
    Tracer = 11,
    Particle = 12,
    ZombieUnified = 13,
    Dropship = 14,
    AlienHiveSpire = 15,
    AlienEgg = 16,
    XenomorphUnified = 17,
    TerrainAlien = 18,
    WeaponPistol = 19,
    WeaponSmg = 20,
    WeaponFlamer = 21,
    WeaponM249 = 22,
    HumanoidForearm = 23,
    HumanoidThigh = 24,
    HumanoidFace = 25,
    HumanoidShin = 26,
    ZombieLod = 27,
    XenomorphLod = 28,
    TreeLod = 29,
    Barrel = 30,
    Truck = 31,
    Watchtower = 32,
    GrassPatch = 33,
    Rock = 34,
    HiveArch = 35,
    BarbedWire = 36,
    ResinWall = 37,
    Rubble = 38,
    DeadTree = 39,
    HouseWall = 40,
    HiveTendrils = 41,
    /// Mirrored forearm with the thumb on the other side (right hand).
    HumanoidForearmR = 42,
    // Police tactical officer: same skeleton as the marine, left and right limbs modeled apart.
    OfficerBody = 43,
    OfficerFace = 44,
    OfficerHelmet = 45,
    OfficerUpperArmL = 46,
    OfficerUpperArmR = 47,
    OfficerForearmL = 48,
    OfficerForearmR = 49,
    OfficerThighL = 50,
    OfficerThighR = 51,
    OfficerShin = 52,
    /// Forearms with an open hand, used by the bind (T) pose.
    OfficerForearmOpenL = 53,
    OfficerForearmOpenR = 54,
    /// The officer's version of the assault rifle.
    WeaponCarbine = 55,
    // NEON SQUARE and BLACKSTORM.
    TerrainCity = 56,
    TowerTall = 57,
    TowerBlock = 58,
    Billboard = 59,
    BillboardTall = 60,
    Sedan = 61,
    Taxi = 62,
    PoliceCar = 63,
    Ambulance = 64,
    StreetLamp = 65,
    TrafficLight = 66,
    CityStairs = 67,
    Barrier = 68,
    TerrainWaste = 69,
    TankWreck = 70,
    Bomber = 71,
    MachineSpire = 72,
    StormCloud = 73,
    Raptor = 74,
    Rex = 75,
    Squid = 76,
    Android = 77,
    Juggernaut = 78,
    Sentinel = 79,
    Walker = 80,
    DroneGun = 81,
    DroneMissile = 82,
    Missile = 83,
    TerrainRefinery = 84,
    HallBase = 85,
    HallTop = 86,
    Container = 87,
    ContainerBurst = 88,
    StorageTank = 89,
    Column = 90,
    PipeRack = 91,
    Flare = 92,
    LandingPad = 93,
    Habitat = 94,
    Dome = 95,
    LabStation = 96,
    Beacon = 97,
    Hangar = 98,
    Mothership = 99,
    ColonyGround = 100,
    // Vehicles that carry soldiers, and the bigger city.
    Helicopter = 101,
    Rotor = 102,
    AssaultBoat = 103,
    TowerGlass = 104,
    Bus = 105,
    FireTruck = 106,
    // Open sea.
    Carrier = 107,
    Islet = 108,
    Jet = 109,
    Sea = 110,
    TerrainJungle = 111,
    RiverWater = 112,
    JungleTree = 113,
    Palm = 114,
    Fern = 115,
    Temple = 116,
    TerrainIce = 117,
    Serac = 118,
    IceModule = 119,
    Radome = 120,
    LittleBird = 121,
    LittleRotor = 122,
    Osprey = 123,
    Nacelle = 124,
    ProRotor = 125,
    Seabed = 126,
    /// Flat ring of radius 1 under selected vehicles.
    SelectRing = 127,
    COUNT = 128,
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
    /// Triangles submitted in the main and shadow passes.
    pub triangles: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Mat4, Quat, Vec3, Vec4};

    #[test]
    fn instance_keeps_the_affine_transform() {
        let model = Mat4::from_scale_rotation_translation(
            Vec3::new(2.0, 0.5, -1.5),
            Quat::from_rotation_y(0.7) * Quat::from_rotation_x(0.3),
            Vec3::new(4.0, -2.0, 9.0),
        );
        let mut inst = InstanceRaw::new(model, [1.0; 4]);
        let p = Vec4::new(0.3, 1.2, -0.8, 1.0);
        let world = Vec3::from(inst.rows.map(|r| Vec4::from(r).dot(p)));
        assert!(world.abs_diff_eq((model * p).truncate(), 1e-5));
        assert_eq!(inst.translation(), Vec3::new(4.0, -2.0, 9.0));

        inst.scale_local_y(0.25);
        let shrunk = model * Mat4::from_scale(Vec3::new(1.0, 0.25, 1.0));
        let world = Vec3::from(inst.rows.map(|r| Vec4::from(r).dot(p)));
        assert!(world.abs_diff_eq((shrunk * p).truncate(), 1e-5));
    }

    #[test]
    fn half_floats() {
        assert_eq!(f32_to_f16(0.0), 0x0000);
        assert_eq!(f32_to_f16(1.0), 0x3c00);
        assert_eq!(f32_to_f16(0.5), 0x3800);
        assert_eq!(f32_to_f16(2.8), 0x419a);
        assert_eq!(f32_to_f16(-2.0), 0xc000);
        assert_eq!(f32_to_f16(1e6), 0x7c00);
        assert_eq!(f32_to_f16(2.0_f32.powi(-24)), 0x0001);
    }
}
