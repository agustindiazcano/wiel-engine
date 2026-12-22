//! Battlefield terrain: height function shared with gameplay, and the two painted ground meshes.

use std::sync::atomic::{AtomicU8, Ordering};

use glam::Vec3;

use super::builder::*;
use super::{antarctica, jungle, carrier, city};
use crate::engine::math::Ray;
use crate::engine::types::*;

/// Ground profile selected by the active map (read by every `terrain_height` caller).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum GroundProfile {
    Rolling = 0,
    City = 1,
    Refinery = 2,
    Carrier = 3,
    Jungle = 4,
    Antarctica = 5,
}

#[cfg(not(test))]
static GROUND_PROFILE: AtomicU8 = AtomicU8::new(GroundProfile::Rolling as u8);

#[cfg(not(test))]
pub fn set_ground_profile(p: GroundProfile) {
    GROUND_PROFILE.store(p as u8, Ordering::Relaxed);
}

#[cfg(not(test))]
#[inline]
fn ground_profile() -> u8 {
    GROUND_PROFILE.load(Ordering::Relaxed)
}

// Tests run in parallel: each thread has its own ground.
#[cfg(test)]
thread_local!(static GROUND_PROFILE: AtomicU8 = const { AtomicU8::new(GroundProfile::Rolling as u8) });

#[cfg(test)]
pub fn set_ground_profile(p: GroundProfile) {
    GROUND_PROFILE.with(|g| g.store(p as u8, Ordering::Relaxed));
}

#[cfg(test)]
fn ground_profile() -> u8 {
    GROUND_PROFILE.with(|g| g.load(Ordering::Relaxed))
}

/// City ground: streets at 0, raised sidewalks and lots at curb height.
fn city_height(x: f32, z: f32) -> f32 {
    if city::on_block(x, z) { city::CURB_H } else { 0.0 }
}

/// Upper bound of `terrain_height` where fights happen; particles above it skip the ground test.
pub fn terrain_ceiling() -> f32 {
    match ground_profile() {
        p if p == GroundProfile::City as u8 => city::CURB_H,
        p if p == GroundProfile::Refinery as u8 => 16.0,
        p if p == GroundProfile::Carrier as u8 => carrier::DECK_H,
        p if p == GroundProfile::Jungle as u8 => jungle::MAX_HEIGHT,
        p if p == GroundProfile::Antarctica as u8 => antarctica::MAX_HEIGHT,
        _ => ROLLING_MAX,
    }
}

/// Upper bound of `rolling_height`: `(0.48 + 0.26 + 0.22 + 0.42) * 0.78 + 0.55`, rounded up.
pub const ROLLING_MAX: f32 = 1.63;

/// Where a ray meets the ground: marches down from the highest ground, then bisects.
pub fn raycast_ground(ray: &Ray, range: f32) -> Option<Vec3> {
    let at = |t: f32| ray.origin + ray.dir * t;
    let above = |p: Vec3| p.y > terrain_height(p.x, p.z);
    let top = terrain_ceiling();
    let mut t = if ray.origin.y > top {
        if ray.dir.y >= -1e-4 {
            return None;
        }
        (top - ray.origin.y) / ray.dir.y
    } else {
        0.0
    };
    while t < range {
        let next = t + 0.8;
        if !above(at(next)) {
            let (mut lo, mut hi) = (t, next);
            for _ in 0..12 {
                let mid = (lo + hi) * 0.5;
                if above(at(mid)) { lo = mid } else { hi = mid }
            }
            return Some(at(hi));
        }
        t = next;
    }
    None
}

/// Ground height of the active map.
pub fn terrain_height(x: f32, z: f32) -> f32 {
    match ground_profile() {
        p if p == GroundProfile::City as u8 => city_height(x, z),
        p if p == GroundProfile::Refinery as u8 => crater_height(x, z),
        p if p == GroundProfile::Carrier as u8 => carrier::height(x, z),
        p if p == GroundProfile::Jungle as u8 => jungle::height(x, z),
        p if p == GroundProfile::Antarctica as u8 => antarctica::height(x, z),
        _ => rolling_height(x, z),
    }
}

/// LV-2: level ground inside the rim of a crater. The far sets of the opening are level too.
fn crater_height(x: f32, z: f32) -> f32 {
    let r2 = x * x + z * z;
    if !(55.0 * 55.0..120.0 * 120.0).contains(&r2) {
        return 0.0;
    }
    let r = r2.sqrt();
    let t = ((r - 55.0) / 24.0).min(1.0);
    t * t * (9.0 + 5.0 * (x * 0.11).sin() * (z * 0.09).cos() + 2.0 * (x * 0.31 + z * 0.23).sin())
}

/// Deterministic, smooth low-amplitude battlefield terrain height function.
/// Nearly flat (`~0.0`) inside radius 16m around the origin so the central combat
/// area feels crisp and clean, with gentle rolling berms/hills (up to ~1.6m) further out.
fn rolling_height(x: f32, z: f32) -> f32 {
    let r2 = x * x + z * z;
    // The blend mask below is zero up to 15 m.
    if r2 <= 15.0 * 15.0 {
        return 0.0;
    }
    let r = r2.sqrt();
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

/// Distance to the two crossing dirt roads of the Earth map (meters from each centerline).
pub fn road_distance(x: f32, z: f32) -> (f32, f32) {
    ((z + (x * 0.06).sin() * 2.5).abs(), (x - (z * 0.05).sin() * 3.0).abs())
}

/// 0..1 grass coverage: shared by the terrain painter and the grass scatter in `world.rs`.
pub fn grass_cover(x: f32, z: f32) -> f32 {
    let (a, b) = road_distance(x, z);
    let road = smooth(2.6, 5.4, a.min(b * 1.2));
    let patch = smooth(0.38, 0.60, fbm3(Vec3::new(x * 0.085, 3.0, z * 0.085), 4));
    let worn = smooth(5.0, 19.0, (x * x + z * z).sqrt());
    road * patch * worn
}

/// Terrain side in meters, chunk rows per side and grid quads per chunk side.
pub const TERRAIN_SIZE: f32 = 140.0;
pub const CHUNKS: usize = 10;
pub const CHUNK_QUADS: usize = 16;

/// 160 x 160 quads over `size` meters. Indices are grouped by chunk (row-major) for frustum culling: vertex colors carry the macro ground variation, the tiled PBR
/// material carries everything below 3 m.
pub(super) fn grid(size: f32, mat: u8, height: fn(f32, f32) -> f32, color: impl Fn(f32, f32, f32, Vec3) -> Rgb) -> MeshData {
    let n = CHUNKS * CHUNK_QUADS;
    let step = size / n as f32;
    let eps = 0.5_f32;
    let mut vertices = Vec::with_capacity((n + 1) * (n + 1));
    for gz in 0..=n {
        let z = -size * 0.5 + gz as f32 * step;
        for gx in 0..=n {
            let x = -size * 0.5 + gx as f32 * step;
            let y = height(x, z);
            let normal = Vec3::new(
                height(x - eps, z) - height(x + eps, z),
                2.0 * eps,
                height(x, z - eps) - height(x, z + eps),
            )
            .normalize();
            vertices.push(Vertex::pack_full([x, y, z], normal.to_array(), color(x, y, z, normal), 0, mat));
        }
    }
    let mut indices = Vec::with_capacity(n * n * 6);
    let stride = (n + 1) as u16;
    let q = CHUNK_QUADS as u16;
    for chunk in 0..(CHUNKS * CHUNKS) as u16 {
        let (cx, cz) = (chunk % CHUNKS as u16 * q, chunk / CHUNKS as u16 * q);
        for k in 0..q * q {
            let i00 = (cz + k / q) * stride + cx + k % q;
            let (i10, i01, i11) = (i00 + 1, i00 + stride, i00 + stride + 1);
            indices.extend_from_slice(&[i00, i01, i11, i00, i11, i10]);
        }
    }
    MeshData { vertices, indices }
}

/// 0: temperate battlefield: meadow, leaf litter, rutted dirt roads, scorched craters.
pub fn earth() -> MeshData {
    let meadow = srgb(0.36, 0.39, 0.23);
    let dry = srgb(0.51, 0.47, 0.31);
    let litter = srgb(0.36, 0.30, 0.22);
    let dirt = srgb(0.50, 0.42, 0.32);
    let mud = srgb(0.31, 0.25, 0.19);
    let ash = srgb(0.16, 0.15, 0.14);
    grid(TERRAIN_SIZE, MAT_TERRAIN, rolling_height, |x, y, z, _| {
        let p = Vec3::new(x, 0.0, z);
        let (a, b) = road_distance(x, z);
        let n1 = fbm3(p * 0.16 + Vec3::splat(5.0), 4);
        let n2 = fbm3(p * 0.7, 3);
        let r = (x * x + z * z).sqrt();

        let bare = lerp_rgb(dirt, dry, smooth(0.35, 0.65, n1));
        let mut c = lerp_rgb(bare, lerp_rgb(meadow, dry, smooth(0.42, 0.70, n1) * 0.7), grass_cover(x, z));
        c = lerp_rgb(c, litter, smooth(41.0, 49.0, r + (n2 - 0.5) * 8.0) * 0.85);
        // Roads: compacted dirt with wet wheel ruts and a grassy crown
        let edge = (n2 - 0.5) * 1.6;
        let road = smooth(3.6, 2.2, a + edge).max(smooth(3.1, 1.9, b + edge));
        c = lerp_rgb(c, dirt, road * 0.9);
        let rut = |d: f32| smooth(0.55, 0.15, (d - 1.15).abs());
        c = lerp_rgb(c, mud, (rut(a) * smooth(5.0, 3.0, a)).max(rut(b) * smooth(5.0, 3.0, b)) * (0.45 + n2 * 0.6));
        c = lerp_rgb(c, mud, smooth(0.02, -0.12, y) * 0.5);
        // Shell craters: scorched center, pale ejecta ring
        for (cx, cz, cr) in [(11.5f32, -4.5f32, 2.0f32), (-12.0, 4.0, 1.7), (3.0, 15.0, 2.3), (-7.5, -14.5, 1.9), (22.0, 12.0, 2.6), (-24.0, -14.0, 2.4)] {
            let d = ((x - cx).powi(2) + (z - cz).powi(2)).sqrt() / cr + (n2 - 0.5) * 0.7;
            c = lerp_rgb(c, dry, smooth(1.9, 1.2, d) * 0.35);
            c = lerp_rgb(c, ash, smooth(1.15, 0.45, d) * 0.85);
        }
        mul_rgb(c, 0.80 + 0.40 * n2)
    })
}

/// 18: LV-426: fractured basalt, ash drifts, resin creep spreading from the hive ring.
pub fn alien() -> MeshData {
    let basalt = srgb(0.37, 0.38, 0.40);
    let ash = srgb(0.55, 0.53, 0.49);
    let wet = srgb(0.20, 0.22, 0.24);
    let creep = srgb(0.21, 0.27, 0.26);
    grid(TERRAIN_SIZE, MAT_ROCK, rolling_height, |x, y, z, _| {
        let p = Vec3::new(x, 0.0, z);
        let n1 = fbm3(p * 0.11 + Vec3::splat(9.0), 4);
        let n2 = fbm3(p * 0.6, 3);
        let r = (x * x + z * z).sqrt();
        let mut c = lerp_rgb(basalt, ash, smooth(0.50, 0.70, n1));
        c = lerp_rgb(c, wet, smooth(0.46, 0.32, n1) * 0.85);
        // Branching creep: domain-warped ridges that thicken toward the hive wall
        let w = p + Vec3::new(fbm3(p * 0.25, 3), 0.0, fbm3(p * 0.25 + Vec3::splat(40.0), 3)) * 7.0;
        let ridge = 1.0 - (fbm3(w * 0.16, 3) - 0.5).abs() * 9.0;
        c = lerp_rgb(c, creep, (ridge.clamp(0.0, 1.0) * smooth(12.0, 36.0, r)).max(smooth(38.0, 50.0, r + (n2 - 0.5) * 10.0)) * 0.9);
        // Landing pad scorch below the dropship thrusters
        let pad = ((x.abs() - 5.1).powi(2) + (z + 17.0).powi(2)).sqrt();
        c = lerp_rgb(c, srgb(0.13, 0.12, 0.12), smooth(3.6, 0.8, pad + (n2 - 0.5) * 2.0) * 0.85);
        mul_rgb(c, (0.78 + 0.44 * n2) * (1.0 + y * 0.04))
    })
}

/// BLACKSTORM: churned grey plain, burnt patches and tracks frozen in the mud.
pub fn waste() -> MeshData {
    let dust = srgb(0.40, 0.375, 0.34);
    let clay = srgb(0.48, 0.44, 0.39);
    let mud = srgb(0.27, 0.245, 0.22);
    let burnt = srgb(0.13, 0.125, 0.12);
    grid(TERRAIN_SIZE, MAT_TERRAIN, rolling_height, |x, y, z, _| {
        let p = Vec3::new(x, 0.0, z);
        let (a, b) = road_distance(x, z);
        let n1 = fbm3(p * 0.13 + Vec3::splat(21.0), 4);
        let n2 = fbm3(p * 0.7, 3);
        let mut c = lerp_rgb(dust, clay, smooth(0.40, 0.65, n1));
        c = lerp_rgb(c, burnt, smooth(0.50, 0.34, n1) * 0.8);
        let edge = (n2 - 0.5) * 1.6;
        c = lerp_rgb(c, mud, smooth(3.6, 2.0, a + edge).max(smooth(3.1, 1.8, b + edge)) * 0.7);
        c = lerp_rgb(c, mud, smooth(0.02, -0.12, y) * 0.5);
        mul_rgb(c, 0.78 + 0.44 * n2)
    })
}

/// LV-2: ochre dust packed by traffic, oil stains, paved lanes from the pad to the warehouse.
pub fn refinery() -> MeshData {
    let dust = srgb(0.50, 0.41, 0.32);
    let sand = srgb(0.58, 0.48, 0.37);
    let rock = srgb(0.30, 0.25, 0.22);
    let paved = srgb(0.33, 0.33, 0.32);
    let oil = srgb(0.12, 0.11, 0.10);
    grid(TERRAIN_SIZE, MAT_TERRAIN, crater_height, |x, y, z, n| {
        let p = Vec3::new(x, 0.0, z);
        let n1 = fbm3(p * 0.11 + Vec3::splat(33.0), 4);
        let n2 = fbm3(p * 0.7, 3);
        let mut c = lerp_rgb(dust, sand, smooth(0.38, 0.64, n1));
        let lane = (x.abs() - 5.0).max(z - 8.0).min((z + 12.0).abs() - 4.0) + (n2 - 0.5) * 1.8;
        c = lerp_rgb(c, paved, smooth(1.2, -0.6, lane) * 0.9);
        c = lerp_rgb(c, oil, smooth(0.62, 0.72, fbm3(p * 0.23 + Vec3::splat(9.0), 3)) * 0.7);
        c = lerp_rgb(c, rock, smooth(0.6, 5.0, y).max(smooth(0.94, 0.80, n.y)));
        mul_rgb(c, 0.78 + 0.44 * n2)
    })
}
