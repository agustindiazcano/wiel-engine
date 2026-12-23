//! Flat-shaded primitive builder of the city, vehicle and beast meshes: hard-edged boxes and
//! tapered segments with a top-to-bottom gradient, without baked occlusion.

pub use glam::{Quat, Vec3};

pub use super::builder::{hash2, lerp_rgb, mul_rgb, srgb};
pub use crate::types::{MeshData, Vertex, MAT_GLOW};

#[derive(Default)]
pub struct MeshBuilder {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u16>,
    part_id: i8,
    /// When true, new vertices are tagged MAT_GLOW (kept by `tag_material`).
    glow: bool,
}

impl MeshBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_part(&mut self, part_id: i8) {
        self.part_id = part_id;
    }

    pub fn set_glow(&mut self, glow: bool) {
        self.glow = glow;
    }

    pub fn finish(self) -> MeshData {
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

    pub fn push_vertex(&mut self, pos: Vec3, normal: Vec3, color: [f32; 3]) -> u16 {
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
    pub fn tri_flat(&mut self, a: Vec3, b: Vec3, c: Vec3, color: [f32; 3], hint_normal: Vec3) {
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
    pub fn quad_flat_vc(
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

    pub fn quad_flat(&mut self, p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, color: [f32; 3], hint_normal: Vec3) {
        self.quad_flat_vc(p0, p1, p2, p3, color, color, color, color, hint_normal);
    }

    /// Axis-aligned box with subtle top-bright / bottom-dark vertex shading.
    pub fn add_box_ao(
        &mut self,
        center: Vec3,
        size: Vec3,
        color: [f32; 3],
        top_mult: f32,
        bot_mult: f32,
    ) {
        self.add_box_transformed(center, size, Quat::IDENTITY, color, top_mult, bot_mult);
    }

    pub fn add_box(&mut self, center: Vec3, size: Vec3, color: [f32; 3]) {
        self.add_box_ao(center, size, color, 1.06, 0.78);
    }

    pub fn add_box_transformed(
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
    pub fn add_frustum(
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
    pub fn add_tapered_segment(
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

    /// Tapered low-poly box/limb frustum spanning y0..y1 around x/z center.
    pub fn add_tapered_box(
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

    /// Smooth-shaded ellipsoid. `color` receives the unit-sphere direction (local space).
    #[allow(clippy::too_many_arguments)]
    pub fn ellipsoid(
        &mut self,
        center: Vec3,
        radii: Vec3,
        rot: Quat,
        lat: usize,
        lon: usize,
        color: impl Fn(Vec3) -> [f32; 3],
    ) {
        let base = self.vertices.len() as u16;
        for i in 0..=lat {
            let th = std::f32::consts::PI * i as f32 / lat as f32;
            for j in 0..=lon {
                let ph = std::f32::consts::TAU * j as f32 / lon as f32;
                let u = Vec3::new(th.sin() * ph.cos(), th.cos(), th.sin() * ph.sin());
                let pos = center + rot * (u * radii);
                let n = rot * (u / radii);
                self.push_vertex(pos, n, color(u));
            }
        }
        let stride = (lon + 1) as u16;
        for i in 0..lat as u16 {
            for j in 0..lon as u16 {
                let a = base + i * stride + j;
                let b = a + stride;
                let c = b + 1;
                let d = a + 1;
                for [x, y, z] in [[a, b, c], [a, c, d]] {
                    let pa = Vec3::from(self.vertices[x as usize].position);
                    let pb = Vec3::from(self.vertices[y as usize].position);
                    let pc = Vec3::from(self.vertices[z as usize].position);
                    let fnrm = (pb - pa).cross(pc - pa);
                    if fnrm.length_squared() < 1e-12 {
                        continue;
                    }
                    let out = (pa + pb + pc) / 3.0 - center;
                    if fnrm.dot(out) >= 0.0 {
                        self.indices.extend_from_slice(&[x, y, z]);
                    } else {
                        self.indices.extend_from_slice(&[x, z, y]);
                    }
                }
            }
        }
    }

    /// Chain of tapered segments through `pts` (radius per point), alternating two colors.
    pub fn chain(&mut self, pts: &[(Vec3, f32)], sides: usize, c0: [f32; 3], c1: [f32; 3]) {
        for (i, w) in pts.windows(2).enumerate() {
            let (a, b) = if i % 2 == 0 { (c0, c1) } else { (c1, c0) };
            let last = i + 2 == pts.len();
            self.add_tapered_segment(w[0].0, w[1].0, w[0].1, w[1].1, sides, a, b, i == 0, last);
        }
    }

    /// Self-lit box.
    pub fn glow_box(&mut self, center: Vec3, size: Vec3, color: [f32; 3]) {
        self.set_glow(true);
        self.add_box_ao(center, size, color, 1.0, 1.0);
        self.set_glow(false);
    }

    /// Self-lit quad.
    pub fn glow_quad(&mut self, p: [Vec3; 4], color: [f32; 3], n: Vec3) {
        self.set_glow(true);
        self.quad_flat(p[0], p[1], p[2], p[3], color, n);
        self.set_glow(false);
    }
}

/// Sets the material of every vertex that is not self-lit.
pub fn tag_material(mut mesh: MeshData, mat_id: u8) -> MeshData {
    for v in &mut mesh.vertices {
        if v.color[3] != MAT_GLOW {
            v.color[3] = mat_id;
        }
    }
    mesh
}
