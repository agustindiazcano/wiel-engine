//! Jungle: ground with a shallow river, broad-leaved trees, palms, ferns and a stepped temple.

use glam::{Quat, Vec3};
use std::f32::consts::TAU;

use toaster_engine::mesh::builder::*;
use toaster_engine::mesh::grid::grid;
use toaster_engine::types::*;

/// Side of the ground, in meters.
pub const SIZE: f32 = 230.0;
/// Upper bound of `height`.
pub const MAX_HEIGHT: f32 = 4.4;
/// Surface of the river. Its bed is the lowest ground: people wade across.
const WATER_LEVEL: f32 = -0.03;
const RIVER_BED: f32 = -0.19;

/// Distance to the middle of the river.
pub fn river(x: f32, z: f32) -> f32 {
    (x - 27.0 - 9.0 * (z * 0.05).sin()).abs()
}

pub fn height(x: f32, z: f32) -> f32 {
    let r = (x * x + z * z).sqrt();
    let hills = 1.3 + 0.75 * (x * 0.055 + 0.8).sin() * (z * 0.050).cos() + 0.45 * (x * 0.11 - z * 0.08).sin();
    let rim = smooth(70.0, 105.0, r) * 1.6;
    let land = 0.14 + (hills + rim) * smooth(14.0, 34.0, r);
    let bank = smooth(4.5, 11.0, river(x, z));
    RIVER_BED + (land - RIVER_BED) * bank
}

pub fn terrain() -> MeshData {
    let (moss, leaf) = (srgb(0.25, 0.32, 0.14), srgb(0.34, 0.27, 0.16));
    let (soil, mud) = (srgb(0.38, 0.28, 0.18), srgb(0.22, 0.17, 0.11));
    grid(SIZE, MAT_TERRAIN, height, |x, _, z, n| {
        let p = Vec3::new(x, 0.0, z);
        let n1 = fbm3(p * 0.13 + Vec3::splat(13.0), 4);
        let n2 = fbm3(p * 0.7, 3);
        let mut c = lerp_rgb(moss, leaf, smooth(0.42, 0.62, n1));
        // Trampled clearing in the middle
        c = lerp_rgb(c, soil, smooth(19.0, 8.0, (x * x + z * z).sqrt() + (n2 - 0.5) * 10.0) * 0.8);
        c = lerp_rgb(c, soil, smooth(0.96, 0.86, n.y) * 0.8);
        c = lerp_rgb(c, mud, smooth(9.5, 5.5, river(x, z) + (n2 - 0.5) * 3.0));
        mul_rgb(c, 0.74 + 0.5 * n2)
    })
}

/// Water over the bed of the river: a band that the banks hide at both sides.
pub fn water() -> MeshData {
    let mut b = MeshBuilder::new(MAT_WATER);
    const N: usize = 46;
    let at = |i: usize, s: f32| {
        let z = -SIZE * 0.5 + i as f32 * SIZE / N as f32;
        v3(27.0 + 9.0 * (z * 0.05).sin() + s * 10.5, WATER_LEVEL, z)
    };
    for i in 0..N {
        b.quad([at(i, -1.0), at(i + 1, -1.0), at(i + 1, 1.0), at(i, 1.0)], srgb(0.24, 0.30, 0.17), Vec3::Y);
    }
    b.finish_raw()
}

/// One leaf from `p` along `d`, folded at the middle and hanging at the tip.
fn leaf(b: &mut MeshBuilder, p: Vec3, d: Vec3, len: f32, wide: f32, base: Rgb, tip: Rgb, bend: i8) {
    let side = d.cross(Vec3::Y).normalize_or(Vec3::X) * wide * 0.5;
    let mid = p + d * len * 0.5 + Vec3::Y * len * 0.06;
    let end = p + d * len - Vec3::Y * len * 0.26;
    let n = (Vec3::Y + d * 0.35).normalize();
    b.blade(p, mid - side, mid + side, n, base, lerp_rgb(base, tip, 0.6), bend / 2);
    b.blade(mid + side, mid - side, end, n, lerp_rgb(base, tip, 0.6), tip, bend);
}

/// Emergent tree, 13 m: buttress roots, bare trunk and a layered crown.
pub fn tree() -> MeshData {
    let mut b = MeshBuilder::new(MAT_BARK);
    let bark = srgb(0.40, 0.33, 0.26);
    b.tube_c(&[(v3(0.0, -0.4, 0.0), 0.62, bark), (v3(0.05, 1.2, 0.0), 0.40, bark), (v3(0.22, 5.0, 0.1), 0.30, bark), (v3(0.05, 9.0, 0.0), 0.22, bark), (v3(0.1, 11.6, 0.1), 0.08, bark)], 9, false);
    for k in 0..5 {
        let a = k as f32 / 5.0 * TAU + 0.4;
        let d = v3(a.cos(), 0.0, a.sin());
        b.cyl(v3(0.0, 1.9, 0.0) + d * 0.22, v3(0.0, -0.3, 0.0) + d * 1.5, 0.10, 0.17, 5, mul_rgb(bark, 0.9));
    }
    let (deep, lit) = (srgb(0.11, 0.21, 0.08), srgb(0.32, 0.46, 0.16));
    for k in 0..9 {
        let (h, a) = (hash2(k, 5), k as f32 * 2.4);
        let top = k == 8;
        let out = if top { 0.3 } else { 2.0 + h * 1.5 };
        let c = v3(a.cos() * out, if top { 12.0 } else { 8.6 + h * 2.2 + (k % 3) as f32 * 0.6 }, a.sin() * out);
        b.mat(MAT_BARK);
        b.cyl(v3(0.08, c.y - 1.7, 0.0), c, 0.09, 0.04, 4, bark);
        b.mat(MAT_FOLIAGE);
        for j in 0..13 {
            let g = hash2(k * 17 + j, 23);
            let t = j as f32 * 2.4 + h * 3.0;
            let up = 0.75 - (j as f32 / 13.0) * 0.95;
            let d = v3(t.cos(), up, t.sin()).normalize();
            let shade = lerp_rgb(deep, lit, 0.25 + up.max(0.0) * 0.6 + (g - 0.5) * 0.3);
            leaf(&mut b, c + d * 0.25, d, 1.9 + g * 0.9, 1.25, mul_rgb(shade, 0.7), shade, 26);
        }
    }
    b.finish_raw()
}

/// Leaning palm, 7 m.
pub fn palm() -> MeshData {
    let mut b = MeshBuilder::new(MAT_BARK);
    let bark = srgb(0.46, 0.39, 0.30);
    b.tube_c(&[(v3(0.0, -0.3, 0.0), 0.26, bark), (v3(0.15, 1.8, 0.0), 0.17, bark), (v3(0.55, 4.2, 0.0), 0.14, bark), (v3(1.15, 6.6, 0.0), 0.11, bark)], 8, true);
    let top = v3(1.15, 6.6, 0.0);
    b.mat(MAT_FOLIAGE);
    let (deep, lit) = (srgb(0.16, 0.27, 0.09), srgb(0.40, 0.50, 0.18));
    for k in 0..13 {
        let a = k as f32 * 2.4;
        let lift = 0.75 - 0.055 * k as f32;
        let d = v3(a.cos(), 0.0, a.sin());
        let side = v3(-d.z, 0.0, d.x);
        let len = 2.9 + hash2(k, 3) * 0.6;
        let spine = |s: f32| top + d * (len * s) + Vec3::Y * (lift * len * s - 1.15 * len * s * s * 0.75);
        for i in 0..5 {
            let s = 0.08 + i as f32 * 0.19;
            let wide = 0.62 * (1.0 - s * 0.7);
            for sg in [-1.0f32, 1.0] {
                let tip = spine((s + 0.24).min(1.05)) + side * sg * wide - Vec3::Y * 0.22;
                b.blade(spine(s), spine((s + 0.17).min(1.0)), tip, (Vec3::Y + side * sg * 0.4).normalize(), lerp_rgb(deep, lit, s * 0.5), lit, (12.0 + 40.0 * s) as i8);
            }
        }
    }
    b.finish_raw()
}

/// Fern clump, about 1 m.
pub fn fern() -> MeshData {
    let mut b = MeshBuilder::new(MAT_FOLIAGE);
    let (deep, lit) = (srgb(0.12, 0.22, 0.08), srgb(0.35, 0.49, 0.18));
    for k in 0..11 {
        let (a, h) = (k as f32 * 2.4, hash2(k, 77));
        let d = v3(a.cos(), 0.75 + 0.5 * h, a.sin()).normalize();
        leaf(&mut b, v3(a.cos() * 0.06, -0.04, a.sin() * 0.06), d, 0.9 + 0.5 * h, 0.34, deep, lit, 34);
    }
    b.finish_raw()
}

/// Footprint side, height of a step and number of steps of the temple.
pub const TEMPLE: (f32, f32, usize) = (20.0, 1.9, 5);

/// Stepped pyramid with a stair on +Z, a shrine and vines.
pub fn temple() -> MeshData {
    let mut b = MeshBuilder::new(MAT_STONE);
    let (stone, moss) = (srgb(0.50, 0.48, 0.41), srgb(0.27, 0.33, 0.17));
    let (side, step, n) = TEMPLE;
    let width = |k: usize| side - k as f32 * 3.4;
    for k in 0..n {
        let (w, y) = (width(k), k as f32 * step);
        let h = if k == 0 { step + 1.5 } else { step };
        b.rbox(v3(0.0, y + step - h * 0.5, 0.0), v3(w, h, w), 0.12, mul_rgb(stone, 0.86 + 0.07 * (k % 3) as f32));
        b.rbox(v3(0.0, y + step - 0.14, 0.0), v3(w + 0.35, 0.28, w + 0.35), 0.07, mul_rgb(stone, 1.06));
    }
    let top = n as f32 * step;
    for k in 0..n * 4 {
        let y = k as f32 * step / 4.0;
        let z = side * 0.5 + 2.4 - k as f32 * 0.52;
        b.bx(v3(0.0, y * 0.5, z - 0.5), v3(4.2, y + 0.47, 1.0), mul_rgb(stone, 1.0 + 0.05 * (k % 2) as f32));
    }
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 2.0, top + 1.3, 0.4), v3(1.0, 2.7, 3.4), 0.10, stone);
        b.rbox(v3(s * 2.9, 0.9, side * 0.5 + 2.6), v3(1.3, 2.0, 1.3), 0.15, mul_rgb(stone, 0.9));
    }
    b.rbox(v3(0.0, top + 2.9, 0.4), v3(6.0, 0.7, 4.4), 0.12, stone);
    b.rbox(v3(0.0, top + 1.3, -1.1), v3(3.4, 2.7, 0.5), 0.05, mul_rgb(stone, 0.5));
    b.mat(MAT_GLOW);
    b.blob(v3(0.0, top + 0.9, 0.2), v3(0.30, 0.42, 0.30), 2.0, Quat::IDENTITY, 8, [0.95, 0.55, 0.12]);
    b.mat(MAT_FOLIAGE);
    for k in 0..46 {
        let (h, g) = (hash2(k, 11), hash2(k, 29));
        let tier = k as usize % n;
        let w = width(tier) * 0.5 + 0.2;
        let (u, y) = ((h * 2.0 - 1.0) * w * 0.92, (tier + 1) as f32 * step);
        let (p, out) = match k % 3 {
            0 => (v3(w, y, u), Vec3::X),
            1 => (v3(-w, y, u), Vec3::NEG_X),
            _ => (v3(u, y, -w), Vec3::NEG_Z),
        };
        let along = out.cross(Vec3::Y) * (0.35 + 0.3 * g);
        b.blade(p - along, p + along, p + out * 0.12 - Vec3::Y * (0.9 + 1.0 * g), (out + Vec3::Y * 0.4).normalize(), mul_rgb(moss, 1.2), moss, 4);
    }
    b.finish()
}
