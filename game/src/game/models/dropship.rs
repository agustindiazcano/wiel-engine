//! 14: UD-4 style armored VTOL dropship (~15 m, nose +Z, gear on y = 0, rear ramp at -Z).
//! Engine and ramp positions are shared with `game::cinematic` (nacelles at x = +-5.1).

use glam::{Quat, Vec3};

use toaster_engine::mesh::builder::*;
use toaster_engine::types::*;

pub fn build() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let hull = srgb(0.60, 0.62, 0.56);
    let dark = srgb(0.40, 0.42, 0.39);
    let panel = srgb(0.52, 0.54, 0.49);
    let engine = srgb(0.36, 0.36, 0.37);
    let stripe = srgb(0.82, 0.64, 0.20);
    let soot = srgb(0.14, 0.13, 0.13);
    let glow = [1.0, 0.62, 0.25];

    // Fuselage: one continuous armored loft, open at the rear bay
    b.loft(
        &[
            rz(0.0, 2.85, -4.95, 1.86, 1.42, hull).p(5.0),
            rz(0.0, 2.80, -4.40, 2.02, 1.50, hull).p(5.0),
            rz(0.0, 2.75, -1.00, 2.08, 1.55, hull).p(5.0),
            rz(0.0, 2.72, 2.40, 2.00, 1.48, hull).p(4.6),
            rz(0.0, 2.62, 4.20, 1.70, 1.28, hull).p(4.2),
            rz(0.0, 2.45, 5.60, 1.18, 0.92, hull).p(3.8),
            rz(0.0, 2.28, 6.90, 0.66, 0.56, hull).p(3.4),
            rz(0.0, 2.20, 7.45, 0.34, 0.30, hull).p(3.0),
            rz(0.0, 2.18, 7.60, 0.10, 0.10, hull),
        ],
        32,
        false,
        true,
    );
    // Rear bay: dark interior with ribs, bench seats and light strips
    b.mat(MAT_PLAIN);
    b.quad([v3(-1.7, 1.5, -3.2), v3(1.7, 1.5, -3.2), v3(1.7, 4.1, -3.2), v3(-1.7, 4.1, -3.2)], mul_rgb(dark, 0.35), -Vec3::Z);
    b.quad([v3(-1.75, 1.46, -4.95), v3(1.75, 1.46, -4.95), v3(1.75, 1.46, -3.2), v3(-1.75, 1.46, -3.2)], mul_rgb(dark, 0.6), Vec3::Y);
    for s in [-1.0f32, 1.0] {
        b.quad([v3(s * 1.72, 1.4, -4.95), v3(s * 1.72, 1.4, -3.2), v3(s * 1.72, 4.1, -3.2), v3(s * 1.72, 4.1, -4.95)], mul_rgb(dark, 0.5), v3(-s, 0.0, 0.0));
        b.rbox(v3(s * 1.45, 1.90, -4.05), v3(0.42, 0.10, 1.60), 0.03, srgb(0.40, 0.22, 0.14));
        b.bx(v3(s * 1.05, 4.02, -4.05), v3(0.12, 0.05, 1.60), [1.0, 0.90, 0.70]);
    }
    b.quad([v3(-1.75, 4.10, -4.95), v3(1.75, 4.10, -4.95), v3(1.75, 4.10, -3.2), v3(-1.75, 4.10, -3.2)], mul_rgb(dark, 0.4), -Vec3::Y);

    // Door frame, ramp with treads and hydraulics
    b.mat(MAT_PAINT);
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 1.84, 2.75, -5.00), v3(0.22, 2.80, 0.22), 0.05, dark);
    }
    b.rbox(v3(0.0, 4.18, -5.00), v3(3.80, 0.24, 0.22), 0.05, dark);
    let (r0, r1) = (v3(0.0, 1.42, -4.98), v3(0.0, 0.06, -7.60));
    let d = r1 - r0;
    let q = Quat::from_rotation_arc(-Vec3::Z, d.normalize());
    b.rbox_rot((r0 + r1) * 0.5, v3(3.40, 0.12, d.length()), q, 0.03, panel);
    b.mat(MAT_GUNMETAL);
    for k in 0..9 {
        b.rbox_rot(r0 + d * ((k as f32 + 0.6) / 9.4) + v3(0.0, 0.075, -0.03), v3(2.90, 0.03, 0.07), q, 0.01, dark);
    }
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(s * 1.62, 3.30, -5.00), v3(s * 1.62, 1.86, -5.85), 0.060, 0.060, 10, engine);
        b.cyl(v3(s * 1.62, 1.86, -5.85), v3(s * 1.62, 0.84, -6.45), 0.035, 0.035, 10, srgb(0.75, 0.75, 0.76));
        b.mat(MAT_PAINT);
        b.rbox_rot((r0 + r1) * 0.5 + v3(s * 1.63, 0.075, 0.0), v3(0.12, 0.02, d.length() * 0.96), q, 0.005, stripe);
        b.mat(MAT_GUNMETAL);
    }

    // Tandem cockpit canopy: faceted glass between frames
    let glass = srgb(0.20, 0.26, 0.28);
    for (z0, y0, z1, y1, w) in [(3.10f32, 4.22f32, 4.55f32, 3.82f32, 0.74f32), (4.70, 3.76, 6.15, 3.12, 0.58)] {
        b.mat(MAT_GUNMETAL);
        b.loft(&[rz(0.0, y0 - 0.34, z0, w * 0.86, 0.46, glass).p(3.2), rz(0.0, y0 - 0.28, z0 + 0.45, w, 0.60, glass).p(3.2), rz(0.0, y1 - 0.34, z1 - 0.20, w * 0.90, 0.46, glass).p(3.2), rz(0.0, y1 - 0.56, z1 + 0.12, w * 0.62, 0.22, glass).p(3.2)], 18, true, true);
        b.mat(MAT_PAINT);
        for t in [0.02f32, 0.38, 0.74] {
            let z = z0 + (z1 - z0) * t;
            let y = y0 - 0.32 + (y1 - y0) * t;
            b.loft(&[rz(0.0, y, z - 0.035, w * 1.03, 0.60, dark).p(3.2), rz(0.0, y, z + 0.035, w * 1.03, 0.60, dark).p(3.2)], 18, true, true);
        }
        b.rbox_rot(v3(0.0, (y0 + y1) * 0.5 + 0.20, (z0 + z1) * 0.5), v3(0.07, 0.07, z1 - z0), Quat::from_rotation_x((y0 - y1).atan2(z1 - z0)), 0.02, dark);
    }

    // Dorsal spine: intakes, vents, antenna farm
    b.loft(&[rz(0.0, 4.20, -4.60, 0.90, 0.34, panel).p(4.0), rz(0.0, 4.32, -3.60, 1.10, 0.44, panel).p(4.0), rz(0.0, 4.30, 1.20, 1.00, 0.42, panel).p(4.0), rz(0.0, 4.10, 2.90, 0.70, 0.30, panel).p(4.0)], 18, true, true);
    b.mat(MAT_PLAIN);
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 0.55, 4.62, 1.10), v3(0.55, 0.30, 0.90), 0.05, soot);
        for k in 0..5 {
            b.rbox_rot(v3(s * 0.55, 4.74, -2.60 + k as f32 * 0.34), v3(0.62, 0.05, 0.22), Quat::from_rotation_x(0.45), 0.01, soot);
        }
    }
    b.mat(MAT_PAINT);
    b.cyl(v3(0.3, 4.70, -1.8), v3(0.3, 5.60, -2.0), 0.018, 0.010, 6, dark);
    b.cyl(v3(-0.4, 4.70, 0.2), v3(-0.4, 5.30, 0.1), 0.018, 0.010, 6, dark);
    b.blob(v3(0.0, 4.78, -0.7), v3(0.30, 0.20, 0.42), 2.2, Quat::IDENTITY, 14, hull);

    // Flank armor panels, hazard chevrons, grab rails, running lights
    for s in [-1.0f32, 1.0] {
        for (z, w, h) in [(-3.55f32, 1.50f32, 1.55f32), (-1.85, 1.60, 1.75), (1.55, 1.40, 1.60)] {
            b.rbox(v3(s * 2.06, 2.70, z), v3(0.10, h, w), 0.03, panel);
            for (dy, dz) in [(-0.42f32, -0.42f32), (0.42, -0.42), (-0.42, 0.42), (0.42, 0.42)] {
                let p = v3(s * 2.10, 2.70 + dy * h, z + dz * w);
                b.cyl(p, p + v3(s * 0.025, 0.0, 0.0), 0.030, 0.024, 6, dark);
            }
        }
        b.rbox(v3(s * 2.12, 3.38, -2.70), v3(0.02, 0.12, 3.10), 0.004, stripe);
        for k in 0..6 {
            b.bx_rot(v3(s * 2.118, 1.86, -4.10 + k as f32 * 0.26), v3(0.02, 0.24, 0.10), Quat::from_rotation_x(0.6), if k % 2 == 0 { stripe } else { soot });
        }
        b.mat(MAT_PLAIN);
        b.blob(v3(s * 1.98, 3.90, 2.20), v3(0.07, 0.07, 0.12), 2.0, Quat::IDENTITY, 8, if s > 0.0 { srgb(0.95, 0.20, 0.15) } else { srgb(0.20, 0.90, 0.35) });
        b.mat(MAT_PAINT);

        // Anhedral stub wing with folded missile racks
        let wing = |x: f32, y: f32, z0: f32, z1: f32, t: f32| Ring { c: v3(s * x, y, (z0 + z1) * 0.5), u: Vec3::Z * ((z1 - z0) * 0.5), v: Vec3::Y * t, p: 3.0, col: hull };
        b.loft(&[wing(1.80, 3.32, -2.60, 1.60, 0.24), wing(2.90, 3.24, -2.30, 1.20, 0.19), wing(4.40, 3.10, -1.90, 0.75, 0.15)], 18, true, true);
        b.rbox(v3(s * 3.35, 3.02, 1.05), v3(0.9, 0.05, 0.30), 0.015, stripe);

        // VTOL nacelle: intake lip, fan disc, banded casing, exhaust petals
        let c = v3(s * 5.1, 3.0, -0.6);
        let ring = |z: f32, r: f32, col: Rgb| rz(c.x, c.y, c.z + z, r, r, col);
        b.loft(&[ring(2.15, 0.70, soot), ring(2.52, 0.76, engine), ring(2.62, 0.84, engine), ring(2.52, 0.95, engine), ring(1.60, 1.02, hull), ring(0.20, 1.04, hull), ring(-1.40, 0.98, hull), ring(-2.30, 0.84, engine), ring(-2.80, 0.72, engine), ring(-2.80, 0.62, soot), ring(-2.40, 0.52, glow)], 28, false, false);
        b.mat(MAT_GUNMETAL);
        for k in 0..14 {
            let a = k as f32 / 14.0 * std::f32::consts::TAU;
            let dir = v3(a.cos(), a.sin(), 0.0);
            b.quad([c + v3(0.0, 0.0, 2.20) + dir * 0.16, c + v3(0.0, 0.0, 2.12) + dir * 0.74, c + v3(0.0, 0.0, 2.24) + Quat::from_rotation_z(0.36) * dir * 0.74, c + v3(0.0, 0.0, 2.26) + Quat::from_rotation_z(0.36) * dir * 0.16], engine, Vec3::Z);
        }
        b.loft(&[ring(2.10, 0.24, engine), ring(2.36, 0.20, engine), ring(2.52, 0.03, stripe)], 14, false, true);
        b.cyl(c + v3(0.0, 0.0, 2.02), c + v3(0.0, 0.0, 2.06), 0.72, 0.72, 20, soot);
        b.cyl(c - v3(0.0, 0.0, 2.42), c - v3(0.0, 0.0, 2.38), 0.54, 0.54, 20, glow);
        b.mat(MAT_PAINT);
        for z in [-1.0f32, 0.9] {
            b.cyl(c + v3(0.0, 0.0, z), c + v3(0.0, 0.0, z + 0.14), 1.06, 1.06, 28, panel);
        }
        // Ventral thrust nozzle
        let vz = c.z + 0.6;
        b.loft(&[ry(c.x, 2.20, vz, 0.74, 0.74, engine), ry(c.x, 1.98, vz, 0.66, 0.66, engine), ry(c.x, 1.86, vz, 0.60, 0.60, soot), ry(c.x, 1.86, vz, 0.52, 0.52, soot), ry(c.x, 1.98, vz, 0.44, 0.44, glow)], 20, false, true);
        // Rocket pod with tubes
        let p = c + v3(-s * 0.95, -0.92, 0.9);
        b.rbox(p + v3(0.0, 0.42, 0.0), v3(0.14, 0.50, 0.90), 0.03, dark);
        b.loft(&[rz(p.x, p.y, p.z - 1.0, 0.18, 0.18, dark), rz(p.x, p.y, p.z - 0.85, 0.27, 0.27, dark), rz(p.x, p.y, p.z + 1.0, 0.27, 0.27, dark)], 16, true, true);
        b.mat(MAT_PLAIN);
        for k in 0..7 {
            let a = k as f32 / 6.0 * std::f32::consts::TAU;
            let o = if k == 6 { Vec3::ZERO } else { v3(a.cos(), a.sin(), 0.0) * 0.17 };
            b.cyl(p + o + v3(0.0, 0.0, 1.0), p + o + v3(0.0, 0.0, 1.015), 0.058, 0.058, 10, soot);
            b.cyl(p + o + v3(0.0, 0.0, 1.01), p + o + v3(0.0, 0.0, 1.06), 0.036, 0.004, 8, srgb(0.72, 0.20, 0.14));
        }
        b.mat(MAT_PAINT);

        // Canted twin tails with rudder line
        let tail = |t: f32, z0: f32, z1: f32| Ring { c: v3(s * (1.25 + t * 0.62), 4.20 + t * 1.75, (z0 + z1) * 0.5), u: Vec3::Z * ((z1 - z0) * 0.5), v: Vec3::X * (0.11 - 0.05 * t), p: 2.6, col: hull };
        b.loft(&[tail(0.0, -5.30, -2.90), tail(0.5, -5.45, -3.70), tail(1.0, -5.60, -4.45)], 14, true, true);
        b.rbox_rot(v3(s * 1.80, 5.72, -5.02), v3(0.16, 0.26, 1.02), Quat::from_rotation_z(-s * 0.34), 0.02, stripe);

        // Landing gear: oleo struts, drag links, articulated pads, bay doors
        for (x, z) in [(1.60f32, 3.0f32), (1.70, -3.6)] {
            b.mat(MAT_GUNMETAL);
            b.cyl(v3(s * x, 1.65, z), v3(s * x, 0.72, z), 0.130, 0.130, 12, engine);
            b.cyl(v3(s * x, 0.72, z), v3(s * x, 0.14, z), 0.080, 0.080, 12, srgb(0.74, 0.74, 0.75));
            b.cyl(v3(s * x, 0.60, z + 0.10), v3(s * x, 1.45, z + 0.80), 0.050, 0.050, 8, engine);
            b.mat(MAT_PAINT);
            b.loft(&[ry(s * x, 0.18, z, 0.18, 0.24, dark).p(3.0), ry(s * x, 0.10, z, 0.40, 0.54, dark).p(3.0), ry(s * x, 0.0, z, 0.42, 0.56, dark).p(3.0)], 16, true, true);
            b.rbox_rot(v3(s * (x + 0.40), 1.20, z), v3(0.05, 0.70, 1.10), Quat::from_rotation_z(s * 0.35), 0.015, panel);
        }
    }

    // Chin turret: ball mount with a rotary cannon
    b.blob(v3(0.0, 1.48, 5.75), v3(0.42, 0.36, 0.46), 2.4, Quat::IDENTITY, 18, dark);
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 1.34, 6.05), v3(0.0, 1.30, 6.65), 0.17, 0.17, 14, engine);
    for k in 0..6 {
        let a = k as f32 / 6.0 * std::f32::consts::TAU;
        let o = v3(a.cos(), a.sin(), 0.0) * 0.085;
        b.cyl(v3(0.0, 1.30, 6.60) + o, v3(0.0, 1.24, 8.10) + o, 0.030, 0.030, 8, srgb(0.28, 0.28, 0.30));
    }
    for z in [7.1f32, 7.9] {
        b.cyl(v3(0.0, 1.30 - (z - 6.6) * 0.04, z), v3(0.0, 1.30 - (z - 6.6) * 0.04, z + 0.06), 0.125, 0.125, 14, engine);
    }
    // Belly keel and exhaust-stained underside
    b.mat(MAT_PAINT);
    b.loft(&[rz(0.0, 1.30, -4.70, 1.20, 0.18, dark).p(4.0), rz(0.0, 1.22, -3.20, 1.45, 0.28, dark).p(4.0), rz(0.0, 1.22, 2.60, 1.35, 0.28, dark).p(4.0), rz(0.0, 1.42, 4.40, 0.80, 0.18, dark).p(4.0)], 18, true, true);
    let m = Mark::start();
    b.paint(m, |p, _, c| {
        let streak = smooth(0.50, 0.75, fbm3(v3(p.x * 1.2, p.y * 1.2, p.z * 0.22), 4));
        let low = smooth(2.2, 1.0, p.y) * 0.35;
        if c == glow { c } else { mul_rgb(c, 1.0 - 0.38 * streak - low) }
    });
    b.finish()
}
