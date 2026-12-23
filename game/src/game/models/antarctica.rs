//! Antarctica: snowfields with a frozen lake, seracs and a research station.

use glam::{Quat, Vec3};
use std::f32::consts::TAU;

use toaster_engine::mesh::builder::*;
use toaster_engine::mesh::grid::grid;
use toaster_engine::types::*;

pub const SIZE: f32 = 230.0;
/// Upper bound of `height`.
pub const MAX_HEIGHT: f32 = 9.5;
/// Frozen lake: center and radius.
pub const LAKE: (f32, f32, f32) = (34.0, 24.0, 17.0);

/// 0 in the middle of the lake, 1 on its shore.
pub fn lake(x: f32, z: f32) -> f32 {
    ((x - LAKE.0).powi(2) + (z - LAKE.1).powi(2)).sqrt() / LAKE.2
}

pub fn height(x: f32, z: f32) -> f32 {
    let r = (x * x + z * z).sqrt();
    // Long dunes that the wind leaves, across a gentle swell
    let swell = 1.0 + 0.6 * (x * 0.043 + 1.1).sin() * (z * 0.052).cos() + 0.35 * (x * 0.08 + z * 0.10).sin();
    let dunes = 0.16 * (x * 0.34 + z * 0.16 + (z * 0.11).sin() * 1.5).sin();
    let rim = smooth(76.0, 112.0, r) * 6.5;
    (swell + dunes).max(0.0) * smooth(15.0, 36.0, r) * smooth(0.95, 1.7, lake(x, z)) + rim
}

pub fn terrain() -> MeshData {
    let (snow, blue) = (srgb(0.86, 0.89, 0.93), srgb(0.66, 0.76, 0.86));
    let (ice, deep) = (srgb(0.44, 0.63, 0.74), srgb(0.24, 0.42, 0.55));
    let tracks = srgb(0.70, 0.75, 0.80);
    grid(SIZE, MAT_PLAIN, height, |x, _, z, n| {
        let p = Vec3::new(x, 0.0, z);
        let n1 = fbm3(p * 0.09 + Vec3::splat(4.0), 4);
        let n2 = fbm3(p * 0.6, 3);
        let mut c = lerp_rgb(snow, blue, smooth(0.46, 0.68, n1) * 0.55 + smooth(0.99, 0.93, n.y) * 0.45);
        // Vehicle tracks from the station to the landing area
        let lane = (x + 14.0 + 6.0 * (z * 0.06).sin()).abs();
        c = lerp_rgb(c, tracks, smooth(0.5, 0.2, (lane - 1.1).abs()) * smooth(-30.0, -20.0, z) * smooth(44.0, 36.0, z));
        let l = lake(x, z) + (n2 - 0.5) * 0.12;
        let crack = 1.0 - (fbm3(p * 0.22 + Vec3::splat(70.0), 3) - 0.5).abs() * 26.0;
        let sheet = lerp_rgb(lerp_rgb(ice, deep, smooth(0.40, 0.62, n1)), snow, crack.clamp(0.0, 1.0) * 0.7);
        c = lerp_rgb(c, sheet, smooth(1.02, 0.90, l));
        mul_rgb(c, 0.90 + 0.18 * n2)
    })
}

/// Leaning blade of blue ice, 6 m high.
pub fn serac() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let (top, low) = (srgb(0.88, 0.94, 0.98), srgb(0.40, 0.62, 0.76));
    let shard = |b: &mut MeshBuilder, c: Vec3, h: f32, r: f32, lean: Vec3, seed: i32| {
        let ring = |t: f32| -> Vec<Vec3> {
            (0..7).map(|k| {
                let a = k as f32 / 7.0 * TAU + seed as f32;
                let w = r * (1.0 - t).powf(0.65) * (0.72 + 0.5 * hash2(k, seed));
                c + lean * t * h + v3(a.cos() * w, t * h, a.sin() * w * 0.8)
            }).collect()
        };
        let levels = [ring(0.0), ring(0.35), ring(0.72)];
        let tip = c + lean * h + Vec3::Y * h;
        for k in 0..7 {
            let m = (k + 1) % 7;
            for l in 0..2i32 {
                let q = [levels[l as usize][k as usize], levels[l as usize][m as usize], levels[l as usize + 1][m as usize], levels[l as usize + 1][k as usize]];
                let out = (q[0] + q[1] + q[2] + q[3]) * 0.25 - c;
                b.quad(q, lerp_rgb(low, top, 0.2 + 0.35 * l as f32 + 0.25 * hash2(k, seed + l)), v3(out.x, 0.0, out.z));
            }
            let mid = (levels[2][k as usize] + levels[2][m as usize]) * 0.5 - c;
            b.tri(levels[2][k as usize], levels[2][m as usize], tip, lerp_rgb(low, top, 0.85), v3(mid.x, 0.8, mid.z));
        }
    };
    shard(&mut b, v3(0.0, -0.6, 0.0), 6.6, 1.7, v3(0.16, 0.0, 0.05), 1);
    shard(&mut b, v3(1.3, -0.5, 0.6), 3.8, 1.1, v3(0.30, 0.0, 0.12), 2);
    shard(&mut b, v3(-1.1, -0.5, -0.4), 3.0, 1.0, v3(-0.22, 0.0, -0.1), 3);
    b.finish_raw()
}

/// Footprint (x, z) and height of a station module.
pub const MODULE: Vec3 = Vec3::new(5.0, 4.4, 12.0);

/// Habitat of the station on short legs: rounded, orange, with lit windows and a door on +Z.
pub fn module() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let (skin, trim, dark) = (srgb(0.78, 0.30, 0.12), srgb(0.86, 0.87, 0.86), srgb(0.16, 0.17, 0.18));
    let (w, l) = (MODULE.x * 0.5, MODULE.z * 0.5);
    b.loft(
        &[rz(0.0, 2.35, -l, w * 0.86, 1.45, trim).p(4.0), rz(0.0, 2.35, -l + 0.5, w, 1.65, skin).p(4.0), rz(0.0, 2.35, l - 0.5, w, 1.65, skin).p(4.0), rz(0.0, 2.35, l, w * 0.86, 1.45, trim).p(4.0)],
        28,
        true,
        true,
    );
    // Ribs, snow on the roof and legs
    for k in 0..5 {
        let z = -l + 1.6 + k as f32 * (l * 2.0 - 3.2) / 4.0;
        b.loft(&[rz(0.0, 2.35, z - 0.09, w + 0.05, 1.70, trim).p(4.0), rz(0.0, 2.35, z + 0.09, w + 0.05, 1.70, trim).p(4.0)], 28, true, true);
    }
    b.loft(&[rz(0.0, 3.92, -l + 0.6, w * 0.72, 0.16, srgb(0.90, 0.93, 0.96)), rz(0.0, 3.94, 0.0, w * 0.80, 0.26, srgb(0.92, 0.95, 0.98)), rz(0.0, 3.92, l - 0.6, w * 0.72, 0.16, srgb(0.90, 0.93, 0.96))], 14, true, true);
    b.mat(MAT_GUNMETAL);
    for s in [-1.0f32, 1.0] {
        for z in [-4.4f32, 0.0, 4.4] {
            b.cyl(v3(s * 1.7, -0.4, z), v3(s * 1.6, 1.1, z), 0.13, 0.13, 8, dark);
        }
    }
    // Door, steps and handrail
    b.rbox(v3(0.0, 2.05, l + 0.02), v3(1.3, 2.1, 0.14), 0.05, dark);
    for k in 0..3 {
        b.bx(v3(0.0, 0.25 + 0.27 * k as f32, l + 1.15 - 0.4 * k as f32), v3(1.5, 0.09, 0.42), trim);
    }
    b.cyl(v3(1.6, 3.9, -3.6), v3(1.6, 6.8, -3.6), 0.05, 0.03, 6, dark);
    b.mat(MAT_GLOW);
    for s in [-1.0f32, 1.0] {
        for k in 0..4 {
            let z = -l + 2.6 + k as f32 * 2.2;
            b.bx(v3(s * (w - 0.01), 2.65, z), v3(0.08, 0.62, 0.95), [1.0, 0.78, 0.42]);
        }
    }
    b.bx(v3(0.0, 3.3, l + 0.12), v3(0.5, 0.14, 0.10), [1.0, 0.85, 0.55]);
    b.bx(v3(1.6, 6.85, -3.6), v3(0.12, 0.12, 0.12), [1.0, 0.08, 0.05]);
    b.finish()
}

/// Antenna dome on a round base, 7 m high.
pub fn radome() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let (white, dark) = (srgb(0.86, 0.88, 0.90), srgb(0.34, 0.37, 0.40));
    b.cyl(v3(0.0, -0.4, 0.0), v3(0.0, 2.2, 0.0), 2.5, 2.3, 20, dark);
    b.cyl(v3(0.0, 2.15, 0.0), v3(0.0, 2.35, 0.0), 2.7, 2.7, 20, white);
    let m = b.mark();
    b.blob(v3(0.0, 4.4, 0.0), Vec3::splat(2.8), 2.0, Quat::IDENTITY, 16, white);
    b.facet(m);
    b.finish_raw()
}
