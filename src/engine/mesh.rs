mod beasts;
pub mod city;
mod emitters;
mod patrol;

use glam::{Quat, Vec3};

use crate::engine::types::{
    MeshData, MeshId, Vertex, MAT_CLOTH, MAT_GLOW, MAT_PLAIN, MAT_STONE, MAT_TERRAIN, MAT_WOOD,
};

/// Ground profile selected by the active map (read by every `terrain_height` caller).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum GroundProfile {
    Rolling = 0,
    City = 1,
}

static GROUND_PROFILE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn set_ground_profile(p: GroundProfile) {
    GROUND_PROFILE.store(p as u8, std::sync::atomic::Ordering::Relaxed);
}

/// City ground: streets at 0, raised sidewalks / lots and the plaza island at curb height.
#[inline]
fn city_height(x: f32, z: f32) -> f32 {
    let on_block = x.abs() > city::AVE_HALF && z.abs() > city::STREET_HALF;
    let on_plaza = x.abs() < city::PLAZA_HALF_X && z > city::PLAZA_Z.0 && z < city::PLAZA_Z.1;
    if on_block || on_plaza {
        city::CURB_H
    } else {
        0.0
    }
}

/// Deterministic, smooth low-amplitude battlefield terrain height function.
/// Nearly flat (`~0.0`) inside radius 16m around the origin so the central combat
/// area feels crisp and clean, with gentle rolling berms/hills (up to ~1.6m) further out.
pub fn terrain_height(x: f32, z: f32) -> f32 {
    if GROUND_PROFILE.load(std::sync::atomic::Ordering::Relaxed) == GroundProfile::City as u8 {
        return city_height(x, z);
    }
    let r = (x * x + z * z).sqrt();
    // Smoothstep transition from flat central arena (<= 15m) into rolling berms
    let t = ((r - 15.0) / 18.0).clamp(0.0, 1.0);
    let mask = t * t * (3.0 - 2.0 * t);

    let h1 = (x * 0.048).sin() * (z * 0.044).cos();
    let h2 = ((x * 0.095 + 1.3).sin() + (z * 0.088 - 0.7).cos()) * 0.5;
    let h3 = (x * 0.031 - z * 0.037 + 0.5).sin();

    // Gentle outer tactical bowl/ridge
    let edge_t = ((r - 36.0) / 34.0).clamp(0.0, 1.0);
    let bowl = edge_t * edge_t * 0.55;

    let raw = (h1 * 0.48 + h2 * 0.26 + h3 * 0.22 + 0.42) * 0.78 + bowl;
    raw * mask
}

/// Converts approximate sRGB (0..1) palette colors into linear RGB for correct wgpu shading.
#[inline]
fn srgb(r: f32, g: f32, b: f32) -> [f32; 3] {
    [r.powf(2.2), g.powf(2.2), b.powf(2.2)]
}

#[inline]
fn mul_rgb(c: [f32; 3], k: f32) -> [f32; 3] {
    [c[0] * k, c[1] * k, c[2] * k]
}

#[inline]
fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// Small deterministic spatial hash in [0, 1].
#[inline]
fn hash2(x: i32, z: i32) -> f32 {
    let mut n = x.wrapping_mul(374_761_393).wrapping_add(z.wrapping_mul(668_265_263));
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) as u32) as f32 / (u32::MAX as f32)
}

#[derive(Default)]
struct MeshBuilder {
    vertices: Vec<Vertex>,
    indices: Vec<u16>,
    part_id: i8,
    /// When true, new vertices are tagged MAT_GLOW (kept by `tag_material`).
    glow: bool,
}

impl MeshBuilder {
    fn new() -> Self {
        Self::default()
    }

    fn set_part(&mut self, part_id: i8) {
        self.part_id = part_id;
    }

    fn set_glow(&mut self, glow: bool) {
        self.glow = glow;
    }

    fn finish(self) -> MeshData {
        assert!(
            self.vertices.len() <= u16::MAX as usize,
            "Mesh vertex count {} exceeds u16::MAX",
            self.vertices.len()
        );
        MeshData {
            vertices: self.vertices,
            indices: self.indices,
        }
    }

    fn push_vertex(&mut self, pos: Vec3, normal: Vec3, color: [f32; 3]) -> u16 {
        let len = self.vertices.len();
        assert!(
            len <= u16::MAX as usize,
            "Mesh vertex count {} exceeds u16::MAX",
            len
        );
        let idx = len as u16;
        let n = if normal.length_squared() > 1e-8 {
            normal.normalize()
        } else {
            Vec3::Y
        };
        let mut v = Vertex::pack_with_part(pos.to_array(), n.to_array(), color, self.part_id);
        if self.glow {
            v.color[3] = MAT_GLOW;
        }
        self.vertices.push(v);
        idx
    }

    /// Emits a flat-shaded CCW triangle guaranteed to face along `hint_normal`.
    fn tri_flat(&mut self, a: Vec3, b: Vec3, c: Vec3, color: [f32; 3], hint_normal: Vec3) {
        let mut n = (b - a).cross(c - a);
        let (v0, v1, v2) = if n.dot(hint_normal) < 0.0 {
            n = -n;
            (a, c, b)
        } else {
            (a, b, c)
        };
        if n.length_squared() < 1e-10 {
            return;
        }
        let n = n.normalize();
        let i0 = self.push_vertex(v0, n, color);
        let i1 = self.push_vertex(v1, n, color);
        let i2 = self.push_vertex(v2, n, color);
        self.indices.extend_from_slice(&[i0, i1, i2]);
    }

    /// Emits a flat-shaded quad with per-vertex colors, guaranteed CCW along `hint_normal`.
    fn quad_flat_vc(
        &mut self,
        p0: Vec3,
        p1: Vec3,
        p2: Vec3,
        p3: Vec3,
        c0: [f32; 3],
        c1: [f32; 3],
        c2: [f32; 3],
        c3: [f32; 3],
        hint_normal: Vec3,
    ) {
        let mut n = (p1 - p0).cross(p2 - p0);
        if n.length_squared() < 1e-10 {
            n = (p2 - p0).cross(p3 - p0);
        }
        if n.length_squared() < 1e-10 {
            return;
        }
        let flipped = n.dot(hint_normal) < 0.0;
        let n = if flipped { -n } else { n }.normalize();

        let i0 = self.push_vertex(p0, n, c0);
        let i1 = self.push_vertex(p1, n, c1);
        let i2 = self.push_vertex(p2, n, c2);
        let i3 = self.push_vertex(p3, n, c3);
        if flipped {
            self.indices.extend_from_slice(&[i0, i2, i1, i0, i3, i2]);
        } else {
            self.indices.extend_from_slice(&[i0, i1, i2, i0, i2, i3]);
        }
    }

    fn quad_flat(&mut self, p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, color: [f32; 3], hint_normal: Vec3) {
        self.quad_flat_vc(p0, p1, p2, p3, color, color, color, color, hint_normal);
    }

    /// Axis-aligned box with subtle top-bright / bottom-dark vertex shading.
    fn add_box_ao(
        &mut self,
        center: Vec3,
        size: Vec3,
        color: [f32; 3],
        top_mult: f32,
        bot_mult: f32,
    ) {
        self.add_box_transformed(center, size, Quat::IDENTITY, color, top_mult, bot_mult);
    }

    fn add_box(&mut self, center: Vec3, size: Vec3, color: [f32; 3]) {
        self.add_box_ao(center, size, color, 1.06, 0.78);
    }

    fn add_box_transformed(
        &mut self,
        center: Vec3,
        size: Vec3,
        rot: Quat,
        color: [f32; 3],
        top_mult: f32,
        bot_mult: f32,
    ) {
        let h = size * 0.5;
        let tf = |v: Vec3| center + rot * v;

        let p000 = tf(Vec3::new(-h.x, -h.y, -h.z));
        let p100 = tf(Vec3::new(h.x, -h.y, -h.z));
        let p110 = tf(Vec3::new(h.x, h.y, -h.z));
        let p010 = tf(Vec3::new(-h.x, h.y, -h.z));
        let p001 = tf(Vec3::new(-h.x, -h.y, h.z));
        let p101 = tf(Vec3::new(h.x, -h.y, h.z));
        let p111 = tf(Vec3::new(h.x, h.y, h.z));
        let p011 = tf(Vec3::new(-h.x, h.y, h.z));

        let c_top = mul_rgb(color, top_mult);
        let c_bot = mul_rgb(color, bot_mult);
        let c_side_top = mul_rgb(color, (top_mult + 1.0) * 0.5);
        let c_side_bot = mul_rgb(color, (bot_mult + 1.0) * 0.5);

        // +Z front
        self.quad_flat_vc(p001, p101, p111, p011, c_side_bot, c_side_bot, c_side_top, c_side_top, rot * Vec3::Z);
        // -Z back
        self.quad_flat_vc(p100, p000, p010, p110, c_side_bot, c_side_bot, c_side_top, c_side_top, rot * -Vec3::Z);
        // +X right
        self.quad_flat_vc(p101, p100, p110, p111, c_side_bot, c_side_bot, c_side_top, c_side_top, rot * Vec3::X);
        // -X left
        self.quad_flat_vc(p000, p001, p011, p010, c_side_bot, c_side_bot, c_side_top, c_side_top, rot * -Vec3::X);
        // +Y top
        self.quad_flat(p011, p111, p110, p010, c_top, rot * Vec3::Y);
        // -Y bottom
        self.quad_flat(p000, p100, p101, p001, c_bot, rot * -Vec3::Y);
    }

    /// Tapered frustum centered on `(center.x, _, center.z)` spanning `y0..y1`.
    #[allow(clippy::too_many_arguments)]
    fn add_frustum(
        &mut self,
        center_xz: (f32, f32),
        y0: f32,
        y1: f32,
        r0: f32,
        r1: f32,
        sides: usize,
        angle_offset: f32,
        color_bot: [f32; 3],
        color_top: [f32; 3],
        cap_bot: bool,
        cap_top: bool,
    ) {
        let cx = center_xz.0;
        let cz = center_xz.1;
        let step = std::f32::consts::TAU / sides as f32;

        for i in 0..sides {
            let a0 = angle_offset + i as f32 * step;
            let a1 = angle_offset + (i + 1) as f32 * step;
            let (s0, c0) = a0.sin_cos();
            let (s1, c1) = a1.sin_cos();

            let b0 = Vec3::new(cx + c0 * r0, y0, cz + s0 * r0);
            let b1 = Vec3::new(cx + c1 * r0, y0, cz + s1 * r0);
            let t1 = Vec3::new(cx + c1 * r1, y1, cz + s1 * r1);
            let t0 = Vec3::new(cx + c0 * r1, y1, cz + s0 * r1);

            let mid_a = 0.5 * (a0 + a1);
            let radial = Vec3::new(mid_a.cos(), 0.15, mid_a.sin());

            if r1 > 1e-4 {
                self.quad_flat_vc(b0, b1, t1, t0, color_bot, color_bot, color_top, color_top, radial);
            } else {
                let apex = Vec3::new(cx, y1, cz);
                self.tri_flat(b0, b1, apex, lerp_rgb(color_bot, color_top, 0.55), radial);
            }

            if cap_bot && r0 > 1e-4 {
                let bc = Vec3::new(cx, y0, cz);
                self.tri_flat(bc, b1, b0, mul_rgb(color_bot, 0.72), -Vec3::Y);
            }
            if cap_top && r1 > 1e-4 {
                let tc = Vec3::new(cx, y1, cz);
                self.tri_flat(tc, t0, t1, mul_rgb(color_top, 1.05), Vec3::Y);
            }
        }
    }

    /// Frustum connecting arbitrary 3D points `p0` -> `p1` with radii `r0`, `r1`.
    #[allow(clippy::too_many_arguments)]
    fn add_tapered_segment(
        &mut self,
        p0: Vec3,
        p1: Vec3,
        r0: f32,
        r1: f32,
        sides: usize,
        color0: [f32; 3],
        color1: [f32; 3],
        cap0: bool,
        cap1: bool,
    ) {
        let axis = p1 - p0;
        let len = axis.length();
        if len < 1e-5 {
            return;
        }
        let dir = axis / len;
        let ref_up = if dir.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
        let u = ref_up.cross(dir).normalize();
        let v = dir.cross(u).normalize();

        let step = std::f32::consts::TAU / sides as f32;
        for i in 0..sides {
            let a0 = i as f32 * step;
            let a1 = (i + 1) as f32 * step;
            let d0 = u * a0.cos() + v * a0.sin();
            let d1 = u * a1.cos() + v * a1.sin();
            let b0 = p0 + d0 * r0;
            let b1 = p0 + d1 * r0;
            let t1 = p1 + d1 * r1;
            let t0 = p1 + d0 * r1;
            let hint = (d0 + d1).normalize();
            if r1 > 1e-4 {
                self.quad_flat_vc(b0, b1, t1, t0, color0, color0, color1, color1, hint);
            } else {
                self.tri_flat(b0, b1, p1, lerp_rgb(color0, color1, 0.5), hint);
            }
            if cap0 && r0 > 1e-4 {
                self.tri_flat(p0, b1, b0, mul_rgb(color0, 0.8), -dir);
            }
            if cap1 && r1 > 1e-4 {
                self.tri_flat(p1, t0, t1, mul_rgb(color1, 1.05), dir);
            }
        }
    }

    /// Rounded/beveled rectangular prism (great for sandbags, helmets, armor).
    fn add_beveled_bag(&mut self, center: Vec3, size: Vec3, rot: Quat, color: [f32; 3]) {
        // 3 lengthwise cross-sections (left pinched end, plump center, right pinched end)
        // with an 8-point octagonal pillow profile.
        let hx = size.x * 0.5;
        let hy = size.y * 0.5;
        let hz = size.z * 0.5;
        let xs = [-hx, -hx * 0.58, hx * 0.58, hx];
        let scales = [(0.52_f32, 0.58_f32), (1.0, 1.0), (1.0, 1.0), (0.52, 0.58)];
        let shade_x = [0.84_f32, 1.0, 1.0, 0.84];

        let profile: [(f32, f32); 8] = [
            (-0.55, -1.00),
            (0.55, -1.00),
            (1.00, -0.45),
            (1.00, 0.45),
            (0.55, 1.00),
            (-0.55, 1.00),
            (-1.00, 0.45),
            (-1.00, -0.45),
        ];

        let rings: Vec<[Vec3; 8]> = xs
            .iter()
            .zip(scales.iter())
            .map(|(&x, &(sy, sz))| {
                let mut ring = [Vec3::ZERO; 8];
                for (j, &(pz, py)) in profile.iter().enumerate() {
                    let local = Vec3::new(x, py * hy * sy, pz * hz * sz);
                    ring[j] = center + rot * local;
                }
                ring
            })
            .collect();

        for s in 0..rings.len() - 1 {
            for j in 0..8 {
                let jn = (j + 1) % 8;
                let p0 = rings[s][j];
                let p1 = rings[s][jn];
                let p2 = rings[s + 1][jn];
                let p3 = rings[s + 1][j];

                let y_norm0 = profile[j].1 * 0.5 + 0.5;
                let y_norm1 = profile[jn].1 * 0.5 + 0.5;
                let c0 = mul_rgb(color, (0.72 + 0.34 * y_norm0) * shade_x[s]);
                let c1 = mul_rgb(color, (0.72 + 0.34 * y_norm1) * shade_x[s]);
                let c2 = mul_rgb(color, (0.72 + 0.34 * y_norm1) * shade_x[s + 1]);
                let c3 = mul_rgb(color, (0.72 + 0.34 * y_norm0) * shade_x[s + 1]);

                let local_mid = Vec3::new(0.0, 0.5 * (profile[j].1 + profile[jn].1), 0.5 * (profile[j].0 + profile[jn].0));
                self.quad_flat_vc(p0, p1, p2, p3, c0, c1, c2, c3, rot * local_mid);
            }
        }

        // End caps
        let left_c = center + rot * Vec3::new(-hx * 1.03, 0.0, 0.0);
        let right_c = center + rot * Vec3::new(hx * 1.03, 0.0, 0.0);
        let end_col = mul_rgb(color, 0.76);
        for j in 0..8 {
            let jn = (j + 1) % 8;
            self.tri_flat(left_c, rings[0][jn], rings[0][j], end_col, rot * -Vec3::X);
            self.tri_flat(right_c, rings[3][j], rings[3][jn], end_col, rot * Vec3::X);
        }
    }

    /// Tapered low-poly box/limb frustum spanning y0..y1 around x/z center.
    fn add_tapered_box(
        &mut self,
        center_xz: (f32, f32),
        y0: f32,
        y1: f32,
        w0: f32,
        d0: f32,
        w1: f32,
        d1: f32,
        color_bot: [f32; 3],
        color_top: [f32; 3],
    ) {
        let cx = center_xz.0;
        let cz = center_xz.1;
        let b0 = Vec3::new(cx - w0 * 0.5, y0, cz - d0 * 0.5);
        let b1 = Vec3::new(cx + w0 * 0.5, y0, cz - d0 * 0.5);
        let b2 = Vec3::new(cx + w0 * 0.5, y0, cz + d0 * 0.5);
        let b3 = Vec3::new(cx - w0 * 0.5, y0, cz + d0 * 0.5);

        let t0 = Vec3::new(cx - w1 * 0.5, y1, cz - d1 * 0.5);
        let t1 = Vec3::new(cx + w1 * 0.5, y1, cz - d1 * 0.5);
        let t2 = Vec3::new(cx + w1 * 0.5, y1, cz + d1 * 0.5);
        let t3 = Vec3::new(cx - w1 * 0.5, y1, cz + d1 * 0.5);

        self.quad_flat_vc(b3, b2, t2, t3, color_bot, color_bot, color_top, color_top, Vec3::Z);
        self.quad_flat_vc(b1, b0, t0, t1, color_bot, color_bot, color_top, color_top, -Vec3::Z);
        self.quad_flat_vc(b2, b1, t1, t2, color_bot, color_bot, color_top, color_top, Vec3::X);
        self.quad_flat_vc(b0, b3, t3, t0, color_bot, color_bot, color_top, color_top, -Vec3::X);
        self.quad_flat(t3, t2, t1, t0, mul_rgb(color_top, 1.05), Vec3::Y);
        self.quad_flat(b0, b1, b2, b3, mul_rgb(color_bot, 0.78), -Vec3::Y);
    }
}

/// Builds all 18 built-in procedural meshes in exact `MeshId` enum order.
fn tag_material(mut mesh: MeshData, mat_id: u8) -> MeshData {
    for v in &mut mesh.vertices {
        if v.color[3] != MAT_GLOW {
            v.color[3] = mat_id;
        }
    }
    mesh
}

pub fn build_all_meshes() -> Vec<MeshData> {
    let meshes = vec![
        tag_material(build_terrain(), MAT_TERRAIN),       // 0
        tag_material(build_box(), MAT_STONE),             // 1
        tag_material(build_cylinder(), MAT_PLAIN),        // 2 painted metal barrels
        tag_material(build_tree(), MAT_WOOD),             // 3
        tag_material(build_sandbag(), MAT_CLOTH),         // 4 burlap
        tag_material(build_crate(), MAT_PLAIN),            // 5
        tag_material(build_ruin_wall(), MAT_STONE),       // 6
        tag_material(patrol::body(), MAT_PLAIN),   // 7
        tag_material(patrol::helmet(), MAT_PLAIN),   // 8 helmet shell
        tag_material(build_humanoid_limb(), MAT_CLOTH),   // 9
        tag_material(emitters::arc(), MAT_PLAIN),    // 10
        tag_material(build_tracer(), MAT_CLOTH),          // 11
        tag_material(build_particle(), MAT_STONE),        // 12
        tag_material(build_zombie_unified(), MAT_CLOTH),  // 13
        tag_material(build_dropship(), MAT_PLAIN),        // 14 painted hull
        tag_material(build_hive_spire(), MAT_TERRAIN),    // 15 organic resin
        tag_material(build_alien_egg(), MAT_TERRAIN),     // 16 leathery organic
        tag_material(build_xenomorph_unified(), MAT_CLOTH), // 17
        tag_material(build_terrain_alien(), MAT_TERRAIN), // 18
        tag_material(emitters::spark(), MAT_PLAIN),   // 19
        tag_material(emitters::relay(), MAT_PLAIN),      // 20
        tag_material(emitters::flare(), MAT_PLAIN),   // 21
        tag_material(emitters::storm(), MAT_PLAIN),     // 22
        tag_material(build_humanoid_arm(), MAT_CLOTH),    // 23
        tag_material(build_humanoid_leg(), MAT_CLOTH),    // 24
        tag_material(build_humanoid_face(), MAT_PLAIN),   // 25
        tag_material(patrol::mask(), MAT_PLAIN), // 26
        tag_material(city::terrain_city(), MAT_STONE), // 27
        tag_material(city::tower_tall(), MAT_STONE),  // 28
        tag_material(city::tower_block(), MAT_STONE), // 29
        tag_material(city::billboard(), MAT_PLAIN),   // 30
        tag_material(city::billboard_tall(), MAT_PLAIN), // 31
        tag_material(city::sedan_civilian(), MAT_PLAIN), // 32
        tag_material(city::sedan_taxi(), MAT_PLAIN),  // 33
        tag_material(city::sedan_police(), MAT_PLAIN), // 34
        tag_material(city::ambulance(), MAT_PLAIN),   // 35
        tag_material(city::street_lamp(), MAT_PLAIN), // 36
        tag_material(city::traffic_light(), MAT_PLAIN), // 37
        tag_material(city::city_stairs(), MAT_PLAIN), // 38
        tag_material(city::barrier(), MAT_PLAIN),     // 39
        tag_material(city::terrain_waste(), MAT_TERRAIN), // 40
        tag_material(city::tank_wreck(), MAT_PLAIN),  // 41
        tag_material(city::bomber(), MAT_PLAIN),      // 42
        tag_material(city::machine_spire(), MAT_STONE), // 43
        tag_material(city::storm_cloud(), MAT_PLAIN), // 44
        tag_material(beasts::raptor(), MAT_CLOTH),    // 45
        tag_material(beasts::rex(), MAT_CLOTH),       // 46
        tag_material(beasts::squid(), MAT_CLOTH),     // 47
        tag_material(beasts::android(), MAT_PLAIN),   // 48
        tag_material(beasts::juggernaut(), MAT_PLAIN), // 49
        tag_material(beasts::sentinel(), MAT_PLAIN),  // 50
        tag_material(beasts::walker(), MAT_PLAIN),    // 51
    ];
    debug_assert_eq!(meshes.len(), MeshId::ALL_COUNT);
    meshes
}

/// 0: 140m x 140m subdivided tactical battlefield terrain (80x80 quads).
/// Ground palette: (base, dry, path, mud, berm) in linear RGB.
type TerrainPalette = [[f32; 3]; 5];

fn build_terrain() -> MeshData {
    build_terrain_palette([
        srgb(0.22, 0.256, 0.26),
        srgb(0.38, 0.32, 0.26),
        srgb(0.41, 0.34, 0.23),
        srgb(0.26, 0.22, 0.16),
        srgb(0.21, 0.22, 0.23),
    ])
}

/// 18: LV-426 ground - wet volcanic basalt, ash drifts and teal resin seepage.
fn build_terrain_alien() -> MeshData {
    build_terrain_palette([
        srgb(0.25, 0.28, 0.30),
        srgb(0.36, 0.36, 0.36),
        srgb(0.30, 0.29, 0.27),
        srgb(0.12, 0.16, 0.17),
        srgb(0.20, 0.30, 0.30),
    ])
}

fn build_terrain_palette(palette: TerrainPalette) -> MeshData {
    let grid = 80usize;
    let size = 140.0_f32;
    let half = size * 0.5;
    let step = size / grid as f32;
    let eps = 0.6_f32;

    let [grass_olive, grass_dry, dirt_path, mud_dark, moss_berm] = palette;

    let mut vertices = Vec::with_capacity((grid + 1) * (grid + 1));
    let mut indices = Vec::with_capacity(grid * grid * 6);

    for gz in 0..=grid {
        let z = -half + gz as f32 * step;
        for gx in 0..=grid {
            let x = -half + gx as f32 * step;
            let y = terrain_height(x, z);

            // Smooth finite-difference normal
            let hx_p = terrain_height(x + eps, z);
            let hx_m = terrain_height(x - eps, z);
            let hz_p = terrain_height(x, z + eps);
            let hz_m = terrain_height(x, z - eps);
            let normal = Vec3::new(hx_m - hx_p, 2.0 * eps, hz_m - hz_p).normalize();

            // Rich Men-of-War tactical ground coloration
            let patch = (x * 0.085).sin() * (z * 0.075).cos() * 0.5 + 0.5;
            let micro = hash2(gx as i32, gz as i32) * 0.12 - 0.06;

            // Crossed muddy vehicle tracks / dirt roads through central arena
            let track_x = (z + (x * 0.06).sin() * 2.5).abs();
            let track_z = (x - (z * 0.05).sin() * 3.0).abs();
            let road_mask = ((1.0 - (track_x / 5.5).clamp(0.0, 1.0)) * 0.65)
                .max((1.0 - (track_z / 4.2).clamp(0.0, 1.0)) * 0.55);

            // Subtle dual wheel-rut darkening inside main road
            let rut = (1.0 - ((track_x - 1.5).abs() / 0.9).clamp(0.0, 1.0)).clamp(0.0, 1.0);

            // Outer muddy/mossy trenches and berms
            let elev_t = ((y - 0.25) / 1.1).clamp(0.0, 1.0);
            let low_t = ((-y) / 0.25).clamp(0.0, 1.0);

            let mut col = lerp_rgb(grass_olive, grass_dry, (patch * 0.72 + micro).clamp(0.0, 1.0));
            col = lerp_rgb(col, moss_berm, elev_t * 0.55);
            col = lerp_rgb(col, dirt_path, road_mask);
            col = lerp_rgb(col, mud_dark, (rut * 0.55 + low_t * 0.6).clamp(0.0, 0.85));

            // Gentle central dirt wearing around combat core
            let r = (x * x + z * z).sqrt();
            let center_wear = (1.0 - (r / 18.0).clamp(0.0, 1.0)) * 0.22;
            col = lerp_rgb(col, dirt_path, center_wear);

            // Subtle tile micro variation
            col = mul_rgb(col, (1.0 + micro * 0.9).clamp(0.88, 1.12));

            vertices.push(Vertex::pack([x, y, z], normal.to_array(), col));
        }
    }

    assert!(
        vertices.len() <= u16::MAX as usize,
        "Terrain vertex count {} exceeds u16::MAX",
        vertices.len()
    );
    let stride = (grid + 1) as u16;
    for gz in 0..grid as u16 {
        for gx in 0..grid as u16 {
            let i00 = gz * stride + gx;
            let i10 = i00 + 1;
            let i01 = i00 + stride;
            let i11 = i01 + 1;
            // CCW when viewed from +Y: (p00, p01, p11) -> (0,0,1) x (1,0,0) = (0,1,0)
            indices.extend_from_slice(&[i00, i01, i11, i00, i11, i10]);
        }
    }

    MeshData { vertices, indices }
}

/// 1: Unit cube (-0.5..0.5) with crisp per-face normals and subtle top-bright / bottom-dark AO.
fn build_box() -> MeshData {
    let mut b = MeshBuilder::new();
    b.add_box_ao(Vec3::ZERO, Vec3::ONE, [0.96, 0.96, 0.96], 1.04, 0.72);
    b.finish()
}

/// 2: 10-sided unit cylinder (height 1.0, radius 0.5, centered at origin).
fn build_cylinder() -> MeshData {
    let mut b = MeshBuilder::new();
    b.add_frustum(
        (0.0, 0.0),
        -0.5,
        0.5,
        0.5,
        0.5,
        10,
        0.0,
        [0.78, 0.78, 0.78],
        [1.0, 1.0, 1.0],
        true,
        true,
    );
    b.finish()
}

/// 3: Burnt windbreak, reusing the tree collider.
fn build_tree() -> MeshData {
    let mut b = MeshBuilder::new();
    let bark = [0.068, 0.049, 0.041];
    let ash = [0.21, 0.18, 0.15];
    b.add_frustum((0., 0.), 0., 0.48, 0.36, 0.221, 7, 0., bark, ash, true, false);
    b.add_frustum((0., 0.), 0.48, 5.43, 0.221, 0.037, 7, 0., ash, bark, false, true);
    for i in 0..9 {
        let t = i as f32;
        let a = t * 2.4;
        let d = Vec3::new(a.sin(), 0., a.cos());
        let root = Vec3::Y * (1.33 + t * 0.363);
        let bend = root + d * (0.84 - 0.054 * t) + Vec3::Y * 0.34;
        b.add_tapered_segment(root, bend, 0.116 - 0.007 * t, 0.052, 5, bark, ash, false, false);
        b.add_tapered_segment(bend, bend + d * 0.268 + Vec3::Y * 0.54, 0.054, 0.018, 5, ash, bark, false, true);
    }
    b.finish()
}

/// 4: Stacked tactical sandbag barricade (~2.4m wide, ~1.0m tall, ~0.8m deep, origin at y=0).
fn build_sandbag() -> MeshData {
    let mut b = MeshBuilder::new();
    let khaki_a = srgb(0.60, 0.52, 0.36);
    let khaki_b = srgb(0.55, 0.47, 0.32);
    let khaki_c = srgb(0.64, 0.56, 0.40);
    let khaki_dirty = srgb(0.49, 0.42, 0.29);

    // Bottom row (y ~ 0.0..0.52): thick front/back paired bags with slight stagger
    let row0_z = [-0.20_f32, 0.20];
    for (rz_i, &z_off) in row0_z.iter().enumerate() {
        let x_positions = if rz_i == 0 {
            [-0.78_f32, 0.0, 0.78]
        } else {
            [-0.82_f32, -0.02, 0.80]
        };
        for (i, &x) in x_positions.iter().enumerate() {
            let yaw = ((i as f32 + rz_i as f32 * 1.7) * 1.9).sin() * 0.06;
            let pitch = (i as f32 * 2.3).cos() * 0.02;
            let rot = Quat::from_rotation_y(yaw) * Quat::from_rotation_z(pitch);
            let col = if (i + rz_i) % 2 == 0 { khaki_dirty } else { khaki_b };
            b.add_beveled_bag(Vec3::new(x, 0.25, z_off), Vec3::new(0.86, 0.50, 0.44), rot, col);
        }
    }

    // Top row (y ~ 0.46..1.00): staggered across seams for realistic parapet silhouette
    let top_specs: [(f32, f32, f32, f32, [f32; 3]); 5] = [
        (-0.88, 0.73, -0.02, 0.66, khaki_a),
        (-0.28, 0.74, 0.03, 0.64, khaki_c),
        (0.32, 0.73, -0.03, 0.64, khaki_a),
        (0.88, 0.72, 0.02, 0.66, khaki_b),
        (0.0, 0.75, 0.0, 0.52, khaki_c),
    ];
    for (i, &(x, y, z, w, col)) in top_specs.iter().enumerate() {
        let yaw = ((i as f32) * 1.6 - 0.8).sin() * 0.07;
        let roll = ((i as f32) * 2.1).cos() * 0.035;
        let rot = Quat::from_rotation_y(yaw) * Quat::from_rotation_z(roll);
        // Slightly fuller top row slightly narrower in Z for authentic stacked taper
        let depth = if i == 4 { 0.64 } else { 0.62 };
        let height = if i == 4 { 0.49 } else { 0.52 };
        b.add_beveled_bag(Vec3::new(x, y, z), Vec3::new(w, height, depth), rot, col);
    }

    b.finish()
}

/// 5: Quarantine cargo module. Latches face all four approaches.
fn build_crate() -> MeshData {
    let mut b = MeshBuilder::new();
    let metal = [0.102, 0.154, 0.17];
    let rubber = [0.028, 0.037, 0.043];
    let amber = [0.98, 0.349, 0.049];
    b.add_tapered_box((0., 0.), 0.03, 1.18, 1.19, 1.19, 1.24, 1.24, rubber, metal);
    for y in [0.107, 1.073] {
        b.add_box(Vec3::new(0., y, 0.), Vec3::new(1.359, 0.156, 1.359), rubber);
    }
    for i in 0..4 {
        let q = Quat::from_rotation_y(i as f32 * std::f32::consts::FRAC_PI_2);
        let mut panel = |x, y, z, w, h, d, c| b.add_box_transformed(q * Vec3::new(x, y, z), Vec3::new(w, h, d), q, c, 1., 0.82);
        panel(0., 0.583, 0.61, 0.902, 0.68, 0.052, metal);
        panel(0., 0.728, 0.644, 0.69, 0.149, 0.024, amber);
        for x in [-0.514, 0.514] {
            panel(x, 0.591, 0.63, 0.124, 1.18, 0.124, metal);
            panel(x, 0.948, 0.653, 0.134, 0.219, 0.078, amber);
        }
        for y in [0.356, 0.448, 0.54] {
            panel(0., y, 0.642, 0.544, 0.04, 0.021, rubber);
        }
    }
    for x in [-0.51, 0.51] {
        b.add_box(Vec3::new(x, 1.158, 0.), Vec3::new(0.129, 0.08, 1.315), amber);
    }
    b.finish()
}
fn bay(b: &mut MeshBuilder) {
    let graphite = [0.039, 0.065, 0.082];
    b.add_box(Vec3::new(0., 2.603, -5.018), Vec3::new(3.41, 2.34, 0.06), graphite);
    for i in 0..8 {
        let t = i as f32;
        b.add_box(
            Vec3::new(0., 1.57 + t * 0.28, -5.066),
            Vec3::new(3.113, 0.238, 0.068),
            [0.11, 0.16, 0.18],
        );
        b.add_box(
            Vec3::new(0., 0.11 + t * 0.178, -7.46 + t * 0.33),
            Vec3::new(3.25, 0.043, 0.071),
            graphite,
        );
    }
    for x in [-1.62, 1.62] {
        b.add_box(Vec3::new(x, 2.59, -5.16), Vec3::new(0.216, 2.51, 0.29), [0.24, 0.32, 0.36]);
        for y in [1.77, 2.25, 3.35] {
            b.add_box(Vec3::new(x, y, -5.32), Vec3::new(0.159, 0.234, 0.05), [1., 0.26, 0.018]);
        }
    }
    b.add_box(Vec3::new(0., 3.67, -5.157), Vec3::new(2.54, 0.113, 0.1), [0.29, 0.91, 1.]);
}
fn fan(b: &mut MeshBuilder) {
    for i in 0..6 {
        let a = i as f32 * std::f32::consts::TAU / 6.;
        let dir = Vec3::new(a.cos(), 0., a.sin());
        let knee = dir * 1.46 + Vec3::Y * 4.08;
        let tip = dir * 2.05 + Vec3::Y * 5.56;
        b.add_tapered_segment(
            dir * 0.39 + Vec3::Y * 2.48,
            knee,
            0.316,
            0.162,
            6,
            [0.07, 0.178, 0.212],
            [0.122, 0.88, 0.729],
            false,
            false,
        );
        b.add_tapered_segment(knee, tip, 0.162, 0.014, 6, [0.122, 0.88, 0.729], [0.08, 0.129, 0.157], false, true);
    }
}

/// 6: Broken concrete/brick tactical cover wall (~4.0m wide, ~2.4m tall, ~0.6m deep, origin y=0).
fn build_ruin_wall() -> MeshData {
    let mut b = MeshBuilder::new();
    let conc_a = srgb(0.49, 0.47, 0.43);
    let conc_b = srgb(0.42, 0.40, 0.36);
    let conc_dark = srgb(0.32, 0.30, 0.27);
    let brick_a = srgb(0.48, 0.24, 0.17);
    let brick_b = srgb(0.40, 0.20, 0.14);
    let rebar = srgb(0.24, 0.18, 0.14);

    // Jagged broken concrete wall segments spanning x: -2.0..2.0
    let segments: [(f32, f32, f32, f32, [f32; 3]); 7] = [
        (-1.68, 0.64, 2.40, 0.60, conc_a),
        (-1.08, 0.62, 1.98, 0.56, conc_b),
        (-0.48, 0.62, 1.42, 0.58, conc_a),
        (0.12, 0.62, 1.18, 0.54, conc_dark),
        (0.72, 0.62, 1.85, 0.58, conc_b),
        (1.30, 0.58, 1.48, 0.55, conc_a),
        (1.78, 0.44, 0.92, 0.52, conc_dark),
    ];
    for &(x, w, h, d, col) in &segments {
        b.add_box_ao(Vec3::new(x, h * 0.5, 0.0), Vec3::new(w, h, d), col, 1.08, 0.72);
    }

    // Thick base plinth / concrete footing for strong grounding
    b.add_box(Vec3::new(-0.08, 0.14, 0.0), Vec3::new(3.96, 0.28, 0.68), conc_dark);

    // Exposed brick patches peeking through broken plaster on both faces
    let bricks: [(f32, f32, f32, f32, f32, [f32; 3]); 8] = [
        (-1.45, 1.55, 0.27, 0.42, 0.24, brick_a),
        (-1.18, 1.25, -0.26, 0.36, 0.22, brick_b),
        (-0.52, 0.96, 0.27, 0.38, 0.26, brick_b),
        (0.12, 0.78, -0.25, 0.40, 0.24, brick_a),
        (0.74, 1.38, 0.27, 0.40, 0.28, brick_a),
        (0.65, 1.02, -0.27, 0.34, 0.20, brick_b),
        (1.32, 0.98, 0.25, 0.32, 0.24, brick_b),
        (-1.72, 2.02, -0.27, 0.32, 0.22, brick_a),
    ];
    for &(x, y, z, w, h, col) in &bricks {
        b.add_box(Vec3::new(x, y, z), Vec3::new(w, h, 0.12), col);
    }

    // Jagged cap shards crowning the silhouette
    b.add_box_transformed(Vec3::new(-1.55, 2.38, 0.0), Vec3::new(0.36, 0.22, 0.48), Quat::from_rotation_z(-0.18), conc_b, 1.1, 0.8);
    b.add_box_transformed(Vec3::new(-1.02, 2.02, 0.04), Vec3::new(0.42, 0.20, 0.46), Quat::from_rotation_z(0.24), conc_a, 1.1, 0.8);
    b.add_box_transformed(Vec3::new(0.72, 1.90, -0.02), Vec3::new(0.40, 0.22, 0.46), Quat::from_rotation_z(-0.22), conc_a, 1.1, 0.8);

    // Bent rusted rebar sticking out from broken top
    b.add_tapered_segment(Vec3::new(-0.98, 1.96, 0.08), Vec3::new(-0.82, 2.32, 0.12), 0.022, 0.018, 5, rebar, rebar, false, true);
    b.add_tapered_segment(Vec3::new(-0.42, 1.38, -0.05), Vec3::new(-0.28, 1.72, 0.02), 0.022, 0.018, 5, rebar, rebar, false, true);
    b.add_tapered_segment(Vec3::new(0.84, 1.82, 0.0), Vec3::new(1.02, 2.15, -0.05), 0.022, 0.018, 5, rebar, rebar, false, true);

    // Rubble chunks resting at base
    let rubble: [(f32, f32, f32, f32, f32, [f32; 3]); 7] = [
        (-1.45, 0.44, 0.42, 0.22, 0.34, conc_a),
        (-0.35, -0.45, 0.38, 0.20, 0.30, conc_b),
        (0.22, 0.46, 0.46, 0.24, 0.32, brick_b),
        (1.05, 0.42, 0.36, 0.19, 0.28, conc_dark),
        (1.62, -0.44, 0.44, 0.22, 0.34, conc_b),
        (1.94, 0.24, 0.34, 0.18, 0.30, conc_a),
        (-1.90, -0.30, 0.30, 0.17, 0.26, brick_a),
    ];
    for (i, &(x, z, w, h, d, col)) in rubble.iter().enumerate() {
        let rot = Quat::from_rotation_y(i as f32 * 0.9 + 0.3);
        b.add_box_transformed(Vec3::new(x, h * 0.48, z), Vec3::new(w, h, d), rot, col, 1.08, 0.72);
    }

    b.finish()
}

/// 25: Skin head (face, nose, ears, jaw) sitting under the helmet; origin at head center.
fn build_humanoid_face() -> MeshData {
    let mut b = MeshBuilder::new();
    let skin = [1.0, 1.0, 1.0];
    let shade = [0.82, 0.82, 0.82];
    let brow = [0.55, 0.50, 0.48];
    let eye = [0.15, 0.15, 0.15];

    b.add_tapered_box((0.0, 0.0), -0.15, 0.10, 0.19, 0.21, 0.23, 0.25, shade, skin);
    // Jaw
    b.add_tapered_box((0.0, 0.025), -0.17, -0.10, 0.15, 0.17, 0.18, 0.20, shade, skin);
    // Nose
    b.add_tapered_box((0.0, 0.125), -0.04, 0.03, 0.04, 0.05, 0.03, 0.03, shade, skin);
    // Brow + eyes
    b.add_box(Vec3::new(0.0, 0.045, 0.117), Vec3::new(0.18, 0.025, 0.02), brow);
    for sx in [-0.05_f32, 0.05] {
        b.add_box(Vec3::new(sx, 0.015, 0.118), Vec3::new(0.035, 0.018, 0.012), eye);
    }
    // Open field helmet: smoked goggles, jaw guard and headset boom.
    b.add_beveled_bag(Vec3::new(0.0, 0.022, 0.13), Vec3::new(0.289, 0.077, 0.079), Quat::IDENTITY, eye);
    b.add_box(Vec3::new(0.0, 0.029, 0.17), Vec3::new(0.168, 0.018, 0.005), [0.09, 0.48, 0.72]);
    b.add_tapered_segment(Vec3::new(-0.14, -0.03, 0.02), Vec3::new(-0.04, -0.091, 0.14), 0.012, 0.016, 5, eye, eye, false, true);
    b.add_box(Vec3::new(0.0, -0.141, 0.11), Vec3::new(0.16, 0.038, 0.033), brow);
    // Ears
    for sx in [-0.118_f32, 0.118] {
        b.add_box(Vec3::new(sx, -0.01, 0.0), Vec3::new(0.025, 0.06, 0.045), shade);
    }
    b.finish()
}

/// 9: Legacy tapered limb (kept for compatibility; soldiers use meshes 23/24).
fn build_humanoid_limb() -> MeshData {
    let mut b = MeshBuilder::new();
    let top_col = [0.96, 0.96, 0.96];
    let mid_col = [0.86, 0.86, 0.86];
    let low_col = [0.78, 0.78, 0.78];
    let boot_col = [0.62, 0.62, 0.62];
    b.add_tapered_box((0.0, 0.0), -0.06, 0.06, 0.17, 0.17, 0.13, 0.13, mid_col, top_col);
    b.add_tapered_box((0.0, 0.0), -0.34, -0.04, 0.15, 0.15, 0.18, 0.18, mid_col, top_col);
    b.add_tapered_box((0.0, 0.0), -0.56, -0.32, 0.125, 0.125, 0.15, 0.15, low_col, mid_col);
    b.add_tapered_box((0.0, 0.0), -0.65, -0.55, 0.13, 0.16, 0.125, 0.13, boot_col, [0.70, 0.70, 0.70]);
    b.finish()
}

/// 23: Arm (pivot at shoulder y=0, hand at y=-0.65): sleeve, rolled cuff, elbow pad, glove.
fn build_humanoid_arm() -> MeshData {
    let mut b = MeshBuilder::new();
    let sleeve = [0.96, 0.96, 0.96];
    let sleeve_dark = [0.82, 0.82, 0.82];
    let pad = [0.55, 0.55, 0.55];
    let glove = [0.26, 0.26, 0.26];

    b.add_tapered_segment(Vec3::new(0.0, 0.05, 0.0), Vec3::new(0.0, -0.32, 0.0), 0.085, 0.068, 7, sleeve, sleeve_dark, true, false);
    b.add_tapered_segment(Vec3::new(0.0, -0.32, 0.0), Vec3::new(0.0, -0.55, 0.01), 0.066, 0.052, 7, sleeve_dark, sleeve, false, false);
    // Rolled cuff
    b.add_tapered_segment(Vec3::new(0.0, -0.50, 0.01), Vec3::new(0.0, -0.55, 0.01), 0.062, 0.062, 7, sleeve_dark, sleeve_dark, true, true);
    // Elbow pad (behind the elbow, -Z)
    b.add_beveled_bag(Vec3::new(0.0, -0.33, -0.05), Vec3::new(0.10, 0.11, 0.05), Quat::IDENTITY, pad);
    // Velcro patch on the upper sleeve
    b.add_box(Vec3::new(0.08, -0.10, 0.0), Vec3::new(0.012, 0.07, 0.08), pad);
    // Glove + fingers
    b.add_tapered_box((0.0, 0.015), -0.66, -0.55, 0.09, 0.10, 0.085, 0.09, glove, glove);
    b.add_box(Vec3::new(0.0, -0.69, 0.035), Vec3::new(0.08, 0.05, 0.05), glove);
    b.finish()
}

/// 24: Leg (pivot at hip y=0, sole at y=-0.65): cargo trousers, knee pad, laced boot with toe +Z.
fn build_humanoid_leg() -> MeshData {
    let mut b = MeshBuilder::new();
    let cloth = [0.96, 0.96, 0.96];
    let cloth_dark = [0.80, 0.80, 0.80];
    let pad = [0.50, 0.50, 0.50];
    let boot = [0.30, 0.27, 0.24];
    let sole = [0.14, 0.14, 0.14];

    b.add_tapered_segment(Vec3::new(0.0, 0.05, 0.0), Vec3::new(0.0, -0.33, 0.01), 0.10, 0.078, 7, cloth, cloth_dark, true, false);
    b.add_tapered_segment(Vec3::new(0.0, -0.33, 0.01), Vec3::new(0.0, -0.52, 0.0), 0.076, 0.062, 7, cloth_dark, cloth, false, false);
    // Cargo pocket on the outer thigh
    b.add_box(Vec3::new(0.0, -0.18, 0.0), Vec3::new(0.21, 0.13, 0.11), cloth_dark);
    // Knee pad (+Z front)
    b.add_beveled_bag(Vec3::new(0.0, -0.34, 0.07), Vec3::new(0.12, 0.13, 0.05), Quat::IDENTITY, pad);
    // Boot shaft + laces + toe box + sole
    b.add_tapered_box((0.0, 0.0), -0.60, -0.48, 0.13, 0.15, 0.13, 0.14, boot, boot);
    b.add_box(Vec3::new(0.0, -0.53, 0.072), Vec3::new(0.06, 0.09, 0.01), sole);
    b.add_tapered_box((0.0, 0.06), -0.64, -0.57, 0.13, 0.26, 0.12, 0.20, boot, boot);
    b.add_box(Vec3::new(0.0, -0.645, 0.06), Vec3::new(0.135, 0.025, 0.28), sole);
    b.finish()
}

/// 11: Elongated glowing bullet/tracer streak along +Z.
fn build_tracer() -> MeshData {
    let mut b = MeshBuilder::new();
    let tail = [1.0, 0.86, 0.65];
    let mid = [1.0, 0.96, 0.88];
    let nose = [1.0, 1.0, 0.98];

    // Sleek 6-sided double-tapered needle centered on origin, elongated along +Z
    b.add_tapered_segment(Vec3::new(0.0, 0.0, -0.90), Vec3::new(0.0, 0.0, 0.35), 0.008, 0.046, 6, tail, mid, false, false);
    b.add_tapered_segment(Vec3::new(0.0, 0.0, 0.35), Vec3::new(0.0, 0.0, 0.90), 0.046, 0.0, 6, mid, nose, false, false);

    b.finish()
}

/// 12: Small low-poly octahedron/diamond for sparks, blood, muzzle flash, debris.
fn build_particle() -> MeshData {
    let mut b = MeshBuilder::new();
    let r = 0.5_f32;
    let top = Vec3::new(0.0, r, 0.0);
    let bot = Vec3::new(0.0, -r, 0.0);
    let eq = [
        Vec3::new(r, 0.0, 0.0),
        Vec3::new(0.0, 0.0, -r),
        Vec3::new(-r, 0.0, 0.0),
        Vec3::new(0.0, 0.0, r),
    ];

    let c_top = [1.0, 1.0, 1.0];
    let c_bot = [0.84, 0.84, 0.84];
    for i in 0..4 {
        let j = (i + 1) % 4;
        let hint_up = (eq[i] + eq[j] + top).normalize();
        let hint_dn = (eq[i] + eq[j] + bot).normalize();
        b.tri_flat(eq[i], eq[j], top, c_top, hint_up);
        b.tri_flat(eq[j], eq[i], bot, c_bot, hint_dn);
    }

    b.finish()
}

/// 13: Unified low-poly zombie mesh standing with feet at y=0.0 facing +Z.
/// Vertices carry anatomical `part_id` in `normal.w` for single-draw GPU animation:
///   0 = Torso, 1 = Head, 2 = Left Arm, 3 = Right Arm, 4 = Left Leg, 5 = Right Leg.
/// Neutral-bright vertex colors allow `ZombieInstanceRaw.color` to tint variants cleanly.
fn build_zombie_unified() -> MeshData {
    let mut b = MeshBuilder::new();

    let skin_hi = [0.98, 0.98, 0.98];
    let skin_mid = [0.88, 0.88, 0.88];
    let cloth_hi = [0.84, 0.84, 0.84];
    let cloth_mid = [0.74, 0.74, 0.74];
    let cloth_dark = [0.60, 0.60, 0.60];
    let rib_col = [0.96, 0.94, 0.92];
    let boot_col = [0.54, 0.54, 0.54];

    // Part 0: Torso (centered ~y=1.02, height ~0.68, width ~0.52, depth ~0.30)
    b.set_part(0);
    // Infection breaches the left shoulder of a torn pressure suit.
    let rot = [0.31, 0.024, 0.015];
    let bone = [1., 0.77, 0.44];
    let suit = [0.17, 0.235, 0.29];
    b.add_tapered_box((0., 0.), 0.68, 1.33, 0.36, 0.23, 0.52, 0.315, suit, cloth_mid);
    b.add_beveled_bag(
        Vec3::new(0., 1.302, -0.015),
        Vec3::new(0.716, 0.218, 0.354),
        Quat::from_rotation_z(0.125),
        suit,
    );
    b.add_box(Vec3::new(0., 0.75, 0.), Vec3::new(0.422, 0.104, 0.272), [0.074; 3]);
    for side in [-1., 1.] {
        b.add_tapered_box(
            (side * 0.171, 0.145),
            0.816,
            1.298,
            0.09,
            0.058,
            0.14,
            0.089,
            cloth_dark,
            suit,
        );
        for n in 0..3 {
            let y = 1.03 + n as f32 * 0.085;
            b.add_tapered_segment(
                Vec3::new(side * 0.154, y + 0.06, 0.158),
                Vec3::new(side * 0.022, y, 0.207),
                0.024,
                0.011,
                5,
                bone,
                rib_col,
                false,
                true,
            );
        }
    }
    b.add_tapered_segment(
        Vec3::new(0., 0.81, 0.127),
        Vec3::new(0., 1.29, 0.148),
        0.043,
        0.09,
        7,
        rot,
        [0.095, 0.009, 0.011],
        true,
        true,
    );
    for (x, h) in [(-0.28, 1.53), (-0.22, 1.44), (-0.18, 1.59), (-0.08, 1.48)] {
        b.add_tapered_segment(
            Vec3::new(x, 1.29, 0.),
            Vec3::new(x * 1.36, h, -0.064),
            0.079,
            0.015,
            5,
            rot,
            [1., 0.31, 0.031],
            false,
            true,
        );
    }
    b.set_part(1);
    b.add_frustum((0., 0.041), 1.29, 1.49, 0.117, 0.082, 7, 0., rot, skin_mid, false, false);
    b.add_frustum(
        (0., 0.066),
        1.412,
        1.598,
        0.106,
        0.164,
        10,
        0.,
        skin_mid,
        skin_hi,
        true,
        false,
    );
    b.add_frustum(
        (0., 0.066),
        1.598,
        1.713,
        0.164,
        0.083,
        10,
        0.,
        skin_hi,
        [0.52, 0.39, 0.32],
        false,
        true,
    );
    for s in [-1., 1.] {
        b.add_beveled_bag(
            Vec3::new(s * 0.067, 1.563, 0.199),
            Vec3::new(0.136, 0.075, 0.064),
            Quat::from_rotation_z(s * 0.225),
            [0.023; 3],
        );
        b.add_box(
            Vec3::new(s * 0.069, 1.563, 0.235),
            Vec3::new(0.029, 0.028, 0.011),
            [1., 0.61, 0.055],
        );
    }
    b.add_tapered_box(
        (0., 0.178),
        1.372,
        1.501,
        0.105,
        0.092,
        0.163,
        0.083,
        rot,
        [0.031, 0.004, 0.003],
    );
    b.add_beveled_bag(
        Vec3::new(0.017, 1.374, 0.194),
        Vec3::new(0.154, 0.059, 0.09),
        Quat::from_rotation_z(0.199),
        skin_mid,
    );
    for x in [-0.046, -0.015, 0.019, 0.054] {
        b.add_tapered_segment(
            Vec3::new(x, 1.51, 0.223),
            Vec3::new(x, 1.477, 0.226),
            0.016,
            0.008,
            4,
            bone,
            bone,
            false,
            true,
        );
    }
    // Part 2: Left Arm (shoulder pivot at (-0.34, 1.28, 0.0), extends down ~0.62 to y=0.66)
    // Part 3: Right Arm (shoulder pivot at (0.34, 1.28, 0.0), extends down ~0.62 to y=0.66)
    for (part_id, sx) in [(2_i8, -0.34_f32), (3_i8, 0.34_f32)] {
        b.set_part(part_id);
        // Shoulder joint cap above pivot
        b.add_tapered_box((sx, 0.0), 1.22, 1.35, 0.16, 0.16, 0.12, 0.12, cloth_mid, cloth_hi);
        // Upper arm (y: 0.96..1.24)
        b.add_tapered_box((sx, 0.0), 0.96, 1.24, 0.135, 0.135, 0.16, 0.16, cloth_mid, cloth_hi);
        // Forearm (y: 0.74..0.98)
        b.add_tapered_box((sx, 0.01), 0.74, 0.98, 0.11, 0.11, 0.13, 0.13, skin_mid, cloth_mid);
        for x in [-0.043, 0.0, 0.043] {
            b.add_tapered_segment(
                Vec3::new(sx + x, 0.67, 0.04),
                Vec3::new(sx + x * 1.24, 0.557, 0.083),
                0.023,
                0.008,
                4,
                rot,
                bone,
                false,
                true,
            );
        }
        // Hand / claw (y: 0.65..0.76)
        b.add_tapered_box((sx, 0.02), 0.65, 0.76, 0.115, 0.135, 0.105, 0.11, boot_col, skin_mid);
    }

    // Part 4: Left Leg (hip pivot at (-0.15, 0.68, 0.0), extends down to y=0.0)
    // Part 5: Right Leg (hip pivot at (0.15, 0.68, 0.0), extends down to y=0.0)
    for (part_id, sx) in [(4_i8, -0.15_f32), (5_i8, 0.15_f32)] {
        b.set_part(part_id);
        // Hip joint cap above pivot
        b.add_tapered_box((sx, 0.0), 0.60, 0.73, 0.18, 0.18, 0.14, 0.14, cloth_mid, cloth_dark);
        // Thigh (y: 0.34..0.63)
        b.add_tapered_box((sx, 0.0), 0.34, 0.63, 0.15, 0.155, 0.18, 0.185, cloth_dark, cloth_mid);
        // Shin (y: 0.10..0.36)
        b.add_tapered_box((sx, 0.0), 0.10, 0.36, 0.125, 0.13, 0.15, 0.155, cloth_dark, cloth_mid);
        // Flat grounded boot/foot resting at y=0.0
        b.add_tapered_box((sx, 0.03), 0.0, 0.11, 0.14, 0.22, 0.125, 0.14, boot_col, cloth_dark);
    }

    b.finish()
}

/// 14: Armored VTOL dropship (~15m long, nose toward +Z, landing gear resting at y=0).
/// Rear loading ramp opens at -Z. Neutral grey palette so instance tint drives the livery.
fn build_dropship() -> MeshData {
    let mut b = MeshBuilder::new();
    let hull = [0.155, 0.203, 0.218];
    let hull_dark = [0.078, 0.104, 0.109];
    let hull_hi = [0.282, 0.319, 0.337];
    let glass = [0.10, 0.16, 0.20];
    let engine = [0.30, 0.31, 0.32];
    let glow = [1.0, 0.62, 0.25];
    let stripe = [0.82, 0.62, 0.18];

    // Main fuselage (cargo bay) y: 1.4..4.0
    b.add_box(Vec3::new(0.0, 2.7, -0.5), Vec3::new(4.0, 2.6, 9.0), hull);
    // Armored roof spine
    b.add_tapered_box((0.0, -0.5), 4.0, 4.6, 3.4, 8.4, 1.6, 7.2, hull_hi, hull);
    // Lower belly keel
    b.add_tapered_box((0.0, -0.3), 1.05, 1.45, 2.6, 7.6, 3.8, 8.6, hull_dark, hull_dark);
    // Hazard stripes along flanks
    for sx in [-2.02_f32, 2.02] {
        b.add_box(Vec3::new(sx, 3.35, -0.5), Vec3::new(0.06, 0.22, 8.4), stripe);
    }

    // Wedge nose + cockpit (+Z)
    let n0 = 4.0;
    let n1 = 7.6;
    b.quad_flat(
        Vec3::new(-2.0, 4.0, n0),
        Vec3::new(2.0, 4.0, n0),
        Vec3::new(0.7, 2.9, n1),
        Vec3::new(-0.7, 2.9, n1),
        glass,
        Vec3::new(0.0, 0.8, 0.6),
    );
    b.quad_flat(
        Vec3::new(-2.0, 1.4, n0),
        Vec3::new(2.0, 1.4, n0),
        Vec3::new(0.7, 2.1, n1),
        Vec3::new(-0.7, 2.1, n1),
        hull_dark,
        Vec3::new(0.0, -0.8, 0.6),
    );
    for sx in [-1.0_f32, 1.0] {
        b.quad_flat(
            Vec3::new(2.0 * sx, 1.4, n0),
            Vec3::new(2.0 * sx, 4.0, n0),
            Vec3::new(0.7 * sx, 2.9, n1),
            Vec3::new(0.7 * sx, 2.1, n1),
            hull,
            Vec3::new(sx, 0.0, 0.5),
        );
    }
    b.quad_flat(
        Vec3::new(-0.7, 2.1, n1),
        Vec3::new(0.7, 2.1, n1),
        Vec3::new(0.7, 2.9, n1),
        Vec3::new(-0.7, 2.9, n1),
        hull_hi,
        Vec3::Z,
    );
    // Chin gun turret
    b.add_box(Vec3::new(0.0, 1.35, 6.3), Vec3::new(0.7, 0.5, 0.7), hull_dark);
    b.add_tapered_segment(
        Vec3::new(0.0, 1.3, 6.5),
        Vec3::new(0.0, 1.25, 8.4),
        0.09,
        0.07,
        6,
        hull_dark,
        hull_dark,
        false,
        true,
    );

    // Stub wings + twin VTOL engine nacelles
    for sx in [-1.0_f32, 1.0] {
        b.add_tapered_box((sx * 3.3, -0.6), 3.0, 3.35, 2.6, 2.8, 2.6, 2.2, hull_dark, hull);
        let c = Vec3::new(sx * 5.1, 3.0, -0.6);
        b.add_tapered_segment(
            c + Vec3::new(0.0, 0.0, 2.6),
            c + Vec3::new(0.0, 0.0, -2.8),
            0.95,
            0.80,
            10,
            engine,
            hull_dark,
            true,
            false,
        );
        // Exhaust ring (bright vertex color; HDR glow comes from emissive particles)
        b.add_tapered_segment(
            c + Vec3::new(0.0, 0.0, -2.8),
            c + Vec3::new(0.0, 0.0, -3.0),
            0.66,
            0.55,
            10,
            glow,
            glow,
            false,
            true,
        );
        // Downward VTOL thrust ports
        b.add_frustum((c.x, c.z + 0.6), 1.85, 2.15, 0.55, 0.7, 8, 0.0, glow, engine, true, false);
        // Weapon pod under each wing
        b.add_box(c + Vec3::new(0.0, -1.15, 1.2), Vec3::new(0.45, 0.45, 2.0), hull_dark);
    }

    // Tail fins
    for sx in [-1.0_f32, 1.0] {
        b.add_box_transformed(
            Vec3::new(sx * 1.4, 4.9, -4.3),
            Vec3::new(0.18, 1.6, 1.8),
            Quat::from_rotation_z(-sx * 0.35),
            hull,
            1.05,
            0.85,
        );
    }

    // Lowered rear ramp sloping to the ground (-Z)
    b.quad_flat(
        Vec3::new(-1.7, 1.42, -5.0),
        Vec3::new(1.7, 1.42, -5.0),
        Vec3::new(1.7, 0.02, -7.6),
        Vec3::new(-1.7, 0.02, -7.6),
        hull_dark,
        Vec3::new(0.0, 0.88, -0.47),
    );
    b.add_box(Vec3::new(0.0, 0.7, -6.3), Vec3::new(3.4, 0.1, 0.1), stripe);
    bay(&mut b);

    // Landing gear struts + pads
    for (gx, gz) in [(-1.6_f32, 3.0_f32), (1.6, 3.0), (-1.7, -3.6), (1.7, -3.6)] {
        b.add_box(Vec3::new(gx, 0.75, gz), Vec3::new(0.22, 1.4, 0.22), hull_dark);
        b.add_box(Vec3::new(gx, 0.06, gz), Vec3::new(0.7, 0.12, 0.9), hull_dark);
    }

    b.finish()
}

/// 15: Organic resin hive spire (~7m tall) with ribbed vertebral ridges.
fn build_hive_spire() -> MeshData {
    let mut b = MeshBuilder::new();
    let base = [0.30, 0.34, 0.33];
    let mid = [0.42, 0.47, 0.45];
    let tip = [0.55, 0.60, 0.56];
    let rib = [0.62, 0.66, 0.60];

    // Twisting stack of tapered segments
    let mut prev = Vec3::new(0.0, 0.0, 0.0);
    let mut r_prev = 1.25_f32;
    let steps = 6;
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let lean = Vec3::new((t * 2.6).sin() * 0.55 * t, 0.0, (t * 1.9).cos() * 0.35 * t - 0.35 * t);
        let p = Vec3::new(0.0, t * 7.0, 0.0) + lean;
        let r = 1.25 * (1.0 - t).powf(0.8) + 0.04;
        let c0 = lerp_rgb(base, mid, t - 1.0 / steps as f32);
        let c1 = lerp_rgb(mid, tip, t);
        b.add_tapered_segment(prev, p, r_prev, r, 7, c0, c1, i == 1, false);
        // Vertebral rib collar
        if i < steps {
            b.add_tapered_segment(
                p - Vec3::Y * 0.12,
                p + Vec3::Y * 0.12,
                r * 1.22,
                r * 1.15,
                7,
                rib,
                rib,
                true,
                true,
            );
        }
        prev = p;
        r_prev = r;
    }

    fan(&mut b);
    // Buttress roots flaring into the ground
    for k in 0..5 {
        let a = k as f32 / 5.0 * std::f32::consts::TAU + 0.3;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        b.add_tapered_segment(
            d * 0.6 + Vec3::Y * 1.4,
            d * 2.3 + Vec3::Y * 0.02,
            0.38,
            0.12,
            5,
            mid,
            base,
            false,
            true,
        );
    }

    b.finish()
}

/// 16: Leathery alien egg (~1m tall) with a four-petal crown.
fn build_alien_egg() -> MeshData {
    let mut b = MeshBuilder::new();
    let shell = [0.19, 0.26, 0.31];
    let shell_dark = [0.40, 0.34, 0.26];
    let vein = [0.12, 0.96, 0.72];
    let inner = [0.55, 0.85, 0.30];

    // Ovoid body via stacked frustums
    let profile = [
        (0.00_f32, 0.18_f32),
        (0.15, 0.34),
        (0.40, 0.42),
        (0.68, 0.38),
        (0.88, 0.27),
        (0.98, 0.20),
    ];
    for w in profile.windows(2) {
        let (y0, r0) = w[0];
        let (y1, r1) = w[1];
        b.add_frustum((0.0, 0.0), y0, y1, r0, r1, 8, 0.0, lerp_rgb(shell_dark, shell, y0), lerp_rgb(shell_dark, shell, y1), y0 == 0.0, false);
    }
    // Faintly glowing membrane in the crown
    b.add_frustum((0.0, 0.0), 0.94, 0.97, 0.19, 0.0, 8, 0.0, inner, inner, false, false);
    // Four crown petals (closed cross)
    for k in 0..4 {
        let a = k as f32 * std::f32::consts::FRAC_PI_2 + std::f32::consts::FRAC_PI_4;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        b.add_tapered_segment(d * 0.16 + Vec3::Y * 0.94, d * 0.05 + Vec3::Y * 1.07, 0.09, 0.02, 4, shell, shell, false, false);
    }
    // Surface veins
    for k in 0..6 {
        let a = k as f32 / 6.0 * std::f32::consts::TAU;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        b.add_tapered_segment(d * 0.40 + Vec3::Y * 0.30, d * 0.36 + Vec3::Y * 0.78, 0.035, 0.03, 4, vein, vein, false, false);
    }
    b.finish()
}

/// 17: Unified biomechanical xenomorph facing +Z with feet at y=0.0.
/// Anatomical `part_id` (normal.w) drives `xeno*.wgsl` GPU skinning:
///   0 = Torso, 1 = Head, 2/3 = L/R Arm, 4/5 = L/R Leg, 6 = Tail root, 7 = Tail tip.
/// Pivots must match the shaders: hip (0,0.76,0), neck (0,1.44,0.02), shoulders (+-0.30,1.32,0.04),
/// hips (+-0.16,0.76,-0.02), tail root (0,0.78,-0.18), tail mid (0,0.86,-1.15).
/// Near-white palette: the instance tint (pitch black) and wet-chitin specular do the look.
fn build_xenomorph_unified() -> MeshData {
    let mut b = MeshBuilder::new();
    let chitin = [0.95, 0.95, 0.95];
    let chitin_mid = [0.78, 0.78, 0.80];
    let chitin_dark = [0.55, 0.55, 0.58];
    let rib = [1.0, 1.0, 1.0];
    let teeth = [1.0, 1.0, 0.96];

    // Part 0: Torso (pelvis -> ribcage), slim and ribbed
    b.set_part(0);
    b.add_tapered_segment(
        Vec3::new(0.0, 0.70, -0.04),
        Vec3::new(0.0, 1.00, 0.0),
        0.13,
        0.11,
        6,
        chitin_dark,
        chitin_mid,
        true,
        false,
    );
    b.add_tapered_segment(
        Vec3::new(0.0, 0.98, 0.0),
        Vec3::new(0.0, 1.40, 0.04),
        0.15,
        0.22,
        7,
        chitin_mid,
        chitin,
        false,
        true,
    );
    for (k, ry) in [1.06_f32, 1.16, 1.26].iter().enumerate() {
        let w = 0.17 + k as f32 * 0.025;
        b.add_beveled_bag(Vec3::new(0.0, *ry, 0.05), Vec3::new(w * 2.0, 0.05, 0.22), Quat::IDENTITY, rib);
    }
    // Shoulder yoke
    b.add_beveled_bag(
        Vec3::new(0.0, 1.36, 0.03),
        Vec3::new(0.62, 0.10, 0.24),
        Quat::IDENTITY,
        chitin,
    );
    // Fan of layered lateral fins. The upper vane is split down the center.
    for s in [-1., 1.] {
        for i in 0..3 {
            let t = i as f32;
            let root = Vec3::new(0.137 * s, 1.33 - 0.098 * t, -0.099);
            let bend = root + Vec3::new(0.20 * s, 0.103, -0.17);
            b.add_tapered_segment(root, bend, 0.082, 0.058, 5, chitin_dark, [0.11, 0.76, 0.69], false, false);
            b.add_tapered_segment(
                bend,
                bend + Vec3::new(s * (0.17 - 0.04 * t), 0.18 - 0.075 * t, -0.17),
                0.058,
                0.004,
                5,
                [0.11, 0.76, 0.69],
                chitin,
                false,
                true,
            );
            b.add_tapered_segment(
                Vec3::new(0.165 * s, 1.33 - 0.1 * t, 0.09),
                Vec3::new(0.012 * s, 1.22 - 0.1 * t, 0.218),
                0.044,
                0.018,
                5,
                chitin,
                [0.22, 0.94, 0.75],
                false,
                true,
            );
        }
    }
    b.set_part(1);
    b.add_tapered_segment(
        Vec3::new(0., 1.33, 0.02),
        Vec3::new(0., 1.581, 0.174),
        0.079,
        0.151,
        7,
        chitin_dark,
        chitin_mid,
        true,
        true,
    );
    for s in [-1., 1.] {
        let crest = Vec3::new(s * 0.191, 1.751, 0.096);
        let cheek = Vec3::new(s * 0.108, 1.562, 0.236);
        b.add_tapered_segment(cheek, crest, 0.114, 0.093, 6, chitin_mid, chitin, true, false);
        b.add_tapered_segment(
            crest,
            Vec3::new(0.298 * s, 1.86, -0.186),
            0.093,
            0.008,
            6,
            chitin,
            [0.16, 0.89, 0.79],
            false,
            true,
        );
        b.add_tapered_segment(
            cheek,
            Vec3::new(0.14 * s, 1.454, 0.38),
            0.064,
            0.042,
            5,
            chitin_mid,
            chitin,
            false,
            true,
        );
        b.add_tapered_segment(
            Vec3::new(0.14 * s, 1.454, 0.38),
            Vec3::new(0.032 * s, 1.405, 0.455),
            0.043,
            0.004,
            5,
            chitin,
            teeth,
            false,
            true,
        );
        for i in 0..3 {
            let t = i as f32;
            let eye = Vec3::new(s * (0.071 + 0.036 * t), 1.593 + 0.03 * t, 0.342 - 0.021 * t);
            b.add_tapered_segment(
                eye - Vec3::Z * 0.052,
                eye,
                0.026,
                0.02,
                6,
                [0.02; 3],
                [0.054, 1., 0.38],
                false,
                true,
            );
        }
    }
    b.add_tapered_segment(
        Vec3::new(0., 1.566, 0.186),
        Vec3::new(0., 1.497, 0.39),
        0.093,
        0.016,
        5,
        chitin_dark,
        [0.46, 0.79, 0.57],
        false,
        true,
    );
    // Parts 2/3: Arms - long skeletal limbs with three-finger claws
    for (part_id, sx) in [(2_i8, -0.30_f32), (3_i8, 0.30_f32)] {
        b.set_part(part_id);
        let sgn = sx.signum();
        let shoulder = Vec3::new(sx, 1.32, 0.04);
        let elbow = Vec3::new(sx + sgn * 0.06, 1.00, -0.02);
        let wrist = Vec3::new(sx + sgn * 0.04, 0.70, 0.04);
        b.add_tapered_segment(
            shoulder + Vec3::Y * 0.05,
            elbow,
            0.065,
            0.045,
            5,
            chitin,
            chitin_mid,
            true,
            false,
        );
        b.add_tapered_segment(elbow, wrist, 0.045, 0.035, 5, chitin_mid, chitin_dark, false, false);
        for (fx, fz) in [(-0.035_f32, 0.03_f32), (0.0, 0.05), (0.035, 0.03)] {
            let base = wrist + Vec3::new(fx, 0.0, 0.0);
            b.add_tapered_segment(
                base,
                base + Vec3::new(fx * 0.8, -0.18, fz + 0.05),
                0.018,
                0.004,
                4,
                chitin_mid,
                rib,
                false,
                false,
            );
        }
    }

    // Parts 4/5: Legs - digitigrade (thigh forward, shin back, long foot)
    for (part_id, sx) in [(4_i8, -0.16_f32), (5_i8, 0.16_f32)] {
        b.set_part(part_id);
        let sgn = sx.signum();
        let hip = Vec3::new(sx, 0.76, -0.02);
        let knee = Vec3::new(sx + sgn * 0.04, 0.46, 0.16);
        let ankle = Vec3::new(sx + sgn * 0.04, 0.16, -0.12);
        let toe = Vec3::new(sx + sgn * 0.03, 0.0, 0.14);
        b.add_tapered_segment(hip + Vec3::Y * 0.04, knee, 0.085, 0.055, 6, chitin_mid, chitin, true, false);
        b.add_tapered_segment(knee, ankle, 0.055, 0.04, 5, chitin, chitin_mid, true, false);
        b.add_tapered_segment(ankle, toe, 0.045, 0.02, 5, chitin_mid, chitin_dark, true, false);
        // Heel spur
        b.add_tapered_segment(
            ankle,
            ankle + Vec3::new(0.0, 0.05, -0.12),
            0.03,
            0.005,
            4,
            chitin_dark,
            chitin_dark,
            false,
            false,
        );
    }

    // Part 6: Tail root segment (vertebral, tapering)
    b.set_part(6);
    let tail_pts = [
        (Vec3::new(0.0, 0.78, -0.18), 0.085_f32),
        (Vec3::new(0.0, 0.80, -0.50), 0.072),
        (Vec3::new(0.0, 0.83, -0.83), 0.062),
        (Vec3::new(0.0, 0.86, -1.15), 0.052),
    ];
    for w in tail_pts.windows(2) {
        b.add_tapered_segment(w[0].0, w[1].0, w[0].1, w[1].1, 6, chitin_mid, chitin, false, false);
        b.add_box(
            w[0].0 + Vec3::new(0.0, w[0].1 * 0.9, 0.0),
            Vec3::new(0.03, 0.05, 0.08),
            chitin_dark,
        );
    }

    // Part 7: Tail tip segment + blade spike
    b.set_part(7);
    let tip_pts = [
        (Vec3::new(0.0, 0.86, -1.15), 0.052_f32),
        (Vec3::new(0.0, 0.92, -1.50), 0.040),
        (Vec3::new(0.0, 1.00, -1.85), 0.028),
        (Vec3::new(0.0, 1.08, -2.10), 0.020),
    ];
    for w in tip_pts.windows(2) {
        b.add_tapered_segment(w[0].0, w[1].0, w[0].1, w[1].1, 5, chitin, chitin_mid, false, false);
    }
    // Flat blade
    let blade_root = Vec3::new(0.0, 1.08, -2.10);
    b.add_tapered_segment(
        blade_root,
        blade_root + Vec3::new(0.0, 0.10, -0.32),
        0.06,
        0.0,
        4,
        rib,
        rib,
        true,
        false,
    );

    b.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn procedural_meshes_fit_renderer_and_rigs() {
        let meshes = build_all_meshes();
        assert_eq!(meshes.len(), MeshId::ALL_COUNT);
        for mesh in &meshes {
            assert!(!mesh.indices.is_empty());
            assert_eq!(mesh.indices.len() % 3, 0);
            assert!(mesh.indices.iter().all(|&i| (i as usize) < mesh.vertices.len()));
            for v in &mesh.vertices {
                assert!(v.position.iter().all(|x| x.is_finite()));
                assert!(v.color[3] <= crate::engine::types::MAT_GLOW);
            }
        }
        // Beast rigs: the part id range selects the species animation in beast_anim.wgsl.
        for (id, lo, hi) in [
            (MeshId::Raptor, 0, 6),
            (MeshId::Rex, 0, 6),
            (MeshId::Squid, 16, 27),
            (MeshId::Android, 32, 37),
            (MeshId::Juggernaut, 32, 37),
            (MeshId::Sentinel, 48, 57),
            (MeshId::Walker, 64, 70),
        ] {
            let verts = &meshes[id as usize].vertices;
            assert!(verts.iter().all(|v| (lo..=hi).contains(&v.normal[3])), "{id:?} part out of range");
            assert!(verts.iter().any(|v| v.color[3] == crate::engine::types::MAT_GLOW), "{id:?} has no glow");
        }
        // Ground meshes stay at y >= 0 on the flat city.
        assert!(meshes[MeshId::TerrainCity as usize].vertices.iter().all(|v| v.position[1] >= 0.0));
        for (id, parts) in [(MeshId::ZombieUnified, 6), (MeshId::XenomorphUnified, 8)] {
            let verts = &meshes[id as usize].vertices;
            assert!(verts.iter().all(|v| (0..parts).contains(&v.normal[3])));
            for part in 0..parts {
                assert!(verts.iter().any(|v| v.normal[3] == part));
            }
        }
    }
}
