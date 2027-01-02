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
/// Biomechanical resin.
pub const MAT_RESIN: u8 = 8;
pub const MAT_SKIN: u8 = 9;
pub const MAT_GUNMETAL: u8 = 10;
pub const MAT_BARK: u8 = 11;
/// Volcanic basalt.
pub const MAT_ROCK: u8 = 12;
/// Camouflage ripstop.
pub const MAT_CAMO: u8 = 13;
/// Wet insect-like exoskeleton.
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
/// Opt-in opaque dielectric ceramic glaze; no texture layer. ID 22 is
/// reserved for the shader-only room material, so this vertex ID is 23.
pub const MAT_GLAZED_CERAMIC: u8 = 23;
/// Pane to look through: windows of vehicles and houses. A mesh of it is only glass and has the
/// trait `water`, so it is blended over everything opaque. Its color tints what is behind, and
/// both sides are drawn if the mesh has both.
pub const MAT_GLASS: u8 = 24;
/// Snow shaped by the wind. Without `Quality::snow_ice` it is `MAT_PLAIN`.
pub const MAT_SNOW: u8 = 25;
/// Clear ice with cracks and bubbles inside. Where its color is as light as snow and it looks up,
/// snow covers it, so a mesh can go from one to the other without a border. Without
/// `Quality::snow_ice` it is `MAT_PLAIN`.
pub const MAT_ICE: u8 = 26;
/// Wind-sculpted sand with POM ripples and self-shadowing (texture layer `SAND_LAYER`).
pub const MAT_SAND: u8 = 27;
/// Aggregate asphalt road surface with POM relief and micro-cracks (texture layer `ASPHALT_LAYER`).
pub const MAT_ASPHALT: u8 = 28;
/// Glossy marble/ceramic interior floor with grout grid and clearcoat sheen (`POLISHED_FLOOR_LAYER`).
pub const MAT_POLISHED_FLOOR: u8 = 29;
/// Fine varnished hardwood/parquet interior floor (`WOOD_FINE_LAYER`).
pub const MAT_WOOD_FINE: u8 = 30;
/// First id of the vertices of a ground that goes from one material to another without a border: see
/// `Vertex::ground`.
pub const MAT_GROUND: u8 = 32;
/// Materials that a ground can mix.
pub const GROUND_MATERIALS: [u8; 5] = [MAT_TERRAIN, MAT_CONCRETE, MAT_ROCK, MAT_PLAIN, MAT_RESIN];

/// Maximum dynamic point lights (sirens, neon spill) uploaded per frame.
pub const MAX_POINT_LIGHTS: usize = 12;
/// Maximum analytical shadow capsules (nearby soldiers and vehicles) uploaded per frame.
pub const MAX_CAPSULES: usize = 16;
/// Maximum radial foliage shockwave blasts (explosions) uploaded per frame.
pub const MAX_FOLIAGE_BLASTS: usize = 4;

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

    /// Part id that turns a flat pane of a static mesh into a window with a room behind it, drawn by
    /// the shader without geometry. Rooms are 4 m wide and 3 m high; `x` and `y` are where this
    /// corner of the pane is in its room, from the bottom left as seen from outside, in steps of
    /// 0.5 and 0.25 m. The pane has to be vertical and every corner needs its own value. With
    /// `MAT_GLOW` the light of the room is on and its color is that of the pane.
    pub fn room_part(x: f32, y: f32) -> i8 {
        let column = (x * 2.0).round().clamp(0.0, 8.0) as i8;
        let row = (y * 4.0).round().clamp(0.0, 12.0) as i8;
        -(1 + row * 9 + column)
    }

    /// Vertex of a ground made of `a` with a `share` from 0 to 1 of `b`, both of `GROUND_MATERIALS`. The shader
    /// mixes them pixel by pixel, whatever the other corners of the triangle are made of. `color` is
    /// already the mix of the two colors. Every vertex of such a mesh has to be made here, also where
    /// there is a single material.
    pub fn ground(pos: [f32; 3], normal: [f32; 3], color: [f32; 3], a: u8, b: u8, share: f32) -> Self {
        let slot = |m: u8| GROUND_MATERIALS.iter().position(|&g| g == m).unwrap_or(0) as u8;
        // Negative, because over 0 the wind would bend it.
        let part = -(share.clamp(0.0, 1.0) * 127.0).round() as i8;
        Self::pack_full(pos, normal, color, part, MAT_GROUND + slot(a) * GROUND_MATERIALS.len() as u8 + slot(b))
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
    /// Negative alpha is reserved for one-based water body indices on water meshes.
    pub(crate) fn set_water_index(&mut self, index: usize) {
        self.color[3] = f32_to_f16(-(index as f32));
    }

    pub(crate) fn transform_point(&self, point: glam::Vec3) -> glam::Vec3 {
        let p = point.extend(1.0);
        glam::Vec3::from_array(self.rows.map(|row| glam::Vec4::from_array(row).dot(p)))
    }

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

    /// Red, green and blue of its tint.
    #[inline]
    pub(crate) fn tint(&self) -> [f32; 3] {
        [self.color[0], self.color[1], self.color[2]].map(f16_to_f32)
    }

    #[inline]
    pub(crate) fn yaw(&self) -> f32 {
        self.rows[2][0].atan2(self.rows[0][0])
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

/// IEEE binary16 to binary32, for the finite ones.
#[inline]
fn f16_to_f32(h: u16) -> f32 {
    let (exp, frac) = ((h >> 10) & 31, (h & 1023) as f32 / 1024.0);
    let v = if exp == 0 { frac * 2.0_f32.powi(-14) } else { (1.0 + frac) * 2.0_f32.powi(exp as i32 - 15) };
    if h & 0x8000 != 0 { -v } else { v }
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

/// Per-instance current + previous affine transform for the `Rg16Float` velocity pass (96 bytes).
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct VelocityInstance {
    pub curr_rows: [[f32; 4]; 3],
    pub prev_rows: [[f32; 4]; 3],
}

const _: () = assert!(std::mem::size_of::<VelocityInstance>() == 96);

impl VelocityInstance {
    pub const ATTRIBS: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
        3 => Float32x4,
        4 => Float32x4,
        5 => Float32x4,
        6 => Float32x4,
        7 => Float32x4,
        8 => Float32x4,
    ];

    #[inline]
    pub fn from_instance(curr: InstanceRaw, prev_model: glam::Mat4) -> Self {
        Self {
            curr_rows: curr.rows,
            prev_rows: [
                prev_model.row(0).to_array(),
                prev_model.row(1).to_array(),
                prev_model.row(2).to_array(),
            ],
        }
    }

    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<VelocityInstance>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &Self::ATTRIBS,
        }
    }
}

/// Compact 32-byte GPU-animated creature instance (vs 6 * 80 = 480 bytes previously — 15x reduction).
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct CreatureInstance {
    pub pos_scale: [f32; 4],   // @location(3) Float32x4: xyz = world base pos, w = uniform scale
    pub anim_params: [f32; 3], // @location(4) Float32x3: x = yaw (rad), y = walk_phase (rad), z = death_t (0..1)
    pub color: [u8; 4],        // @location(5) Unorm8x4: rgb = linear tint, a = hit_flash (0..255 -> 0..1)
}

const _: () = assert!(std::mem::size_of::<CreatureInstance>() == 32);

impl CreatureInstance {
    pub const ATTRIBS: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![
        3 => Float32x4,
        4 => Float32x3,
        5 => Unorm8x4,
    ];

    pub const PREV_ATTRIBS: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![
        6 => Float32x4,
        7 => Float32x3,
        8 => Unorm8x4,
    ];

    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<CreatureInstance>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &Self::ATTRIBS,
        }
    }

    pub fn prev_desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<CreatureInstance>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &Self::PREV_ATTRIBS,
        }
    }
}

/// Soft puff of smoke, fire or spray that faces the camera. 32 bytes.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct Sprite {
    pub pos: [f32; 3],
    /// Radius in meters.
    pub size: f32,
    /// Color and opacity.
    pub color: [u8; 4],
    /// Rotation, which also picks the shape of the billows.
    pub turn: f32,
    /// 0 for smoke, 1 for the hottest fire. Negative: a plain glow of that strength.
    pub heat: f32,
    /// 0 whole, 1 dissolved.
    pub erosion: f32,
}

const _: () = assert!(std::mem::size_of::<Sprite>() == 32);

impl Sprite {
    pub const ATTRIBS: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![0 => Float32x4, 1 => Unorm8x4, 2 => Float32x3];

    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Sprite>() as wgpu::BufferAddress,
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
    pub map_params: [f32; 4],     // x = 1 on an alien world, y = storm (0 clear, 1 scorched), z = in space, w = angular radius of the planet
    pub light_count: [f32; 4],    // x = active point lights, y = clear sea, z = view (0 eye, 1 thermal, 2 night vision), w = no wave is higher
    /// Per light: [pos.xyz, radius] then [color.rgb, intensity].
    pub point_lights: [[f32; 4]; MAX_POINT_LIGHTS * 2],
    /// `Sea::pack`.
    pub sea: [[f32; 4]; crate::sea::SEA_VECTORS],
    pub prev_view_proj: [[f32; 4]; 4],
    pub far_light_view_proj: [[f32; 4]; 4],
    /// Settings of the advanced renderer: see `common.wgsl`.
    pub fx: [[f32; 4]; 10],
    /// Analytical soft shadow capsules: `[center.x, center.y, center.z, radius]`.
    pub capsules: [[f32; 4]; MAX_CAPSULES],
    /// Radial foliage shockwave blasts: `[center.x, center.y, center.z, radius]`.
    pub foliage_blasts: [[f32; 4]; MAX_FOLIAGE_BLASTS],
    /// Per-slot shockwave intensity (`0.0` = inactive).
    pub foliage_blast_strength: [f32; MAX_FOLIAGE_BLASTS],
    pub water_extinction: [f32; 4],
    pub water_scatter: [f32; 4],
    pub water_sss: [f32; 4],
    pub water_foam: [f32; 4],
    /// Local water count and highest elevation, reserved ZW.
    pub water_bodies: [f32; 4],
    /// Volumetric cloud parameters: `[coverage, thickness, altitude, type_id]`.
    pub cloud_params: [f32; 4],
    /// Internal cloud lightning flash: `[world_x, world_y, world_z, intensity]`.
    pub cloud_flash: [f32; 4],
    /// Animated 3D mist parameters: `[mist_speed, mist_height, wind_x, wind_z]`.
    pub mist_params: [f32; 4],
    /// Space storm parameters: `[space_storm, 0.0, 0.0, 0.0]`.
    pub space_params: [f32; 4],
}

/// Per-frame atmospheric overrides for volumetric clouds, moving 3D mist, and space storms.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct AtmosphereFx {
    /// Cloud coverage in `0.0..=1.0`.
    pub cloud_coverage: f32,
    /// Cloud vertical thickness multiplier in `0.2..=2.5`.
    pub cloud_thickness: f32,
    /// Cloud base altitude in meters (`620.0` default; lower for `ValleyMist`).
    pub cloud_altitude: f32,
    /// Cloud type: `0 = Cumulus, 1 = Stratus, 2 = Anvil, 3 = Cirrus, 4 = ValleyMist`.
    pub cloud_type: u32,
    /// Internal cloud lightning flash: `[world_x, world_y, world_z, intensity]`.
    pub cloud_flash: [f32; 4],
    /// Space storm mode/intensity for `Sky::Space` (`0.0 = Off, 1.0 = Nebula, 2.0 = IonStorm, 3.0 = SolarFlare`).
    pub space_storm: f32,
    /// Animated 3D mist speed (`0.0` = static, `>0` = wind-driven).
    pub mist_speed: f32,
    /// Ground-hugging mist ceiling height in meters (`0.5..=25.0`).
    pub mist_height: f32,
    /// Horizontal wind vector `[wx, wz]` for mist and cloud advection.
    pub wind: [f32; 2],
}

impl Default for AtmosphereFx {
    fn default() -> Self {
        Self {
            cloud_coverage: 0.5,
            cloud_thickness: 1.0,
            cloud_altitude: 620.0,
            cloud_type: 0,
            cloud_flash: [0.0; 4],
            space_storm: 0.0,
            mist_speed: 0.0,
            mist_height: 8.0,
            wind: [1.0, 0.4],
        }
    }
}

/// Lightweight 2D HUD vertex: screen NDC -1..1, square root of a linear color, place in the HUD atlas. 16 bytes.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct HudVertex {
    pub pos: [f32; 2],
    pub color: [u8; 4],
    pub uv: [u16; 2],
}

const _: () = assert!(std::mem::size_of::<HudVertex>() == 16);

impl HudVertex {
    pub const ATTRIBS: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![
        0 => Float32x2,
        1 => Unorm8x4,
        2 => Unorm16x2,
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
        for v in [0.0, 0.25, 0.7, 1.0, 1.15, -2.0, 60.0, 2.0_f32.powi(-20)] {
            assert!((f16_to_f32(f32_to_f16(v)) - v).abs() <= v.abs() * 0.001, "{v}");
        }
        assert_eq!(f32_to_f16(0.0), 0x0000);
        assert_eq!(f32_to_f16(1.0), 0x3c00);
        assert_eq!(f32_to_f16(0.5), 0x3800);
        assert_eq!(f32_to_f16(2.8), 0x419a);
        assert_eq!(f32_to_f16(-2.0), 0xc000);
        assert_eq!(f32_to_f16(1e6), 0x7c00);
        assert_eq!(f32_to_f16(2.0_f32.powi(-24)), 0x0001);
    }
}
