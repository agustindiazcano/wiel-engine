use toaster_engine::math::Ray;
use crate::game::models::{raycast_ground, terrain_ceiling, terrain_height};
use glam::Vec3;

/// `terrain_height` without its flat-center early-out.
fn full_formula(x: f32, z: f32) -> f32 {
    let r = (x * x + z * z).sqrt();
    let t = ((r - 15.0) / 18.0).clamp(0.0, 1.0);
    let mask = t * t * (3.0 - 2.0 * t);

    let h1 = (x * 0.048).sin() * (z * 0.044).cos();
    let h2 = ((x * 0.095 + 1.3).sin() + (z * 0.088 - 0.7).cos()) * 0.5;
    let h3 = (x * 0.031 - z * 0.037 + 0.5).sin();

    let edge_t = ((r - 36.0) / 34.0).clamp(0.0, 1.0);
    let bowl = edge_t * edge_t * 0.55;

    let raw = (h1 * 0.48 + h2 * 0.26 + h3 * 0.22 + 0.42) * 0.78 + bowl;
    raw * mask
}

#[test]
fn early_out_matches_the_full_formula() {
    for i in -800..=800 {
        for j in -800..=800 {
            let (x, z) = (i as f32 * 0.05, j as f32 * 0.05);
            let (got, want) = (terrain_height(x, z), full_formula(x, z));
            // `==` ignores the sign of zero.
            assert!(got == want, "({x}, {z}): {got} != {want}");
        }
    }
}

#[test]
fn height_never_exceeds_the_particle_bound() {
    let mut max = f32::MIN;
    for i in -1200..=1200 {
        for j in -1200..=1200 {
            max = max.max(terrain_height(i as f32 * 0.25, j as f32 * 0.25));
        }
    }
    assert!(max <= terrain_ceiling(), "{max}");
}

#[test]
fn a_ray_lands_on_the_ground() {
    for k in 0..40 {
        let dir = Vec3::new((k as f32).sin(), -0.6, (k as f32).cos()).normalize();
        let p = raycast_ground(&Ray { origin: Vec3::new(4.0, 17.0, -20.0), dir }, 200.0).expect("hits");
        assert!((p.y - terrain_height(p.x, p.z)).abs() < 1e-2, "{p}");
    }
    assert!(raycast_ground(&Ray { origin: Vec3::new(0.0, 9.0, 0.0), dir: Vec3::Y }, 200.0).is_none());
}

#[test]
fn ground_stays_above_the_shadow_floor() {
    for i in -700..=700 {
        for j in -700..=700 {
            assert!(terrain_height(i as f32 * 0.1, j as f32 * 0.1) >= toaster_engine::renderer::GROUND_FLOOR);
        }
    }
}
