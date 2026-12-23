//! Zombie with GPU skinning part ids: 0 torso, 1 head, 2/3 upper arms (+X / -X), 4/5 thighs,
//! 6/7 shins, 8/9 forearms. Pivots must match `shaders/anim_zombie.wgsl`.

use glam::{Mat4, Quat};

use toaster_engine::mesh::builder::*;
use toaster_engine::types::*;

pub fn build(lod: u8) -> MeshData {
    let mut b = MeshBuilder::with_lod(MAT_SKIN, lod);
    let skin = srgb(0.62, 0.64, 0.55);
    let gore = srgb(0.42, 0.09, 0.07);
    let shirt = srgb(0.46, 0.45, 0.42);
    let jeans = srgb(0.33, 0.35, 0.38);
    let bone = srgb(0.80, 0.76, 0.64);

    // --- Torso: gaunt trunk under a torn shirt; the left flank is ripped open to the ribs.
    b.part(0);
    b.loft(
        &[
            ry(0.0, 0.93, 0.0, 0.120, 0.090, skin),
            ry(0.0, 1.05, 0.0, 0.112, 0.082, skin),
            ry(0.0, 1.18, 0.0, 0.136, 0.100, skin),
            ry(0.0, 1.32, -0.006, 0.156, 0.108, skin),
            ry(0.0, 1.41, -0.014, 0.142, 0.088, skin),
            ry(0.0, 1.455, -0.010, 0.080, 0.068, skin),
            ry(0.0, 1.50, 0.008, 0.052, 0.054, skin),
        ],
        16,
        true,
        true,
    );
    let m = b.mark();
    b.mat(MAT_CLOTH);
    b.loft(
        &[
            ry(0.0, 0.90, 0.004, 0.158, 0.122, shirt),
            ry(0.0, 0.97, 0.002, 0.146, 0.112, shirt),
            ry(0.0, 1.08, 0.002, 0.138, 0.104, shirt),
            ry(0.0, 1.20, 0.002, 0.156, 0.116, shirt),
            ry(0.0, 1.33, -0.004, 0.174, 0.122, shirt),
            ry(0.0, 1.42, -0.012, 0.158, 0.102, shirt),
            ry(0.0, 1.465, -0.010, 0.092, 0.080, shirt),
        ],
        20,
        false,
        false,
    );
    b.sculpt(m, |p, n| {
        // Folds, a ragged hem, and a tear that sinks the cloth under the skin at the left flank.
        let fold = (fbm3(v3(p.x * 16.0, p.y * 9.0, p.z * 16.0), 2) - 0.5) * 0.030;
        let hem = if p.y < 0.92 { (noise3(p * 38.0) - 0.4) * 0.09 } else { 0.0 };
        let tear = (-((p.x - 0.10) / 0.085).powi(2) - ((p.y - 1.17) / 0.085).powi(2)).exp() * smooth(0.0, 0.05, p.z);
        p + n * (fold - tear * 0.060) + v3(0.0, hem, 0.0)
    });
    b.paint(m, |p, _, c| {
        let blood = smooth(0.50, 0.66, fbm3(p * 9.0, 3)) * smooth(0.95, 1.30, p.y);
        let mud = smooth(1.10, 0.90, p.y) * 0.5;
        lerp_rgb(lerp_rgb(c, gore, blood * 0.85), srgb(0.25, 0.20, 0.15), mud)
    });
    if b.detail() {
        // Exposed ribcage with raw tissue
        b.mat(MAT_SKIN);
        b.blob(v3(0.066, 1.165, 0.062), v3(0.070, 0.090, 0.046), 2.4, Quat::from_rotation_y(0.5), 14, gore);
        for k in 0..5 {
            let y = 1.105 + k as f32 * 0.031;
            let r = 0.128 + k as f32 * 0.004;
            let path: Vec<_> = (0..5)
                .map(|i| {
                    let a = 0.12 + i as f32 * 0.27;
                    v3(a.sin() * r * 1.02, y - i as f32 * 0.007, a.cos() * (r * 0.80) + 0.008)
                })
                .collect();
            b.tube(&path, 0.0075, 0.0065, 6, bone);
        }
        // Belt, buckle, entrails
        b.mat(MAT_PLAIN);
        b.loft(&[ry(0.0, 0.925, 0.0, 0.150, 0.114, srgb(0.20, 0.15, 0.11)), ry(0.0, 0.955, 0.0, 0.148, 0.112, srgb(0.20, 0.15, 0.11))], 16, false, false);
        b.rbox(v3(0.0, 0.940, 0.116), v3(0.040, 0.034, 0.008), 0.003, srgb(0.50, 0.46, 0.34));
        b.mat(MAT_RESIN);
        b.tube(&[v3(0.050, 1.09, 0.100), v3(0.085, 1.03, 0.130), v3(0.060, 0.97, 0.146), v3(0.088, 0.90, 0.142), v3(0.070, 0.82, 0.136)], 0.017, 0.011, 8, mul_rgb(gore, 1.4));
    }

    // --- Head: sunken eyes, exposed teeth, half-bald scalp.
    b.part(1).mat(MAT_SKIN);
    let m = b.mark();
    b.loft(
        &[
            ry(0.0, 1.455, 0.010, 0.050, 0.052, skin),
            ry(0.0, 1.530, 0.022, 0.046, 0.054, skin),
            ry(0.0, 1.545, 0.050, 0.046, 0.062, skin),
            ry(0.0, 1.575, 0.044, 0.060, 0.078, skin),
            ry(0.0, 1.610, 0.036, 0.068, 0.088, skin),
            ry(0.0, 1.645, 0.030, 0.073, 0.093, skin),
            ry(0.0, 1.680, 0.026, 0.076, 0.096, skin),
            ry(0.0, 1.720, 0.022, 0.071, 0.090, skin),
            ry(0.0, 1.752, 0.018, 0.048, 0.062, skin),
            ry(0.0, 1.764, 0.018, 0.010, 0.012, skin),
        ],
        20,
        false,
        true,
    );
    let sock = |p: glam::Vec3| (-((p.x.abs() - 0.031) / 0.019).powi(2) - ((p.y - 1.655) / 0.016).powi(2)).exp() * smooth(0.06, 0.10, p.z);
    let maw = |p: glam::Vec3| (-(p.x / 0.036).powi(2) - ((p.y - 1.572) / 0.018).powi(2)).exp() * smooth(0.07, 0.10, p.z);
    b.sculpt(m, |p, _| {
        let cheek = (-((p.x.abs() - 0.050) / 0.016).powi(2) - ((p.y - 1.605) / 0.022).powi(2)).exp() * smooth(0.04, 0.08, p.z);
        p + v3(0.0, 0.0, -0.022 * sock(p) - 0.030 * maw(p) - 0.012 * cheek)
    });
    b.paint(m, |p, _, c| {
        let wound = smooth(0.56, 0.68, fbm3(p * 21.0 + v3(3.0, 0.0, 0.0), 3)) * smooth(-0.04, 0.03, p.x);
        let c = lerp_rgb(c, gore, wound * 0.9);
        // Matted, half fallen-out hair above the hairline
        let line = 1.685 + 0.5 * p.z.max(0.0);
        let hair = smooth(line - 0.035, line, p.y + (p.z < -0.02) as i32 as f32 * 0.07) * smooth(0.40, 0.52, fbm3(v3(p.x * 30.0, p.y * 11.0, p.z * 30.0), 3));
        let c = lerp_rgb(c, srgb(0.17, 0.14, 0.11), hair * (1.0 - wound));
        lerp_rgb(lerp_rgb(c, srgb(0.16, 0.08, 0.08), sock(p) * 0.95), srgb(0.14, 0.03, 0.03), (maw(p) * 1.3).min(1.0))
    });
    for s in [-1.0f32, 1.0] {
        b.mat(MAT_PLAIN);
        b.blob(v3(s * 0.031, 1.655, 0.106), v3(0.0105, 0.0100, 0.0090), 2.0, Quat::IDENTITY, 8, srgb(0.86, 0.83, 0.62));
        if b.detail() {
            b.mat(MAT_SKIN);
            b.blob(v3(s * 0.077, 1.640, 0.024), v3(0.009, 0.026, 0.015), 2.2, Quat::IDENTITY, 8, skin);
        }
    }
    if b.detail() {
        b.mat(MAT_SKIN);
        b.loft(&[ry(0.0, 1.612, 0.122, 0.011, 0.009, skin), ry(0.0, 1.620, 0.126, 0.012, 0.012, mul_rgb(skin, 0.8)), ry(0.0, 1.660, 0.118, 0.007, 0.008, skin)], 8, true, true);
        b.mat(MAT_PLAIN);
        for k in 0..6 {
            let x = -0.0225 + k as f32 * 0.009;
            let z = 0.116 - x * x * 12.0;
            b.rbox(v3(x, 1.583, z), v3(0.0070, 0.013, 0.006), 0.002, bone);
            if k != 1 {
                b.rbox(v3(x, 1.559, z - 0.004), v3(0.0065, 0.011, 0.006), 0.002, mul_rgb(bone, 0.8));
            }
        }
    }
    // --- Limbs: modeled on +X, mirrored to -X with asymmetric damage.
    for (k, sx) in [1.0f32, -1.0].into_iter().enumerate() {
        let k = k as i8;
        let left = k == 0;
        b.set_xf(if left { Mat4::IDENTITY } else { mirror_x() });

        b.part(2 + k).mat(MAT_CLOTH);
        let m = b.mark();
        b.loft(
            &[
                ry(0.186, 1.460, -0.006, 0.030, 0.034, shirt),
                ry(0.188, 1.430, -0.004, 0.056, 0.058, shirt),
                ry(0.194, 1.360, 0.0, 0.058, 0.060, shirt),
                ry(0.200, 1.280, 0.0, 0.055, 0.056, shirt),
                ry(0.204, if left { 1.230 } else { 1.180 }, 0.0, 0.058, 0.058, shirt),
            ],
            12,
            true,
            false,
        );
        b.sculpt(m, |p, n| p + n * ((fbm3(p * 24.0, 2) - 0.5) * 0.020) + v3(0.0, if p.y < 1.25 { (noise3(p * 50.0) - 0.5) * 0.05 } else { 0.0 }, 0.0));
        b.paint(m, |p, _, c| lerp_rgb(c, gore, smooth(0.52, 0.68, fbm3(p * 13.0 + v3(sx * 4.0, 0.0, 0.0), 3)) * 0.8));
        b.mat(MAT_SKIN);
        b.loft(&[ry(0.196, 1.340, 0.0, 0.040, 0.042, skin), ry(0.202, 1.220, 0.0, 0.036, 0.038, skin), ry(0.205, 1.130, 0.0, 0.034, 0.035, skin), ry(0.205, 1.100, 0.0, 0.018, 0.020, skin)], 10, false, true);

        // Forearm: pivot (0.205, 1.13, 0); long grasping fingers with split nails
        b.part(8 + k);
        let m = b.mark();
        b.loft(
            &[
                ry(0.205, 1.155, 0.0, 0.020, 0.022, skin),
                ry(0.205, 1.130, 0.0, 0.035, 0.036, skin),
                ry(0.206, 1.060, 0.002, 0.039, 0.041, skin),
                ry(0.207, 0.980, 0.002, 0.031, 0.033, skin),
                ry(0.208, 0.905, 0.002, 0.023, 0.027, skin),
                ry(0.208, 0.880, 0.002, 0.025, 0.033, skin),
                ry(0.208, 0.830, 0.004, 0.020, 0.042, skin),
                ry(0.208, 0.805, 0.006, 0.015, 0.038, skin),
            ],
            10,
            true,
            true,
        );
        b.paint(m, |p, _, c| {
            let bite = if left { smooth(0.05, 0.02, (p.y - 1.03).abs()) * 0.8 } else { 0.0 };
            lerp_rgb(c, gore, (smooth(0.95, 0.82, p.y) * 0.75).max(bite).max(smooth(0.60, 0.72, fbm3(p * 25.0, 3))))
        });
        let nail = srgb(0.25, 0.21, 0.15);
        for f in 0..4 {
            let z = -0.028 + f as f32 * 0.021;
            let curl = 0.018 + hash2(f, k as i32) * 0.030;
            let c = lerp_rgb(skin, gore, 0.55);
            b.tube_c(&[(v3(0.208, 0.812, z), 0.0095, c), (v3(0.206 - curl * 0.4, 0.772, z * 1.15), 0.0085, c), (v3(0.198 - curl, 0.738, z * 1.25), 0.0070, c), (v3(0.192 - curl * 1.5, 0.718, z * 1.3), 0.0025, nail)], 6, true);
        }
        let c = lerp_rgb(skin, gore, 0.4);
        b.tube_c(&[(v3(0.204, 0.860, 0.036), 0.0110, c), (v3(0.192, 0.822, 0.062), 0.0095, c), (v3(0.178, 0.795, 0.070), 0.0030, nail)], 6, true);

        // Thigh: pivot (0.10, 0.92, 0)
        b.part(4 + k).mat(MAT_CLOTH);
        let m = b.mark();
        b.loft(
            &[
                ry(0.060, 0.985, 0.0, 0.085, 0.100, jeans),
                ry(0.088, 0.930, 0.0, 0.090, 0.106, jeans),
                ry(0.096, 0.840, 0.0, 0.084, 0.094, jeans),
                ry(0.101, 0.720, 0.0, 0.074, 0.081, jeans),
                ry(0.104, 0.600, 0.002, 0.066, 0.070, jeans),
                ry(0.105, 0.500, 0.004, 0.062, 0.066, jeans),
                ry(0.105, 0.455, 0.002, 0.036, 0.040, jeans),
            ],
            14,
            true,
            true,
        );
        b.sculpt(m, |p, n| p + n * ((fbm3(v3(p.x * 18.0, p.y * 26.0, p.z * 18.0), 2) - 0.5) * 0.018));
        b.paint(m, |p, n, c| {
            let knee = smooth(0.60, 0.50, p.y) * smooth(0.2, 0.8, n.z);
            lerp_rgb(lerp_rgb(c, gore, smooth(0.58, 0.70, fbm3(p * 11.0 + v3(sx, 0.0, 0.0), 3)) * 0.7), srgb(0.30, 0.25, 0.19), knee * 0.7)
        });

        // Shin: pivot (0.105, 0.49, 0). Left trouser leg is shredded and the foot is bare.
        b.part(6 + k);
        let hem = if left { 0.300 } else { 0.095 };
        let m = b.mark();
        b.loft(
            &[
                ry(0.105, 0.520, 0.0, 0.036, 0.038, jeans),
                ry(0.105, 0.490, 0.002, 0.061, 0.064, jeans),
                ry(0.105, 0.400, -0.008, 0.061, 0.069, jeans),
                ry(0.105, (0.400 + hem) * 0.5, -0.008, 0.058, 0.066, jeans),
                ry(0.105, hem, -0.004, 0.062, 0.068, jeans),
            ],
            14,
            true,
            false,
        );
        b.sculpt(m, |p, n| p + n * ((fbm3(p * 22.0, 2) - 0.5) * 0.020) + v3(0.0, if p.y < hem + 0.03 { (noise3(p * 46.0) - 0.5) * 0.07 } else { 0.0 }, 0.0));
        b.paint(m, |p, _, c| lerp_rgb(c, srgb(0.24, 0.19, 0.14), smooth(0.40, 0.10, p.y) * 0.8));
        b.mat(MAT_SKIN);
        b.loft(&[ry(0.105, 0.420, -0.006, 0.050, 0.056, skin), ry(0.105, 0.340, -0.010, 0.048, 0.058, skin), ry(0.105, 0.200, -0.006, 0.034, 0.040, skin), ry(0.105, 0.095, -0.004, 0.032, 0.038, skin)], 10, false, true);
        let foot = if left { lerp_rgb(skin, srgb(0.25, 0.20, 0.15), 0.45) } else { srgb(0.25, 0.20, 0.16) };
        if !left {
            b.mat(MAT_PLAIN);
        }
        b.loft(
            &[
                ry(0.105, 0.150, -0.004, 0.038, 0.042, foot),
                ry(0.105, 0.090, 0.006, 0.040, 0.062, foot),
                ry(0.105, 0.050, 0.036, 0.044, 0.104, foot).p(2.3),
                ry(0.105, 0.022, 0.046, 0.047, 0.120, foot).p(2.5),
                ry(0.105, 0.0, 0.046, 0.045, 0.118, mul_rgb(foot, 0.6)).p(2.5),
            ],
            14,
            true,
            true,
        );
        b.mat(MAT_SKIN);
    }
    b.set_xf(Mat4::IDENTITY);
    b.finish()
}
