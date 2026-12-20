use glam::{Quat, Vec3};

use crate::engine::types::{
    MeshData, MeshId, Vertex, MAT_CLOTH, MAT_PLAIN, MAT_STONE, MAT_TERRAIN, MAT_WOOD,
};

/// Deterministic, smooth low-amplitude battlefield terrain height function.
/// Nearly flat (`~0.0`) inside radius 16m around the origin so the central combat
/// area feels crisp and clean, with gentle rolling berms/hills (up to ~1.6m) further out.
pub fn terrain_height(x: f32, z: f32) -> f32 {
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
}

impl MeshBuilder {
    fn new() -> Self {
        Self::default()
    }

    fn set_part(&mut self, part_id: i8) {
        self.part_id = part_id;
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
        self.vertices.push(Vertex::pack_with_part(
            pos.to_array(),
            n.to_array(),
            color,
            self.part_id,
        ));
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
        v.color[3] = mat_id;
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
        tag_material(build_crate(), MAT_WOOD),            // 5
        tag_material(build_ruin_wall(), MAT_STONE),       // 6
        tag_material(build_humanoid_body(), MAT_CLOTH),   // 7
        tag_material(build_humanoid_head(), MAT_PLAIN),   // 8 helmet shell
        tag_material(build_humanoid_limb(), MAT_CLOTH),   // 9
        tag_material(build_weapon_rifle(), MAT_PLAIN),    // 10
        tag_material(build_tracer(), MAT_CLOTH),          // 11
        tag_material(build_particle(), MAT_STONE),        // 12
        tag_material(build_zombie_unified(), MAT_CLOTH),  // 13
        tag_material(build_dropship(), MAT_PLAIN),        // 14 painted hull
        tag_material(build_hive_spire(), MAT_TERRAIN),    // 15 organic resin
        tag_material(build_alien_egg(), MAT_TERRAIN),     // 16 leathery organic
        tag_material(build_xenomorph_unified(), MAT_CLOTH), // 17
        tag_material(build_terrain_alien(), MAT_TERRAIN), // 18
        tag_material(build_weapon_pistol(), MAT_PLAIN),   // 19
        tag_material(build_weapon_smg(), MAT_PLAIN),      // 20
        tag_material(build_weapon_flamer(), MAT_PLAIN),   // 21
        tag_material(build_weapon_m249(), MAT_PLAIN),     // 22
        tag_material(build_humanoid_arm(), MAT_CLOTH),    // 23
        tag_material(build_humanoid_leg(), MAT_CLOTH),    // 24
        tag_material(build_humanoid_face(), MAT_PLAIN),   // 25
    ];
    debug_assert_eq!(meshes.len(), MeshId::ALL_COUNT);
    meshes
}

/// 0: 140m x 140m subdivided tactical battlefield terrain (80x80 quads).
/// Ground palette: (base, dry, path, mud, berm) in linear RGB.
type TerrainPalette = [[f32; 3]; 5];

fn build_terrain() -> MeshData {
    build_terrain_palette([
        srgb(0.32, 0.36, 0.21),
        srgb(0.42, 0.40, 0.24),
        srgb(0.41, 0.34, 0.23),
        srgb(0.26, 0.22, 0.16),
        srgb(0.25, 0.30, 0.17),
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

/// 3: Low-poly stylized pine/tactical tree (origin at base y=0, total height ~5.5m).
fn build_tree() -> MeshData {
    let mut b = MeshBuilder::new();
    let bark_dark = srgb(0.24, 0.16, 0.10);
    let bark_mid = srgb(0.35, 0.24, 0.14);

    // Root flare
    b.add_frustum((0.0, 0.0), 0.0, 0.42, 0.36, 0.24, 7, 0.2, bark_dark, bark_mid, false, false);
    // Main tapered trunk
    b.add_frustum((0.0, 0.0), 0.38, 2.25, 0.24, 0.11, 7, 0.2, bark_mid, bark_dark, false, true);

    // 3 stacked dark-olive foliage tiers
    let f1_bot = srgb(0.16, 0.24, 0.12);
    let f1_top = srgb(0.26, 0.36, 0.18);
    let f2_bot = srgb(0.18, 0.27, 0.13);
    let f2_top = srgb(0.30, 0.40, 0.20);
    let f3_bot = srgb(0.22, 0.31, 0.15);
    let f3_top = srgb(0.36, 0.46, 0.23);

    b.add_frustum((0.0, 0.0), 1.45, 3.30, 1.65, 0.0, 9, 0.0, f1_bot, f1_top, true, false);
    b.add_frustum((0.0, 0.0), 2.55, 4.40, 1.32, 0.0, 8, 0.39, f2_bot, f2_top, true, false);
    b.add_frustum((0.0, 0.0), 3.60, 5.50, 0.90, 0.0, 7, 0.18, f3_bot, f3_top, true, false);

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

/// 5: Military supply crate (1.4m x 1.2m x 1.4m, origin at base y=0).
fn build_crate() -> MeshData {
    let mut b = MeshBuilder::new();
    let wood_base = srgb(0.45, 0.34, 0.20);
    let wood_alt = srgb(0.39, 0.29, 0.17);
    let wood_brace = srgb(0.51, 0.39, 0.23);
    let iron = srgb(0.20, 0.21, 0.22);

    // Inner recessed wood core
    b.add_box_ao(Vec3::new(0.0, 0.60, 0.0), Vec3::new(1.26, 1.06, 1.26), wood_base, 1.05, 0.76);

    // Horizontal wood slat accents on top/sides for crisp plank look
    for i in 0..3 {
        let y = 0.32 + i as f32 * 0.28;
        b.add_box(Vec3::new(0.0, y, 0.0), Vec3::new(1.28, 0.06, 1.28), wood_alt);
    }

    // Diagonal bracing slats on all 4 vertical faces
    let diag_rot = Quat::from_rotation_z(0.66);
    let diag_len = 1.32;
    let face_off = 0.645;
    for side in 0..4 {
        let yaw = side as f32 * std::f32::consts::FRAC_PI_2;
        let q = Quat::from_rotation_y(yaw);
        let pos = q * Vec3::new(0.0, 0.60, face_off);
        b.add_box_transformed(pos, Vec3::new(diag_len, 0.12, 0.05), q * diag_rot, wood_brace, 1.06, 0.85);
    }

    // Top recessed lid slats
    for z in [-0.36_f32, 0.0, 0.36] {
        b.add_box(Vec3::new(0.0, 1.15, z), Vec3::new(1.24, 0.05, 0.28), wood_alt);
    }

    // Dark iron edge framing: 4 vertical corner posts
    let post = 0.12;
    let px = 0.70 - post * 0.5;
    let pz = 0.70 - post * 0.5;
    for &sx in &[-1.0_f32, 1.0] {
        for &sz in &[-1.0_f32, 1.0] {
            b.add_box(Vec3::new(sx * px, 0.60, sz * pz), Vec3::new(post, 1.20, post), iron);
        }
    }

    // Iron top and bottom perimeter rails
    for &ry in &[0.06_f32, 1.14] {
        for &sz in &[-1.0_f32, 1.0] {
            b.add_box(Vec3::new(0.0, ry, sz * pz), Vec3::new(1.40, 0.12, post), iron);
        }
        for &sx in &[-1.0_f32, 1.0] {
            b.add_box(Vec3::new(sx * px, ry, 0.0), Vec3::new(post, 0.12, 1.40), iron);
        }
    }

    b.finish()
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

/// 7: Stylized low-poly humanoid torso + tactical vest/backpack (origin at center,
/// ~0.55m wide, 0.7m tall, 0.32m deep, neutral bright colors for instance tinting).
fn build_humanoid_body() -> MeshData {
    let mut b = MeshBuilder::new();
    let shirt = [0.92, 0.92, 0.92];
    let shirt_dark = [0.78, 0.78, 0.78];
    let plate = [0.80, 0.80, 0.80];
    let pouch = [0.66, 0.66, 0.66];
    let strap = [0.52, 0.52, 0.52];
    let black = [0.22, 0.22, 0.22];

    // Combat shirt torso with V taper (y: -0.35..0.35)
    b.add_tapered_box((0.0, 0.0), -0.35, 0.33, 0.40, 0.25, 0.52, 0.29, shirt_dark, shirt);
    // Collar
    b.add_tapered_box((0.0, 0.0), 0.30, 0.37, 0.30, 0.22, 0.24, 0.20, shirt_dark, shirt);
    // Shoulder pads / deltoid caps
    for sx in [-0.27_f32, 0.27] {
        b.add_beveled_bag(Vec3::new(sx, 0.27, 0.0), Vec3::new(0.16, 0.10, 0.22), Quat::from_rotation_z(-sx * 1.2), plate);
    }

    // Plate carrier: front & back plates
    b.add_beveled_bag(Vec3::new(0.0, 0.06, 0.15), Vec3::new(0.40, 0.46, 0.07), Quat::IDENTITY, plate);
    b.add_box(Vec3::new(0.0, 0.08, -0.15), Vec3::new(0.40, 0.44, 0.06), plate);
    // Cummerbund side panels
    for sx in [-0.215_f32, 0.215] {
        b.add_box(Vec3::new(sx, -0.04, 0.0), Vec3::new(0.05, 0.24, 0.27), plate);
    }
    // MOLLE webbing rows on the front plate
    for row in 0..3 {
        b.add_box(Vec3::new(0.0, 0.20 - row as f32 * 0.075, 0.19), Vec3::new(0.38, 0.018, 0.012), strap);
    }
    // Triple mag pouches + admin pouch
    for &px in &[-0.12_f32, 0.0, 0.12] {
        b.add_tapered_box((px, 0.205), -0.14, 0.03, 0.10, 0.055, 0.095, 0.05, pouch, plate);
    }
    b.add_box(Vec3::new(0.0, 0.16, 0.20), Vec3::new(0.16, 0.08, 0.04), pouch);
    // Shoulder straps
    for &sx in &[-0.14_f32, 0.14] {
        b.add_box(Vec3::new(sx, 0.32, 0.0), Vec3::new(0.07, 0.04, 0.33), strap);
    }

    // Radio pouch + antenna on the back-left
    b.add_box(Vec3::new(-0.12, 0.12, -0.21), Vec3::new(0.10, 0.20, 0.07), black);
    b.add_tapered_segment(Vec3::new(-0.15, 0.22, -0.22), Vec3::new(-0.20, 0.72, -0.27), 0.008, 0.004, 4, black, black, false, true);
    // Hydration pack
    b.add_beveled_bag(Vec3::new(0.08, 0.06, -0.21), Vec3::new(0.18, 0.34, 0.08), Quat::IDENTITY, pouch);

    // Belt, buckle, dump pouch, holster
    b.add_box(Vec3::new(0.0, -0.27, 0.0), Vec3::new(0.46, 0.08, 0.30), strap);
    b.add_box(Vec3::new(0.0, -0.27, 0.152), Vec3::new(0.07, 0.05, 0.012), black);
    b.add_beveled_bag(Vec3::new(-0.20, -0.30, -0.10), Vec3::new(0.12, 0.14, 0.12), Quat::IDENTITY, pouch);
    b.add_box(Vec3::new(0.25, -0.33, 0.03), Vec3::new(0.06, 0.18, 0.10), black);
    // Frag grenade on the chest rig
    b.add_frustum((0.17, 0.20), 0.12, 0.20, 0.035, 0.03, 6, 0.0, pouch, pouch, true, true);

    b.finish()
}

/// 8: Combat helmet shell with cover band, goggles, NVG mount and chin straps
/// (origin at head center, ~0.34m). The skin face is mesh 25 so it is not tinted by the helmet color.
fn build_humanoid_head() -> MeshData {
    let mut b = MeshBuilder::new();
    let helm = [0.90, 0.90, 0.90];
    let helm_rim = [0.72, 0.72, 0.72];
    let band = [0.50, 0.50, 0.50];
    let lens = [0.20, 0.22, 0.24];
    let mount = [0.30, 0.30, 0.30];

    // Helmet rim + dome (slightly larger than the skull)
    b.add_frustum((0.0, -0.01), 0.02, 0.11, 0.185, 0.18, 10, 0.0, helm_rim, helm, true, false);
    b.add_frustum((0.0, -0.01), 0.11, 0.18, 0.18, 0.13, 10, 0.0, helm, helm, false, false);
    b.add_frustum((0.0, -0.01), 0.18, 0.215, 0.13, 0.04, 10, 0.0, helm, helm, false, true);
    // Ear cut / side rails
    for sx in [-0.185_f32, 0.185] {
        b.add_box(Vec3::new(sx, 0.07, 0.0), Vec3::new(0.02, 0.03, 0.18), mount);
    }
    // Elastic cover band
    b.add_frustum((0.0, -0.01), 0.085, 0.115, 0.19, 0.187, 10, 0.0, band, band, false, false);
    // Goggles resting on the helmet front
    b.add_box(Vec3::new(0.0, 0.135, 0.15), Vec3::new(0.22, 0.05, 0.05), band);
    for sx in [-0.055_f32, 0.055] {
        b.add_box(Vec3::new(sx, 0.135, 0.176), Vec3::new(0.08, 0.04, 0.012), lens);
    }
    // NVG shroud
    b.add_box(Vec3::new(0.0, 0.09, 0.185), Vec3::new(0.06, 0.05, 0.03), mount);
    // Chin straps
    for sx in [-0.135_f32, 0.135] {
        b.add_box(Vec3::new(sx, -0.06, 0.03), Vec3::new(0.015, 0.16, 0.02), band);
    }
    b.add_box(Vec3::new(0.0, -0.15, 0.075), Vec3::new(0.12, 0.015, 0.02), band);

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

/// 10: Low-poly tactical rifle (wooden stock, dark metal receiver & barrel along +Z, origin at grip).
fn build_weapon_rifle() -> MeshData {
    let mut b = MeshBuilder::new();
    let wood = srgb(0.46, 0.28, 0.14);
    let wood_dark = srgb(0.34, 0.20, 0.10);
    let metal = srgb(0.18, 0.19, 0.21);
    let metal_hi = srgb(0.29, 0.30, 0.33);

    // Pistol grip near origin
    b.add_box_transformed(
        Vec3::new(0.0, -0.06, -0.02),
        Vec3::new(0.055, 0.16, 0.075),
        Quat::from_rotation_x(0.26),
        wood_dark,
        1.05,
        0.78,
    );

    // Wooden buttstock extending back along -Z
    b.add_box_transformed(
        Vec3::new(0.0, 0.025, -0.24),
        Vec3::new(0.065, 0.11, 0.34),
        Quat::from_rotation_x(-0.10),
        wood,
        1.08,
        0.76,
    );
    // Buttplate
    b.add_box(Vec3::new(0.0, 0.01, -0.415), Vec3::new(0.068, 0.14, 0.028), metal);

    // Metal receiver
    b.add_box(Vec3::new(0.0, 0.06, 0.11), Vec3::new(0.072, 0.11, 0.36), metal);
    // Top dust cover / rail ridge
    b.add_box(Vec3::new(0.0, 0.125, 0.11), Vec3::new(0.052, 0.032, 0.30), metal_hi);

    // Curved/angled magazine
    b.add_box_transformed(
        Vec3::new(0.0, -0.08, 0.18),
        Vec3::new(0.048, 0.20, 0.075),
        Quat::from_rotation_x(-0.22),
        metal_hi,
        1.04,
        0.74,
    );

    // Wooden handguard / foregrip
    b.add_box(Vec3::new(0.0, 0.055, 0.40), Vec3::new(0.066, 0.085, 0.26), wood);

    // Gas tube above handguard
    b.add_tapered_segment(Vec3::new(0.0, 0.105, 0.29), Vec3::new(0.0, 0.105, 0.59), 0.020, 0.020, 6, metal_hi, metal_hi, false, true);

    // Main barrel pointing along +Z
    b.add_tapered_segment(Vec3::new(0.0, 0.065, 0.52), Vec3::new(0.0, 0.065, 0.86), 0.022, 0.018, 6, metal, metal_hi, false, true);
    // Muzzle brake / flash hider
    b.add_tapered_segment(Vec3::new(0.0, 0.065, 0.85), Vec3::new(0.0, 0.065, 0.92), 0.026, 0.024, 6, metal_hi, metal, true, true);

    // Front iron sight post + rear sight notch
    b.add_box(Vec3::new(0.0, 0.125, 0.78), Vec3::new(0.024, 0.075, 0.032), metal_hi);
    b.add_box(Vec3::new(0.0, 0.15, 0.26), Vec3::new(0.042, 0.032, 0.045), metal_hi);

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
    let eye_col = [0.22, 0.22, 0.22];
    let boot_col = [0.54, 0.54, 0.54];

    // Part 0: Torso (centered ~y=1.02, height ~0.68, width ~0.52, depth ~0.30)
    b.set_part(0);
    // Core tapered chest/abdomen (y: 0.68..1.36)
    b.add_tapered_box((0.0, 0.0), 0.68, 1.36, 0.40, 0.24, 0.52, 0.30, cloth_mid, skin_mid);
    // Rounded hunched shoulder yoke
    b.add_box(Vec3::new(0.0, 1.31, -0.01), Vec3::new(0.55, 0.11, 0.26), cloth_hi);
    // Tattered vest/jacket front panels (+Z)
    b.add_box(Vec3::new(-0.15, 1.07, 0.145), Vec3::new(0.18, 0.44, 0.055), cloth_dark);
    b.add_box(Vec3::new(0.16, 1.11, 0.145), Vec3::new(0.16, 0.38, 0.055), cloth_dark);
    // Ragged belt / pelvis hem
    b.add_box(Vec3::new(0.0, 0.72, 0.0), Vec3::new(0.44, 0.10, 0.27), cloth_dark);
    // Exposed ribs peeking through torn center of chest
    for &ry in &[0.98_f32, 1.07, 1.16] {
        b.add_box(Vec3::new(0.0, ry, 0.152), Vec3::new(0.19, 0.038, 0.04), rib_col);
    }
    // Tattered back jacket + hunched spine ridge (-Z)
    b.add_box(Vec3::new(0.0, 1.06, -0.15), Vec3::new(0.44, 0.48, 0.055), cloth_dark);
    for &ry in &[0.96_f32, 1.10, 1.24] {
        b.add_box(Vec3::new(0.0, ry, -0.182), Vec3::new(0.075, 0.07, 0.045), skin_mid);
    }

    // Part 1: Head (centered ~y=1.54, size ~0.32, slightly hunched brow)
    b.set_part(1);
    // Neck stub tucked into torso top so forward lean never opens a gap
    b.add_frustum((0.0, 0.01), 1.31, 1.43, 0.10, 0.095, 6, 0.0, cloth_mid, skin_mid, true, false);
    // Main cranium (y: 1.40..1.70, ~0.30 wide/deep)
    b.add_tapered_box((0.0, 0.02), 1.40, 1.70, 0.25, 0.27, 0.30, 0.31, skin_mid, skin_hi);
    // Slightly hunched protruding brow ridge (+Z)
    b.add_box(Vec3::new(0.0, 1.60, 0.165), Vec3::new(0.28, 0.06, 0.07), skin_hi);
    // Recessed dark eye sockets beneath brow
    b.add_box(Vec3::new(-0.075, 1.54, 0.162), Vec3::new(0.07, 0.048, 0.03), eye_col);
    b.add_box(Vec3::new(0.075, 1.54, 0.162), Vec3::new(0.07, 0.048, 0.03), eye_col);
    // Open gaunt lower jaw
    b.add_box(Vec3::new(0.0, 1.425, 0.115), Vec3::new(0.19, 0.075, 0.12), cloth_mid);
    // Crown/hair tuft silhouette
    b.add_box(Vec3::new(0.0, 1.71, -0.01), Vec3::new(0.28, 0.055, 0.28), cloth_dark);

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
    let hull = [0.62, 0.64, 0.60];
    let hull_dark = [0.40, 0.42, 0.40];
    let hull_hi = [0.78, 0.80, 0.76];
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
    // Interior bay lighting visible through the open ramp
    b.add_box(Vec3::new(0.0, 3.6, -4.9), Vec3::new(2.6, 0.12, 0.2), [1.0, 0.95, 0.80]);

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
    let shell = [0.62, 0.56, 0.42];
    let shell_dark = [0.40, 0.34, 0.26];
    let vein = [0.30, 0.40, 0.22];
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
    for k in 0..3 {
        let a = k as f32 / 3.0 * std::f32::consts::TAU;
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
    b.add_tapered_segment(Vec3::new(0.0, 0.70, -0.04), Vec3::new(0.0, 1.00, 0.0), 0.13, 0.11, 6, chitin_dark, chitin_mid, true, false);
    b.add_tapered_segment(Vec3::new(0.0, 0.98, 0.0), Vec3::new(0.0, 1.40, 0.04), 0.15, 0.22, 7, chitin_mid, chitin, false, true);
    for (k, ry) in [1.06_f32, 1.16, 1.26].iter().enumerate() {
        let w = 0.17 + k as f32 * 0.025;
        b.add_beveled_bag(Vec3::new(0.0, *ry, 0.05), Vec3::new(w * 2.0, 0.05, 0.22), Quat::IDENTITY, rib);
    }
    // Shoulder yoke
    b.add_beveled_bag(Vec3::new(0.0, 1.36, 0.03), Vec3::new(0.62, 0.10, 0.24), Quat::IDENTITY, chitin);
    // Iconic dorsal tubes sweeping up and back from the shoulder blades
    for (sx, tilt) in [(-0.13_f32, -0.12_f32), (0.13, 0.12), (-0.07, -0.05), (0.07, 0.05)] {
        let root = Vec3::new(sx, 1.30, -0.12);
        let tip = root + Vec3::new(tilt * 2.0, 0.34, -0.36);
        b.add_tapered_segment(root, tip, 0.045, 0.028, 5, chitin_mid, chitin, false, true);
    }
    // Spine ridge
    for ry in [0.86_f32, 0.98, 1.10, 1.22] {
        b.add_box(Vec3::new(0.0, ry, -0.13), Vec3::new(0.05, 0.06, 0.07), chitin_dark);
    }

    // Part 1: Head - elongated banana dome sweeping backwards
    b.set_part(1);
    b.add_tapered_segment(Vec3::new(0.0, 1.36, 0.02), Vec3::new(0.0, 1.52, 0.10), 0.075, 0.07, 6, chitin_dark, chitin_mid, false, false);
    // Snout / jaw (forward)
    b.add_tapered_segment(Vec3::new(0.0, 1.55, 0.06), Vec3::new(0.0, 1.52, 0.42), 0.12, 0.065, 7, chitin_mid, chitin, true, true);
    // Long smooth cranial dome (backward & up)
    b.add_tapered_segment(Vec3::new(0.0, 1.57, 0.10), Vec3::new(0.0, 1.70, -0.18), 0.13, 0.12, 7, chitin, chitin, false, false);
    b.add_tapered_segment(Vec3::new(0.0, 1.70, -0.18), Vec3::new(0.0, 1.80, -0.58), 0.12, 0.03, 7, chitin, chitin_mid, false, false);
    // Lower jaw
    b.add_tapered_segment(Vec3::new(0.0, 1.47, 0.08), Vec3::new(0.0, 1.45, 0.36), 0.06, 0.04, 5, chitin_dark, chitin_mid, false, true);
    // Teeth
    b.add_box(Vec3::new(0.0, 1.495, 0.38), Vec3::new(0.10, 0.035, 0.05), teeth);

    // Parts 2/3: Arms - long skeletal limbs with three-finger claws
    for (part_id, sx) in [(2_i8, -0.30_f32), (3_i8, 0.30_f32)] {
        b.set_part(part_id);
        let sgn = sx.signum();
        let shoulder = Vec3::new(sx, 1.32, 0.04);
        let elbow = Vec3::new(sx + sgn * 0.06, 1.00, -0.02);
        let wrist = Vec3::new(sx + sgn * 0.04, 0.70, 0.04);
        b.add_tapered_segment(shoulder + Vec3::Y * 0.05, elbow, 0.065, 0.045, 5, chitin, chitin_mid, true, false);
        b.add_tapered_segment(elbow, wrist, 0.045, 0.035, 5, chitin_mid, chitin_dark, false, false);
        for (fx, fz) in [(-0.035_f32, 0.03_f32), (0.0, 0.05), (0.035, 0.03)] {
            let base = wrist + Vec3::new(fx, 0.0, 0.0);
            b.add_tapered_segment(base, base + Vec3::new(fx * 0.8, -0.18, fz + 0.05), 0.018, 0.004, 4, chitin_mid, rib, false, false);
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
        b.add_tapered_segment(ankle, ankle + Vec3::new(0.0, 0.05, -0.12), 0.03, 0.005, 4, chitin_dark, chitin_dark, false, false);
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
        b.add_box(w[0].0 + Vec3::new(0.0, w[0].1 * 0.9, 0.0), Vec3::new(0.03, 0.05, 0.08), chitin_dark);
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
    b.add_tapered_segment(blade_root, blade_root + Vec3::new(0.0, 0.10, -0.32), 0.06, 0.0, 4, rib, rib, true, false);

    b.finish()
}

/// 19: Polymer-frame service pistol (grip at origin, muzzle at z=+0.20).
fn build_weapon_pistol() -> MeshData {
    let mut b = MeshBuilder::new();
    let slide = srgb(0.20, 0.21, 0.23);
    let frame = srgb(0.12, 0.12, 0.13);
    let hi = srgb(0.40, 0.41, 0.44);
    b.add_box_transformed(Vec3::new(0.0, -0.055, -0.005), Vec3::new(0.034, 0.12, 0.05), Quat::from_rotation_x(0.22), frame, 1.05, 0.8);
    b.add_box(Vec3::new(0.0, 0.035, 0.07), Vec3::new(0.032, 0.04, 0.24), slide);
    b.add_box(Vec3::new(0.0, 0.005, 0.07), Vec3::new(0.030, 0.025, 0.18), frame);
    // Serrations + sights
    for k in 0..4 {
        b.add_box(Vec3::new(0.0, 0.04, -0.02 + k as f32 * 0.012), Vec3::new(0.034, 0.03, 0.004), hi);
    }
    b.add_box(Vec3::new(0.0, 0.06, 0.18), Vec3::new(0.008, 0.012, 0.01), hi);
    b.add_box(Vec3::new(0.0, 0.06, -0.035), Vec3::new(0.026, 0.012, 0.01), hi);
    // Trigger guard + barrel crown
    b.add_box(Vec3::new(0.0, -0.022, 0.04), Vec3::new(0.012, 0.012, 0.06), frame);
    b.add_tapered_segment(Vec3::new(0.0, 0.035, 0.19), Vec3::new(0.0, 0.035, 0.20), 0.009, 0.009, 6, hi, hi, false, true);
    b.finish()
}

/// 20: Compact SMG with folding stock and long mag (grip at origin, muzzle at z=+0.46).
fn build_weapon_smg() -> MeshData {
    let mut b = MeshBuilder::new();
    let metal = srgb(0.17, 0.18, 0.20);
    let poly = srgb(0.10, 0.10, 0.11);
    let hi = srgb(0.36, 0.37, 0.40);
    b.add_box_transformed(Vec3::new(0.0, -0.06, -0.01), Vec3::new(0.04, 0.13, 0.06), Quat::from_rotation_x(0.25), poly, 1.05, 0.8);
    b.add_box(Vec3::new(0.0, 0.04, 0.10), Vec3::new(0.06, 0.09, 0.32), metal);
    b.add_box(Vec3::new(0.0, 0.095, 0.10), Vec3::new(0.026, 0.02, 0.28), hi); // rail
    b.add_box(Vec3::new(0.0, -0.09, 0.12), Vec3::new(0.035, 0.18, 0.045), poly); // straight mag
    b.add_box(Vec3::new(0.0, -0.01, 0.26), Vec3::new(0.05, 0.05, 0.08), poly); // foregrip block
    b.add_tapered_segment(Vec3::new(0.0, 0.05, 0.26), Vec3::new(0.0, 0.05, 0.46), 0.024, 0.024, 8, hi, metal, false, true); // suppressor
    // Folding wire stock
    for sy in [0.01_f32, 0.07] {
        b.add_box(Vec3::new(0.0, sy, -0.16), Vec3::new(0.012, 0.012, 0.24), metal);
    }
    b.add_box(Vec3::new(0.0, 0.04, -0.28), Vec3::new(0.016, 0.09, 0.02), metal);
    // Red-dot sight
    b.add_box(Vec3::new(0.0, 0.125, 0.08), Vec3::new(0.034, 0.04, 0.06), poly);
    b.add_box(Vec3::new(0.0, 0.13, 0.112), Vec3::new(0.026, 0.026, 0.004), srgb(0.6, 0.15, 0.1));
    b.finish()
}

/// 21: Flamethrower: fuel/propellant tanks, igniter shroud and long wand (nozzle at z=+0.80).
fn build_weapon_flamer() -> MeshData {
    let mut b = MeshBuilder::new();
    let tank = srgb(0.40, 0.16, 0.11);
    let tank_hi = srgb(0.50, 0.46, 0.30);
    let metal = srgb(0.22, 0.22, 0.24);
    let brass = srgb(0.62, 0.46, 0.18);
    let poly = srgb(0.10, 0.10, 0.11);
    b.add_box_transformed(Vec3::new(0.0, -0.06, -0.01), Vec3::new(0.045, 0.14, 0.065), Quat::from_rotation_x(0.25), poly, 1.05, 0.8);
    // Under-slung fuel tank + gas bottle
    b.add_tapered_segment(Vec3::new(0.0, -0.06, -0.20), Vec3::new(0.0, -0.06, 0.20), 0.075, 0.075, 10, tank, tank, true, true);
    b.add_tapered_segment(Vec3::new(0.0, 0.07, -0.18), Vec3::new(0.0, 0.07, 0.06), 0.035, 0.035, 8, tank_hi, tank_hi, true, true);
    // Body + wand
    b.add_box(Vec3::new(0.0, 0.03, 0.05), Vec3::new(0.06, 0.07, 0.24), metal);
    b.add_tapered_segment(Vec3::new(0.0, 0.03, 0.17), Vec3::new(0.0, 0.03, 0.70), 0.022, 0.018, 8, metal, metal, false, false);
    // Heat shroud with vents and brass nozzle
    b.add_tapered_segment(Vec3::new(0.0, 0.03, 0.48), Vec3::new(0.0, 0.03, 0.74), 0.042, 0.038, 8, metal, metal, true, true);
    for k in 0..4 {
        b.add_box(Vec3::new(0.0, 0.074, 0.52 + k as f32 * 0.05), Vec3::new(0.03, 0.008, 0.02), poly);
    }
    b.add_tapered_segment(Vec3::new(0.0, 0.03, 0.74), Vec3::new(0.0, 0.03, 0.80), 0.026, 0.016, 8, brass, brass, false, true);
    // Pilot light igniter (pinned under nozzle)
    b.add_box(Vec3::new(0.0, -0.015, 0.76), Vec3::new(0.018, 0.018, 0.04), brass);
    // Front handle
    b.add_box_transformed(Vec3::new(0.0, -0.05, 0.40), Vec3::new(0.035, 0.12, 0.04), Quat::from_rotation_x(-0.15), poly, 1.0, 0.8);
    // Fuel hose loop
    b.add_tapered_segment(Vec3::new(0.0, -0.06, 0.20), Vec3::new(0.0, -0.01, 0.30), 0.012, 0.012, 5, poly, poly, false, false);
    b.finish()
}

/// 22: M249-style light machine gun: box mag, bipod, carry handle, heavy barrel (muzzle z=+1.02).
fn build_weapon_m249() -> MeshData {
    let mut b = MeshBuilder::new();
    let metal = srgb(0.16, 0.17, 0.18);
    let hi = srgb(0.32, 0.33, 0.35);
    let poly = srgb(0.09, 0.09, 0.10);
    let pouch = srgb(0.30, 0.32, 0.22);
    b.add_box_transformed(Vec3::new(0.0, -0.06, -0.01), Vec3::new(0.045, 0.14, 0.065), Quat::from_rotation_x(0.25), poly, 1.05, 0.8);
    // Receiver + feed cover
    b.add_box(Vec3::new(0.0, 0.05, 0.13), Vec3::new(0.085, 0.12, 0.40), metal);
    b.add_box(Vec3::new(0.0, 0.125, 0.12), Vec3::new(0.08, 0.03, 0.22), hi);
    // Skeleton stock
    b.add_box(Vec3::new(0.0, 0.03, -0.22), Vec3::new(0.05, 0.10, 0.32), poly);
    b.add_box(Vec3::new(0.0, 0.00, -0.39), Vec3::new(0.055, 0.17, 0.03), poly);
    // Soft 200-round ammo pouch + belt link
    b.add_beveled_bag(Vec3::new(-0.01, -0.10, 0.15), Vec3::new(0.16, 0.16, 0.12), Quat::IDENTITY, pouch);
    b.add_box(Vec3::new(-0.045, 0.06, 0.15), Vec3::new(0.02, 0.03, 0.06), srgb(0.7, 0.55, 0.2));
    // Heat shield + heavy barrel + flash hider
    b.add_box(Vec3::new(0.0, 0.08, 0.42), Vec3::new(0.07, 0.03, 0.22), hi);
    b.add_tapered_segment(Vec3::new(0.0, 0.05, 0.33), Vec3::new(0.0, 0.05, 0.96), 0.026, 0.024, 8, metal, metal, false, false);
    b.add_tapered_segment(Vec3::new(0.0, 0.05, 0.95), Vec3::new(0.0, 0.05, 1.02), 0.03, 0.028, 8, hi, hi, true, true);
    // Carry handle
    b.add_box(Vec3::new(0.0, 0.15, 0.45), Vec3::new(0.02, 0.02, 0.14), poly);
    for z in [0.39_f32, 0.51] {
        b.add_box(Vec3::new(0.0, 0.115, z), Vec3::new(0.02, 0.05, 0.02), poly);
    }
    // Folded bipod legs under the barrel
    for sx in [-0.025_f32, 0.025] {
        b.add_tapered_segment(Vec3::new(sx, 0.02, 0.80), Vec3::new(sx * 1.4, -0.01, 0.56), 0.01, 0.01, 5, hi, hi, true, true);
    }
    b.finish()
}
