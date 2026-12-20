use super::*;
use glam::vec3 as v;

const CARBON: [f32; 3] = [0.027, 0.038, 0.049];
const SLATE: [f32; 3] = [0.105, 0.15, 0.18];
const CERAMIC: [f32; 3] = [0.58, 0.61, 0.54];

// Purely visual shells in grip space. Keep +Z endpoints aligned with WeaponKind::muzzle_local.
fn core(y: f32, end: f32, back: f32, accent: [f32; 3], bands: usize) -> MeshBuilder {
    let mut b = MeshBuilder::new();
    let length = end - back;
    b.add_tapered_box(
        (0., -0.016),
        -0.147,
        y,
        0.071,
        0.085,
        0.078,
        0.125,
        CARBON,
        SLATE,
    );
    b.add_tapered_segment(
        v(0., y, back),
        v(0., y, end),
        0.058,
        0.032,
        8,
        CARBON,
        SLATE,
        true,
        true,
    );
    let mid = back + length * 0.35;
    b.add_beveled_bag(
        v(0., y, mid),
        v(length * 0.68, 0.127, 0.127),
        Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        SLATE,
    );
    for s in [-1., 1.] {
        b.add_beveled_bag(
            v(s * 0.061, y + 0.013, mid),
            v(length * 0.53, 0.089, 0.027),
            Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
            CERAMIC,
        );
        b.add_box(
            v(s * 0.076, y + 0.008, mid),
            v(0.009, 0.018, length * 0.34),
            CARBON,
        );
        b.add_box(
            v(s * 0.081, y + 0.008, mid),
            v(0.006, 0.01, length * 0.28),
            accent,
        );
    }
    for i in 0..bands {
        let z = end - length * (0.07 + 0.255 * i as f32 / bands as f32);
        b.add_tapered_segment(
            v(0., y, z - 0.019),
            v(0., y, z),
            0.053,
            0.048,
            8,
            SLATE,
            accent,
            true,
            true,
        );
    }
    // Raised spine with colored diagnostic ticks visible in first person.
    b.add_box(
        v(0., y + 0.064, mid),
        v(0.069, 0.024, length * 0.53),
        CARBON,
    );
    for i in 0..4 {
        b.add_box(
            v(0., y + 0.077, back + length * (0.16 + i as f32 * 0.05)),
            v(0.051, 0.006, 0.018_f32.min(length * 0.032)),
            accent,
        );
    }
    b
}

pub(super) fn spark() -> MeshData {
    let mut b = core(0.035, 0.21, -0.075, [0.04, 0.94, 0.74], 3);
    b.add_beveled_bag(
        v(0., 0.002, 0.122),
        v(0.105, 0.108, 0.09),
        Quat::IDENTITY,
        [0.16, 0.34, 0.37],
    );
    b.finish()
}
pub(super) fn relay() -> MeshData {
    let mut b = core(0.05, 0.47, -0.158, [0.69, 0.21, 0.95], 4);
    for s in [-1., 1.] {
        b.add_tapered_segment(
            v(0.06 * s, -0.041, 0.068),
            v(0.06 * s, -0.041, 0.29),
            0.049,
            0.043,
            6,
            [0.32, 0.12, 0.58],
            CARBON,
            true,
            true,
        );
    }
    b.finish()
}
pub(super) fn arc() -> MeshData {
    let mut b = core(0.065, 0.93, -0.255, ICE, 6);
    for s in [-1., 1.] {
        let x = s * 0.059;
        b.add_tapered_segment(
            v(x, 0.06, 0.42),
            v(x, 0.085, 0.85),
            0.049,
            0.018,
            5,
            CERAMIC,
            SLATE,
            true,
            true,
        );
        b.add_box(v(s * 0.048, 0.156, 0.085), v(0.016, 0.089, 0.052), CARBON);
    }
    b.add_box(v(0., 0.204, 0.085), v(0.11, 0.014, 0.052), SLATE);
    b.add_box(v(0., 0.137, 0.06), v(0.024, 0.012, 0.013), ICE);
    b.finish()
}
const ICE: [f32; 3] = [0.02, 0.82, 1.];

pub(super) fn flare() -> MeshData {
    let ember = [1., 0.22, 0.025];
    let mut b = core(0.03, 0.82, -0.23, ember, 7);
    for s in [-1., 1.] {
        let x = s * 0.093;
        b.add_tapered_segment(
            v(x, 0.015, -0.157),
            v(x, 0.015, 0.277),
            0.074,
            0.078,
            10,
            ember,
            [0.52, 0.062, 0.014],
            true,
            true,
        );
        for z in [-0.15, 0.126, 0.232] {
            b.add_tapered_segment(
                v(x, 0.015, z),
                v(x, 0.015, z + 0.034),
                0.081,
                0.081,
                10,
                CARBON,
                SLATE,
                true,
                true,
            );
        }
    }
    b.add_tapered_segment(
        v(0., 0.03, 0.686),
        v(0., 0.03, 0.801),
        0.065,
        0.092,
        10,
        SLATE,
        ember,
        true,
        true,
    );
    b.finish()
}
pub(super) fn storm() -> MeshData {
    let gold = [1., 0.62, 0.02];
    let mut b = core(0.05, 1.03, -0.28, gold, 9);
    b.add_beveled_bag(
        v(0., -0.083, 0.242),
        v(0.278, 0.215, 0.317),
        Quat::IDENTITY,
        SLATE,
    );
    for s in [-1., 1.] {
        b.add_box(
            v(s * 0.094, 0.055, 0.272),
            v(0.067, 0.147, 0.55),
            [0.36, 0.32, 0.144],
        );
        for i in 0..5 {
            b.add_box_transformed(
                v(s * 0.096, 0.131, 0.044 + i as f32 * 0.06),
                v(0.064, 0.012, 0.027),
                Quat::from_rotation_y(0.32 * s),
                gold,
                1.,
                1.,
            );
        }
    }
    b.finish()
}
