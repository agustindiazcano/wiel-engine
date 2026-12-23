//! GPU-animated creature rigs for the beast pipeline (`anim_beast.wgsl`).
//!
//! Every mesh faces +Z with its feet on y = 0. The part id range selects the
//! species animation in the shader, so one pipeline drives all rigs:
//! - 0..=15  theropods (raptor, rex)
//! - 16..=31 land squid
//! - 32..=47 humanoid machines (android, juggernaut)
//! - 48..=63 tentacled hunter-seeker
//! - 64..=79 six-legged siege walker
//!
//! Pivot coordinates used here are mirrored in `anim_beast.wgsl`; keep them in sync.
use crate::engine::mesh::flat::*;
use glam::vec3 as v;

impl MeshBuilder {
    /// Smooth-shaded ellipsoid. `color` receives the unit-sphere direction (local space).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn ellipsoid(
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
    fn chain(&mut self, pts: &[(Vec3, f32)], sides: usize, c0: [f32; 3], c1: [f32; 3]) {
        for (i, w) in pts.windows(2).enumerate() {
            let (a, b) = if i % 2 == 0 { (c0, c1) } else { (c1, c0) };
            let last = i + 2 == pts.len();
            self.add_tapered_segment(w[0].0, w[1].0, w[0].1, w[1].1, sides, a, b, i == 0, last);
        }
    }

    fn glow_box(&mut self, center: Vec3, size: Vec3, color: [f32; 3]) {
        self.set_glow(true);
        self.add_box_ao(center, size, color, 1.0, 1.0);
        self.set_glow(false);
    }
}

fn sphere(b: &mut MeshBuilder, c: Vec3, r: f32, col: [f32; 3]) {
    b.ellipsoid(c, Vec3::splat(r), Quat::IDENTITY, 5, 8, |_| col);
}

// ---------------------------------------------------------------------------
// Theropods (parts 0..=6). Hip pivot (+-0.2, 0.98, 0.0); tail pivots (0, 1.0, -0.42) and
// (0, 1.0, -1.25); neck pivot (0, 1.3, 0.72).
// ---------------------------------------------------------------------------

struct Thero {
    body_c: Vec3,
    body_r: Vec3,
    head_c: Vec3,
    head_r: Vec3,
    thigh_r: f32,
    tail_r: f32,
    arm_len: f32,
    hide: [f32; 3],
    belly: [f32; 3],
    stripe: [f32; 3],
    eye: [f32; 3],
    sickle: bool,
}

fn theropod(t: Thero) -> MeshData {
    let mut b = MeshBuilder::new();
    let Thero { hide, belly, stripe, .. } = t;
    let skin = move |u: Vec3| {
        let under = (-u.y * 1.6).clamp(0.0, 1.0);
        let band = ((u.z * 9.0).sin() * 0.5 + 0.5) * u.y.max(0.0);
        lerp_rgb(lerp_rgb(hide, stripe, band * 0.8), belly, under)
    };

    // 0: torso + neck
    b.set_part(0);
    b.ellipsoid(t.body_c, t.body_r, Quat::from_rotation_x(-0.10), 7, 12, skin);
    let neck0 = t.body_c + v(0., 0.10, t.body_r.z * 0.78);
    let neck1 = v(0., 1.30, 0.80);
    b.add_tapered_segment(neck0, neck1, t.body_r.x * 0.62, t.head_r.x * 0.78, 7, hide, hide, false, false);

    // 1: head with jaw, brow ridge and eyes
    b.set_part(1);
    b.ellipsoid(t.head_c, t.head_r, Quat::from_rotation_x(0.12), 6, 10, move |u| {
        lerp_rgb(hide, belly, (-u.y * 1.4).clamp(0.0, 1.0))
    });
    let jaw_c = t.head_c + v(0., -t.head_r.y * 0.72, t.head_r.z * 0.18);
    b.add_box_transformed(
        jaw_c,
        v(t.head_r.x * 1.45, t.head_r.y * 0.45, t.head_r.z * 1.5),
        Quat::from_rotation_x(0.22),
        belly,
        1.0,
        0.7,
    );
    // Teeth row
    let teeth = srgb(0.86, 0.82, 0.70);
    for k in 0..5 {
        for s in [-1.0_f32, 1.0] {
            let z = t.head_c.z + t.head_r.z * (0.05 + 0.17 * k as f32);
            let x = s * t.head_r.x * (0.62 - 0.07 * k as f32);
            let y = t.head_c.y - t.head_r.y * 0.48;
            b.add_tapered_segment(v(x, y, z), v(x, y - t.head_r.y * 0.30, z + 0.01), 0.018 * t.head_r.x / 0.13, 0.0, 3, teeth, teeth, false, false);
        }
    }
    for s in [-1.0_f32, 1.0] {
        let e = t.head_c + v(s * t.head_r.x * 0.78, t.head_r.y * 0.30, -t.head_r.z * 0.15);
        b.glow_box(e, Vec3::splat(t.head_r.x * 0.28), t.eye);
        b.add_box_transformed(
            e + v(0., t.head_r.y * 0.24, 0.0),
            v(t.head_r.x * 0.45, t.head_r.y * 0.16, t.head_r.z * 0.55),
            Quat::IDENTITY,
            stripe,
            1.0,
            0.8,
        );
    }

    // 2 / 3: legs (thigh, shin, metatarsus, toes, optional sickle claw)
    for (part, s) in [(2_i8, -1.0_f32), (3, 1.0)] {
        b.set_part(part);
        let hip = v(s * 0.20, 0.98, 0.0);
        let knee = v(s * 0.25, 0.58, 0.22);
        let ankle = v(s * 0.23, 0.20, -0.14);
        let ball = v(s * 0.23, 0.05, 0.05);
        b.ellipsoid(hip + v(0., -0.10, 0.04), v(t.thigh_r, t.thigh_r * 1.5, t.thigh_r * 1.2), Quat::from_rotation_x(0.45), 5, 8, skin);
        b.add_tapered_segment(hip, knee, t.thigh_r, t.thigh_r * 0.62, 7, hide, hide, false, false);
        b.add_tapered_segment(knee, ankle, t.thigh_r * 0.58, t.thigh_r * 0.36, 6, hide, stripe, true, false);
        b.add_tapered_segment(ankle, ball, t.thigh_r * 0.34, t.thigh_r * 0.28, 5, stripe, stripe, true, true);
        let claw = srgb(0.20, 0.18, 0.15);
        for toe in [-0.5_f32, 0.0, 0.5] {
            let tip = ball + v(toe * 0.12 * s.signum() * s, -0.03, 0.22 - toe.abs() * 0.06);
            b.add_tapered_segment(ball, tip, 0.035, 0.01, 4, stripe, claw, false, false);
        }
        if t.sickle {
            b.add_tapered_segment(ball + v(-s * 0.05, 0.04, 0.0), ball + v(-s * 0.06, 0.14, 0.13), 0.025, 0.0, 4, claw, claw, false, false);
        }
    }

    // 4 / 5: tail root and tip
    b.set_part(4);
    let r0 = v(0., 1.02, -0.36);
    let mid = v(0., 1.00, -1.25);
    b.add_tapered_segment(r0, mid, t.tail_r, t.tail_r * 0.55, 8, hide, hide, false, false);
    b.set_part(5);
    b.chain(
        &[(mid, t.tail_r * 0.56), (v(0., 0.98, -1.75), t.tail_r * 0.36), (v(0., 0.96, -2.25), 0.008)],
        7,
        hide,
        stripe,
    );

    // 6: forelimbs (tiny on the rex)
    b.set_part(6);
    for s in [-1.0_f32, 1.0] {
        let sh = t.body_c + v(s * t.body_r.x * 0.62, -0.02, t.body_r.z * 0.62);
        let el = sh + v(s * 0.05, -0.20 * t.arm_len, 0.10 * t.arm_len);
        let hand = el + v(0., -0.04 * t.arm_len, 0.17 * t.arm_len);
        b.add_tapered_segment(sh, el, 0.05, 0.035, 5, hide, hide, true, false);
        b.add_tapered_segment(el, hand, 0.035, 0.012, 4, hide, belly, false, false);
    }
    b.finish()
}

pub(super) fn raptor() -> MeshData {
    theropod(Thero {
        body_c: v(0., 1.06, 0.12),
        body_r: v(0.26, 0.29, 0.64),
        head_c: v(0., 1.42, 1.08),
        head_r: v(0.12, 0.12, 0.27),
        thigh_r: 0.13,
        tail_r: 0.20,
        arm_len: 1.0,
        hide: srgb(0.58, 0.52, 0.30),
        belly: srgb(0.84, 0.76, 0.56),
        stripe: srgb(0.26, 0.20, 0.12),
        eye: [1.0, 0.62, 0.05],
        sickle: true,
    })
}

pub(super) fn rex() -> MeshData {
    theropod(Thero {
        body_c: v(0., 1.12, 0.04),
        body_r: v(0.37, 0.41, 0.72),
        head_c: v(0., 1.42, 1.02),
        head_r: v(0.21, 0.24, 0.42),
        thigh_r: 0.21,
        tail_r: 0.30,
        arm_len: 0.55,
        hide: srgb(0.42, 0.46, 0.32),
        belly: srgb(0.70, 0.62, 0.48),
        stripe: srgb(0.16, 0.14, 0.10),
        eye: [1.0, 0.30, 0.04],
        sickle: false,
    })
}

// ---------------------------------------------------------------------------
// Land squid (parts 16..=27). Walking tentacle k (parts 18..=25) roots at angle
// k * PI/4 + PI/8 on a 0.32 m ring at y = 0.78. Hunting tentacles 26/27 root at (+-0.15, 0.95, 0.35).
// ---------------------------------------------------------------------------

pub(super) fn squid() -> MeshData {
    let mut b = MeshBuilder::new();
    let flesh = srgb(0.74, 0.24, 0.30);
    let pale = srgb(0.94, 0.72, 0.66);
    let dark = srgb(0.22, 0.05, 0.12);
    let mottled = move |u: Vec3| {
        let spots = ((u.x * 11.0).sin() * (u.y * 9.0).cos() * 0.5 + 0.5).powf(3.0);
        lerp_rgb(lerp_rgb(flesh, pale, (-u.z * 0.8).clamp(0.0, 1.0) * 0.5), dark, spots * 0.7)
    };

    b.set_part(16);
    // Mantle sweeping up and back, head bulb below it.
    b.ellipsoid(v(0., 1.62, -0.22), v(0.52, 0.98, 0.52), Quat::from_rotation_x(-0.42), 9, 12, mottled);
    b.ellipsoid(v(0., 0.98, 0.08), v(0.50, 0.38, 0.50), Quat::IDENTITY, 6, 12, mottled);
    for s in [-1.0_f32, 1.0] {
        let root = v(s * 0.22, 2.35, -0.72);
        b.tri_flat(root, root + v(s * 0.55, 0.30, -0.20), root + v(0., -0.55, 0.20), flesh, v(0., 0., -1.));
        b.tri_flat(root, root + v(0., -0.55, 0.20), root + v(s * 0.55, 0.30, -0.20), flesh, v(0., 0., 1.));
    }
    let cyan = [0.10, 0.85, 1.0];
    for k in 0..9 {
        let a = k as f32 * 0.71;
        let y = 1.25 + (k % 3) as f32 * 0.35;
        let p = v(a.sin() * 0.44, y, -0.22 + a.cos() * 0.40 - (y - 1.25) * 0.4);
        b.glow_box(p, Vec3::splat(0.07), cyan);
    }

    b.set_part(17);
    for s in [-1.0_f32, 1.0] {
        b.set_glow(true);
        b.ellipsoid(v(s * 0.43, 1.02, 0.26), Vec3::splat(0.13), Quat::IDENTITY, 4, 8, |u| {
            if u.z > 0.55 { [0.05, 0.02, 0.0] } else { [1.0, 0.78, 0.10] }
        });
        b.set_glow(false);
    }

    for k in 0..8 {
        b.set_part(18 + k as i8);
        let a = k as f32 * std::f32::consts::FRAC_PI_4 + std::f32::consts::FRAC_PI_8;
        let dir = v(a.cos(), 0., a.sin());
        let mut pts = Vec::with_capacity(7);
        for i in 0..7 {
            let t = i as f32 / 6.0;
            let r = 0.32 + 1.35 * t;
            let y = 0.78 * (1.0 - t).powf(1.6) + 0.05 + 0.10 * t.powi(4);
            pts.push((dir * r + Vec3::Y * y, 0.12 * (1.0 - t * 0.85)));
        }
        b.chain(&pts, 6, flesh, pale);
    }

    for (part, s) in [(26_i8, -1.0_f32), (27, 1.0)] {
        b.set_part(part);
        let mut pts = Vec::with_capacity(7);
        for i in 0..7 {
            let t = i as f32 / 6.0;
            pts.push((v(s * (0.15 + 0.12 * t), 0.95 - 0.35 * t, 0.35 + 1.9 * t), 0.07 * (1.0 - t * 0.5)));
        }
        b.chain(&pts, 5, flesh, dark);
        b.ellipsoid(v(s * 0.27, 0.58, 2.28), v(0.10, 0.07, 0.22), Quat::IDENTITY, 4, 6, |_| dark);
    }
    b.finish()
}

// ---------------------------------------------------------------------------
// Humanoid machines (parts 32..=37). Hips (+-0.11, 0.95, 0), knees y = 0.52,
// shoulders (+-0.25, 1.48, 0), elbows y = 1.20.
// ---------------------------------------------------------------------------

struct Frame {
    chest: Vec3,
    limb: f32,
    metal: [f32; 3],
    joint: [f32; 3],
    eye: [f32; 3],
    armored: bool,
}

fn machine_humanoid(f: Frame) -> MeshData {
    let mut b = MeshBuilder::new();
    let Frame { metal, joint, eye, .. } = f;
    let k = f.limb;

    b.set_part(32);
    b.add_box(v(0., 0.98, 0.), v(0.30, 0.14, 0.18) * if f.armored { 1.4 } else { 1.0 }, joint);
    // Exposed spine with vertebra rings and twin abdominal pistons.
    b.add_tapered_segment(v(0., 1.02, -0.02), v(0., 1.30, -0.03), 0.045, 0.045, 6, joint, metal, false, false);
    for i in 0..4 {
        b.add_frustum((0., -0.025), 1.05 + i as f32 * 0.065, 1.08 + i as f32 * 0.065, 0.07, 0.07, 6, 0., metal, metal, true, true);
    }
    for s in [-1.0_f32, 1.0] {
        b.add_tapered_segment(v(s * 0.09, 1.03, 0.05), v(s * 0.11, 1.28, 0.06), 0.022, 0.018, 5, metal, joint, true, true);
    }
    b.add_box_transformed(v(0., 1.41, 0.), f.chest, Quat::IDENTITY, metal, 1.10, 0.70);
    if f.armored {
        for s in [-1.0_f32, 1.0] {
            b.add_box_transformed(v(s * (f.chest.x * 0.5 + 0.06), 1.56, 0.), v(0.24, 0.16, 0.34), Quat::from_rotation_z(-s * 0.35), metal, 1.15, 0.65);
        }
        b.glow_box(v(0., 1.42, f.chest.z * 0.5 + 0.005), v(0.12, 0.06, 0.02), eye);
        for s in [-1.0_f32, 1.0] {
            b.glow_box(v(s * 0.14, 1.28, f.chest.z * 0.5 + 0.005), v(0.10, 0.025, 0.02), [eye[0] * 0.7, eye[1], eye[2]]);
        }
    } else {
        // Ribbed chest slats and a heart-light.
        for i in 0..3 {
            b.add_box(v(0., 1.33 + i as f32 * 0.08, f.chest.z * 0.5 + 0.01), v(f.chest.x * 0.86, 0.03, 0.02), joint);
        }
        b.glow_box(v(0.06, 1.47, f.chest.z * 0.5 + 0.01), Vec3::splat(0.05), eye);
    }
    b.add_tapered_segment(v(-0.27, 1.50, 0.), v(0.27, 1.50, 0.), 0.035, 0.035, 6, joint, joint, true, true);

    b.set_part(33);
    b.add_tapered_segment(v(0., 1.55, 0.), v(0., 1.66, 0.01), 0.035, 0.03, 6, joint, joint, false, false);
    if f.armored {
        b.add_box_transformed(v(0., 1.74, 0.02), v(0.20, 0.18, 0.24), Quat::IDENTITY, metal, 1.1, 0.7);
        b.glow_box(v(0., 1.75, 0.145), v(0.07, 0.07, 0.02), eye);
    } else {
        b.ellipsoid(v(0., 1.76, 0.01), v(0.11, 0.13, 0.13), Quat::IDENTITY, 6, 10, move |u| {
            lerp_rgb(metal, joint, (-u.y).clamp(0.0, 1.0) * 0.6)
        });
        b.add_box(v(0., 1.67, 0.07), v(0.12, 0.05, 0.08), joint);
        b.glow_box(v(0., 1.77, 0.118), v(0.17, 0.03, 0.03), eye);
    }

    for (part, s) in [(34_i8, -1.0_f32), (35, 1.0)] {
        b.set_part(part);
        let sh = v(s * 0.27, 1.48, 0.);
        let el = v(s * 0.29, 1.20, 0.);
        let wr = v(s * 0.29, 0.95, 0.06);
        sphere(&mut b, sh, 0.065 * k, joint);
        b.add_tapered_segment(sh, el, 0.045 * k, 0.038 * k, 6, metal, metal, false, false);
        sphere(&mut b, el, 0.045 * k, joint);
        b.add_tapered_segment(el, wr, 0.040 * k, 0.034 * k, 6, metal, joint, false, false);
        b.add_box(wr + v(0., -0.07, 0.01), v(0.06, 0.13, 0.09) * k.sqrt(), joint);
        if f.armored && part == 35 {
            // Forearm cannon with a hot muzzle.
            b.add_tapered_segment(el + v(0.05, -0.05, 0.02), el + v(0.05, -0.05, 0.40), 0.06, 0.05, 8, joint, metal, true, true);
            b.glow_box(el + v(0.05, -0.05, 0.41), v(0.05, 0.05, 0.02), eye);
        }
    }

    for (part, s) in [(36_i8, -1.0_f32), (37, 1.0)] {
        b.set_part(part);
        let hip = v(s * 0.11, 0.95, 0.);
        let knee = v(s * 0.12, 0.52, 0.02);
        let ank = v(s * 0.12, 0.09, 0.);
        b.add_tapered_segment(hip, knee, 0.060 * k, 0.050 * k, 6, metal, metal, false, false);
        sphere(&mut b, knee, 0.055 * k, joint);
        b.add_tapered_segment(knee, ank, 0.050 * k, 0.040 * k, 6, metal, joint, false, false);
        b.add_box(v(s * 0.12, 0.04, 0.06), v(0.10, 0.06, 0.25) * k.sqrt(), joint);
    }
    b.finish()
}

pub(super) fn android() -> MeshData {
    machine_humanoid(Frame {
        chest: v(0.40, 0.30, 0.20),
        limb: 1.0,
        metal: srgb(0.66, 0.68, 0.70),
        joint: srgb(0.10, 0.10, 0.12),
        eye: [1.0, 0.08, 0.04],
        armored: false,
    })
}

pub(super) fn juggernaut() -> MeshData {
    machine_humanoid(Frame {
        chest: v(0.60, 0.44, 0.36),
        limb: 1.75,
        metal: srgb(0.30, 0.31, 0.34),
        joint: srgb(0.08, 0.08, 0.09),
        eye: [1.0, 0.20, 0.02],
        armored: true,
    })
}

// ---------------------------------------------------------------------------
// Hunter-seeker (parts 48..=57). Body centered at (0, 1.7, 0.1); tentacle k (parts 50..=57)
// roots on a 0.28 m ring at z = -0.5 and trails toward -Z for 2.6 m.
// ---------------------------------------------------------------------------

pub(super) fn sentinel() -> MeshData {
    let mut b = MeshBuilder::new();
    let shell = srgb(0.20, 0.21, 0.23);
    let plate = srgb(0.36, 0.37, 0.40);
    let joint = srgb(0.07, 0.07, 0.08);

    b.set_part(48);
    b.ellipsoid(v(0., 1.7, 0.1), v(0.46, 0.42, 0.74), Quat::IDENTITY, 8, 12, move |u| {
        let seam = ((u.z * 7.0).sin().abs() < 0.12) as i32 as f32;
        lerp_rgb(lerp_rgb(shell, plate, u.y.max(0.0)), joint, seam * 0.8)
    });
    // Mandible claws in front of the eye cluster.
    for k in 0..4 {
        let a = k as f32 * std::f32::consts::FRAC_PI_2 + std::f32::consts::FRAC_PI_4;
        let root = v(a.cos() * 0.24, 1.7 + a.sin() * 0.22, 0.70);
        let mid = root + v(a.cos() * 0.16, a.sin() * 0.16, 0.30);
        let tip = mid + v(-a.cos() * 0.10, -a.sin() * 0.10, 0.22);
        b.add_tapered_segment(root, mid, 0.045, 0.035, 5, plate, joint, true, false);
        b.add_tapered_segment(mid, tip, 0.035, 0.0, 4, joint, plate, false, false);
    }

    b.set_part(49);
    let red = [1.0, 0.06, 0.03];
    for (x, y, s) in [
        (0.0_f32, 0.0_f32, 0.11_f32),
        (-0.17, 0.08, 0.07),
        (0.17, 0.08, 0.07),
        (-0.15, -0.12, 0.06),
        (0.15, -0.12, 0.06),
        (0.0, 0.18, 0.05),
        (-0.27, -0.02, 0.045),
        (0.27, -0.02, 0.045),
    ] {
        b.set_glow(true);
        b.ellipsoid(v(x, 1.7 + y, 0.74 - (x * x + y * y) * 0.8), Vec3::splat(s), Quat::IDENTITY, 3, 6, |_| red);
        b.set_glow(false);
    }

    for k in 0..8 {
        b.set_part(50 + k as i8);
        let a = k as f32 * std::f32::consts::FRAC_PI_4;
        let ring = v(a.cos(), a.sin(), 0.);
        let root = v(0., 1.7, -0.5) + ring * 0.28;
        let mut pts = Vec::with_capacity(9);
        for i in 0..9 {
            let t = i as f32 / 8.0;
            let p = root + ring * (0.55 * t) + v(0., -0.55 * t.powf(1.5), -2.6 * t);
            pts.push((p, 0.075 * (1.0 - t * 0.8)));
        }
        b.chain(&pts, 5, plate, joint);
    }
    b.finish()
}

// ---------------------------------------------------------------------------
// Siege walker (parts 64..=70). Leg k (parts 65..=70) hips at (cos t * 0.9, 2.5, sin t * 1.1).
// ---------------------------------------------------------------------------

pub const WALKER_LEG_ANGLES: [f32; 6] = [-0.9, 0.0, 0.9, std::f32::consts::PI + 0.9, std::f32::consts::PI, std::f32::consts::PI - 0.9];

pub(super) fn walker() -> MeshData {
    let mut b = MeshBuilder::new();
    let hull = srgb(0.24, 0.25, 0.27);
    let plate = srgb(0.40, 0.40, 0.42);
    let joint = srgb(0.07, 0.07, 0.08);
    let red = [1.0, 0.07, 0.02];

    b.set_part(64);
    b.ellipsoid(v(0., 2.62, -0.1), v(1.05, 0.58, 1.35), Quat::IDENTITY, 8, 14, move |u| {
        lerp_rgb(joint, hull, (u.y * 1.4 + 0.6).clamp(0.0, 1.0))
    });
    b.add_box_transformed(v(0., 3.12, -0.15), v(1.45, 0.22, 1.9), Quat::IDENTITY, plate, 1.12, 0.7);
    b.add_box_transformed(v(0., 2.70, 1.25), v(0.86, 0.62, 0.55), Quat::from_rotation_x(0.12), hull, 1.1, 0.7);
    for (x, y, s) in [(0.0_f32, 0.0_f32, 0.13_f32), (-0.25, 0.08, 0.08), (0.25, 0.08, 0.08), (-0.2, -0.14, 0.06), (0.2, -0.14, 0.06)] {
        b.set_glow(true);
        b.ellipsoid(v(x, 2.74 + y, 1.54), Vec3::splat(s), Quat::IDENTITY, 3, 6, |_| red);
        b.set_glow(false);
    }
    for s in [-1.0_f32, 1.0] {
        b.add_tapered_segment(v(s * 0.38, 2.38, 1.2), v(s * 0.38, 2.38, 2.35), 0.10, 0.08, 8, joint, plate, true, true);
        b.glow_box(v(s * 0.38, 2.38, 2.36), v(0.09, 0.09, 0.03), red);
    }
    b.glow_box(v(0., 2.30, -1.42), v(0.5, 0.12, 0.05), [1.0, 0.25, 0.05]);

    for (k, &a) in WALKER_LEG_ANGLES.iter().enumerate() {
        b.set_part(65 + k as i8);
        let d = v(a.cos(), 0., a.sin());
        let hip = v(d.x * 0.9, 2.5, d.z * 1.1);
        let knee = v(d.x * 2.2, 3.45, d.z * 2.4);
        let foot = v(d.x * 3.25, 0.0, d.z * 3.45);
        sphere(&mut b, hip, 0.24, joint);
        b.add_tapered_segment(hip, knee, 0.18, 0.13, 7, plate, hull, false, false);
        sphere(&mut b, knee, 0.17, joint);
        b.glow_box(knee + v(0., 0.16, 0.), Vec3::splat(0.07), red);
        let shin = knee.lerp(foot, 0.82);
        b.add_tapered_segment(knee, shin, 0.13, 0.09, 7, hull, plate, false, false);
        b.add_tapered_segment(shin, foot, 0.09, 0.02, 6, plate, joint, false, false);
    }
    b.finish()
}
