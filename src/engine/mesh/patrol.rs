use super::*;
use glam::vec3 as v;

// Torso and helmet inherit the squad tint. The mask has its own enamel colors.
const SEAL: [f32; 3] = [0.045, 0.055, 0.066];
const BRASS: [f32; 3] = [1., 0.48, 0.085];
const ICE: [f32; 3] = [0.10, 0.81, 0.95];

pub(super) fn body() -> MeshData {
    let mut b = MeshBuilder::new();
    let shell = [0.92, 0.95, 1.];
    let lining = [0.18, 0.22, 0.26];
    b.add_tapered_box(
        (0., 0.),
        -0.35,
        0.32,
        0.37,
        0.24,
        0.49,
        0.28,
        lining,
        [0.42; 3],
    );
    b.add_frustum(
        (0., 0.),
        0.27,
        0.39,
        0.195,
        0.16,
        10,
        0.,
        SEAL,
        lining,
        false,
        true,
    );
    // Three overlapping bands of chest armor, narrower near the waist.
    for i in 0..3 {
        let t = i as f32;
        b.add_beveled_bag(
            v(0., -0.105 + t * 0.135, 0.146),
            v(0.42 + 0.057 * t, 0.164, 0.125),
            Quat::from_rotation_x(-0.16),
            mul_rgb(shell, 0.53 + 0.22 * t),
        );
    }
    for s in [-1., 1.] {
        let rot = Quat::from_rotation_z(-s * 0.43);
        b.add_beveled_bag(v(0.286 * s, 0.235, 0.), v(0.235, 0.19, 0.34), rot, lining);
        b.add_beveled_bag(v(0.29 * s, 0.283, 0.), v(0.249, 0.162, 0.35), rot, shell);
        b.add_box_transformed(
            v(0.30 * s, 0.301, 0.),
            v(0.044, 0.16, 0.353),
            rot,
            BRASS,
            1.,
            0.66,
        );
        b.add_box(v(0.174 * s, -0.218, 0.142), v(0.115, 0.135, 0.094), lining);
        b.add_box(v(0.174 * s, -0.182, 0.193), v(0.12, 0.041, 0.02), shell);
        // Twin air cells with retaining bands
        let x = 0.119 * s;
        b.add_frustum(
            (x, -0.19),
            -0.18,
            0.31,
            0.091,
            0.086,
            8,
            0.,
            lining,
            shell,
            true,
            true,
        );
        for y in [-0.105, 0.203] {
            b.add_frustum(
                (x, -0.19),
                y,
                y + 0.042,
                0.095,
                0.095,
                8,
                0.,
                SEAL,
                SEAL,
                true,
                true,
            );
        }
    }
    b.add_box(v(0., 0.06, -0.25), v(0.122, 0.441, 0.08), lining);
    for y in [0.125, 0.17, 0.215] {
        b.add_box(v(0., y, -0.295), v(0.081, 0.021, 0.012), ICE);
    }
    b.add_box(v(0., -0.275, 0.), v(0.448, 0.084, 0.308), SEAL);
    b.add_box(v(0., -0.275, 0.163), v(0.10, 0.063, 0.03), shell);
    b.add_box(v(-0.104, 0.18, 0.207), v(0.13, 0.063, 0.027), SEAL);
    for x in [-0.14, -0.105, -0.07] {
        b.add_box(v(x, 0.18, 0.225), v(0.02, 0.032, 0.01), ICE);
    }
    b.finish()
}

pub(super) fn helmet() -> MeshData {
    let mut b = MeshBuilder::new();
    let crown = [0.97; 3];
    b.add_frustum(
        (0., -0.02),
        0.046,
        0.125,
        0.19,
        0.181,
        12,
        0.,
        [0.38; 3],
        crown,
        true,
        false,
    );
    b.add_frustum(
        (0., -0.02),
        0.125,
        0.208,
        0.181,
        0.095,
        12,
        0.,
        crown,
        crown,
        false,
        true,
    );
    b.add_beveled_bag(
        v(0., 0.085, 0.144),
        v(0.383, 0.064, 0.145),
        Quat::IDENTITY,
        [0.62; 3],
    );
    for s in [-1., 1.] {
        b.add_tapered_segment(
            v(0.13 * s, -0.013, -0.022),
            v(0.19 * s, -0.013, -0.022),
            0.098,
            0.082,
            8,
            SEAL,
            crown,
            true,
            true,
        );
        b.add_tapered_segment(
            v(0.19 * s, -0.013, -0.022),
            v(0.2 * s, -0.013, -0.022),
            0.054,
            0.054,
            8,
            BRASS,
            BRASS,
            false,
            true,
        );
    }
    b.add_box(v(0.118, 0.131, 0.125), v(0.075, 0.065, 0.111), SEAL);
    b.add_box(v(0.118, 0.131, 0.183), v(0.052, 0.035, 0.01), ICE);
    b.finish()
}

pub(super) fn mask() -> MeshData {
    let mut b = MeshBuilder::new();
    b.add_frustum(
        (0., 0.),
        -0.178,
        0.082,
        0.112,
        0.164,
        10,
        0.,
        SEAL,
        SEAL,
        true,
        true,
    );
    b.add_beveled_bag(
        v(0., 0.002, 0.117),
        v(0.325, 0.131, 0.139),
        Quat::IDENTITY,
        SEAL,
    );
    b.add_beveled_bag(
        v(0., 0.018, 0.136),
        v(0.31, 0.086, 0.115),
        Quat::IDENTITY,
        [0.018, 0.235, 0.333],
    );
    b.add_box(v(0., 0.041, 0.195), v(0.18, 0.009, 0.006), ICE);
    b.add_tapered_box(
        (0., 0.13),
        -0.159,
        -0.032,
        0.09,
        0.075,
        0.149,
        0.115,
        [0.08; 3],
        [0.32; 3],
    );
    for y in [-0.126, -0.102, -0.078] {
        b.add_box(v(0., y, 0.18), v(0.074, 0.015, 0.012), SEAL);
    }
    for s in [-1., 1.] {
        let front = v(s * 0.102, -0.099, 0.165);
        b.add_tapered_segment(
            v(s * 0.075, -0.076, 0.052),
            front,
            0.056,
            0.05,
            8,
            SEAL,
            BRASS,
            true,
            true,
        );
        b.add_tapered_segment(
            front,
            front + Vec3::Z * 0.016,
            0.036,
            0.032,
            8,
            SEAL,
            SEAL,
            false,
            true,
        );
    }
    b.finish()
}
