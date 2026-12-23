//! LV-2: refinery, human colony, hangar of the mothership and the mothership itself.
//! Everything stands on y = 0. Buildings have their long side along X and their front at -Z.

use glam::{Quat, Vec3};

use toaster_engine::mesh::builder::*;
use toaster_engine::types::*;

/// Warehouse half size (x, z), wall height and height of the part that stays when the roof hides.
pub const HALL: (f32, f32) = (20.0, 14.0);
pub const HALL_H: f32 = 8.0;
pub const CUT_H: f32 = 3.0;
/// Half width of the front gate (at -Z) and of the side door (at +X), and their height.
pub const GATE: f32 = 3.6;
pub const SIDE_DOOR: f32 = 1.8;
const GATE_H: f32 = 5.0;
pub const WALL: f32 = 0.35;
/// Wall runs (x0, z0, x1, z1) of the warehouse, shared with its colliders.
pub const WALLS: [[f32; 4]; 6] = [
    [-HALL.0, -HALL.1, -GATE, -HALL.1],
    [GATE, -HALL.1, HALL.0, -HALL.1],
    [-HALL.0, HALL.1, HALL.0, HALL.1],
    [-HALL.0, -HALL.1, -HALL.0, HALL.1],
    [HALL.0, -HALL.1, HALL.0, -SIDE_DOOR],
    [HALL.0, SIDE_DOOR, HALL.0, HALL.1],
];

const STEEL: Rgb = [0.23, 0.25, 0.27];
const DARK: Rgb = [0.055, 0.06, 0.065];
const YELLOW: Rgb = [0.62, 0.38, 0.035];
const RUST: Rgb = [0.24, 0.10, 0.045];
const WARM: Rgb = [1.0, 0.72, 0.38];
const COLD: Rgb = [0.62, 0.86, 1.0];

/// Corrugated sheet wall along X or Z between two heights.
fn sheet(b: &mut MeshBuilder, w: [f32; 4], y0: f32, y1: f32, col: Rgb) {
    let [x0, z0, x1, z1] = w;
    let along = Vec3::new(x1 - x0, 0.0, z1 - z0);
    let len = along.length();
    let dir = along / len;
    let side = Vec3::new(dir.z, 0.0, -dir.x);
    let mid = Vec3::new((x0 + x1) * 0.5, (y0 + y1) * 0.5, (z0 + z1) * 0.5);
    let size = |l: f32, h: f32, t: f32| (dir.abs() * l + side.abs() * t) + Vec3::Y * h;
    b.mat(MAT_PAINT);
    b.bx(mid, size(len, y1 - y0, WALL * 0.6), col);
    let n = (len / 0.8) as usize;
    for k in 0..n {
        let at = mid + dir * ((k as f32 + 0.5) / n as f32 - 0.5) * len;
        for s in [-1.0f32, 1.0] {
            b.bx(at + side * s * WALL * 0.38, size(0.34, y1 - y0, WALL * 0.18), mul_rgb(col, if k % 5 == 0 { 0.82 } else { 1.06 }));
        }
    }
}

/// Lower walls, gate posts, floor and markings: always visible.
pub fn hall_base() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let (hx, hz) = HALL;
    let floor = srgb(0.52, 0.53, 0.52);
    // Floor slabs with joints
    for i in 0..10 {
        for j in 0..7 {
            let c = Vec3::new(-hx + (i as f32 + 0.5) * 4.0, 0.015, -hz + (j as f32 + 0.5) * 4.0);
            b.bx(c, Vec3::new(3.96, 0.05, 3.96), mul_rgb(floor, 0.86 + 0.24 * hash2(i, j)));
        }
    }
    b.bx(Vec3::new(0.0, 0.0, 0.0), Vec3::new(hx * 2.0 + 0.4, 0.03, hz * 2.0 + 0.4), mul_rgb(floor, 0.45));
    // Walkway lines from the gate to the back, and across
    b.mat(MAT_PAINT);
    for s in [-1.0f32, 1.0] {
        b.bx(Vec3::new(s * 2.4, 0.045, 0.0), Vec3::new(0.14, 0.012, hz * 2.0 - 1.0), YELLOW);
        b.bx(Vec3::new(s * 11.0, 0.045, 1.2), Vec3::new(16.0, 0.012, 0.14), YELLOW);
        b.bx(Vec3::new(s * 11.0, 0.045, -1.2), Vec3::new(16.0, 0.012, 0.14), YELLOW);
    }
    for w in WALLS {
        sheet(&mut b, w, 0.9, CUT_H, srgb(0.44, 0.50, 0.52));
        b.mat(MAT_CONCRETE);
        let (c, s) = (Vec3::new((w[0] + w[2]) * 0.5, 0.45, (w[1] + w[3]) * 0.5), Vec3::new((w[2] - w[0]).max(WALL), 0.9, (w[3] - w[1]).max(WALL)));
        b.rbox(c, s, 0.03, srgb(0.48, 0.47, 0.45));
    }
    // Columns
    b.mat(MAT_PAINT);
    for i in 0..6 {
        for s in [-1.0f32, 1.0] {
            let x = -hx + 0.3 + i as f32 * (hx * 2.0 - 0.6) / 5.0;
            if x.abs() < GATE + 0.3 && s < 0.0 {
                continue;
            }
            b.rbox(Vec3::new(x, CUT_H * 0.5, s * (hz - 0.35)), Vec3::new(0.34, CUT_H, 0.34), 0.02, STEEL);
        }
    }
    // Hazard striped posts of the gate and the side door
    for s in [-1.0f32, 1.0] {
        for (c, half) in [(Vec3::new(s * (GATE + 0.12), 0.0, -hz), GATE), (Vec3::new(hx, 0.0, s * (SIDE_DOOR + 0.12)), SIDE_DOOR)] {
            let n = 8;
            for k in 0..n {
                let h = CUT_H / n as f32;
                b.bx(c + Vec3::Y * (k as f32 + 0.5) * h, Vec3::new(0.34, h, 0.62 - half * 0.02), if k % 2 == 0 { YELLOW } else { DARK });
            }
        }
    }
    b.finish_raw()
}

/// Upper walls, trusses, lamps and roof: hidden when the camera looks inside from above.
pub fn hall_top() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (hx, hz) = HALL;
    let paint = srgb(0.47, 0.53, 0.55);
    for w in WALLS {
        sheet(&mut b, w, CUT_H, HALL_H, paint);
    }
    // Lintels
    sheet(&mut b, [-GATE, -hz, GATE, -hz], GATE_H, HALL_H, paint);
    sheet(&mut b, [hx, -SIDE_DOOR, hx, SIDE_DOOR], CUT_H, HALL_H, paint);
    b.rbox(Vec3::new(0.0, GATE_H - 0.12, -hz), Vec3::new(GATE * 2.0 + 0.8, 0.5, 0.7), 0.04, YELLOW);
    for s in [-1.0f32, 1.0] {
        b.rbox(Vec3::new(s * (GATE + 0.12), (GATE_H + CUT_H) * 0.5, -hz), Vec3::new(0.34, GATE_H - CUT_H, 0.6), 0.02, YELLOW);
    }
    // Number of the building in plates, and lit window strips
    b.mat(MAT_GLOW);
    for i in 0..8 {
        let x = -hx + 2.6 + i as f32 * 5.0;
        if x.abs() > GATE + 1.0 {
            b.bx(Vec3::new(x, 6.2, -hz - 0.22), Vec3::new(2.2, 0.5, 0.05), mul_rgb(WARM, 0.55));
        }
    }
    b.mat(MAT_PAINT);
    // Trusses with lamps
    let ridge = HALL_H + 2.4;
    for i in 0..6 {
        let x = -hx + 0.3 + i as f32 * (hx * 2.0 - 0.6) / 5.0;
        for s in [-1.0f32, 1.0] {
            b.rbox(Vec3::new(x, (CUT_H + HALL_H) * 0.5, s * (hz - 0.35)), Vec3::new(0.34, HALL_H - CUT_H, 0.34), 0.02, STEEL);
            b.cyl(Vec3::new(x, HALL_H - 0.1, s * hz), Vec3::new(x, ridge - 0.25, 0.0), 0.09, 0.09, 6, STEEL);
            for k in 1..4 {
                let z = s * hz * k as f32 / 4.0;
                let top = HALL_H + (ridge - HALL_H) * (1.0 - k as f32 / 4.0) - 0.2;
                b.cyl(Vec3::new(x, HALL_H - 0.6, z), Vec3::new(x, top, z), 0.05, 0.05, 6, STEEL);
            }
        }
        b.cyl(Vec3::new(x, HALL_H - 0.6, -hz), Vec3::new(x, HALL_H - 0.6, hz), 0.09, 0.09, 6, STEEL);
        for z in [-7.0f32, 0.0, 7.0] {
            b.mat(MAT_GUNMETAL);
            b.cyl(Vec3::new(x, HALL_H - 0.6, z), Vec3::new(x, HALL_H - 1.1, z), 0.02, 0.02, 5, DARK);
            b.cyl(Vec3::new(x, HALL_H - 1.4, z), Vec3::new(x, HALL_H - 1.1, z), 0.42, 0.12, 14, DARK);
            b.mat(MAT_GLOW);
            b.cyl(Vec3::new(x, HALL_H - 1.42, z), Vec3::new(x, HALL_H - 1.39, z), 0.34, 0.34, 14, [1.0, 0.90, 0.70]);
            b.mat(MAT_PAINT);
        }
    }
    // Roof: two slopes with ribs and ridge vents
    let roof = srgb(0.36, 0.41, 0.44);
    let slope = (ridge - HALL_H).atan2(hz);
    let run = (hz * hz + (ridge - HALL_H).powi(2)).sqrt() + 0.8;
    for s in [-1.0f32, 1.0] {
        let q = Quat::from_rotation_x(s * slope);
        let mid = Vec3::new(0.0, (HALL_H + ridge) * 0.5 - 0.05, s * (hz + 0.3) * 0.5);
        b.bx_rot(mid, Vec3::new(hx * 2.0 + 1.0, 0.16, run), q, roof);
        for k in 0..28 {
            b.bx_rot(mid + q * Vec3::Y * 0.11 + Vec3::X * (-hx + (k as f32 + 0.5) * hx * 2.0 / 28.0), Vec3::new(0.12, 0.10, run), q, mul_rgb(roof, 0.85));
        }
    }
    // Gable ends, in steps under the slope
    for s in [-1.0f32, 1.0] {
        for k in 0..12 {
            let y = HALL_H + k as f32 * 0.2;
            let half = hz * (1.0 - k as f32 / 12.0);
            b.bx(Vec3::new(s * hx, y + 0.1, 0.0), Vec3::new(WALL * 0.6, 0.2, half * 2.0), paint);
        }
    }
    for x in [-12.0f32, 0.0, 12.0] {
        b.rbox(Vec3::new(x, ridge + 0.35, 0.0), Vec3::new(3.0, 0.9, 1.6), 0.08, STEEL);
    }
    b.finish_raw()
}

/// Shipping container 6.1 x 2.6 x 2.4 m. `burst`: doors torn open from the inside.
pub fn container(burst: bool) -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (hx, h, hz) = (3.05f32, 2.6f32, 1.22f32);
    let (body, frame) = ([0.62; 3], [0.40; 3]);
    b.bx(Vec3::new(0.0, 0.16, 0.0), Vec3::new(hx * 2.0, 0.12, hz * 2.0), frame);
    b.bx(Vec3::new(0.0, h - 0.06, 0.0), Vec3::new(hx * 2.0 - 0.1, 0.06, hz * 2.0 - 0.1), body);
    for s in [-1.0f32, 1.0] {
        b.bx(Vec3::new(0.0, h * 0.5, s * (hz - 0.07)), Vec3::new(hx * 2.0 - 0.2, h - 0.3, 0.04), body);
        for k in 0..20 {
            let x = -hx + 0.28 + k as f32 * (hx * 2.0 - 0.56) / 19.0;
            b.bx(Vec3::new(x, h * 0.5, s * (hz - 0.035)), Vec3::new(0.15, h - 0.34, 0.05), mul_rgb(body, 1.12));
        }
        for y in [0.09f32, h - 0.07] {
            b.rbox(Vec3::new(0.0, y, s * (hz - 0.06)), Vec3::new(hx * 2.0, 0.16, 0.12), 0.015, frame);
        }
        for x in [-1.0f32, 1.0] {
            b.rbox(Vec3::new(x * (hx - 0.07), h * 0.5, s * (hz - 0.07)), Vec3::new(0.14, h, 0.14), 0.015, frame);
            for y in [0.07f32, h - 0.07] {
                b.rbox(Vec3::new(x * (hx - 0.08), y, s * (hz - 0.08)), Vec3::new(0.19, 0.15, 0.19), 0.02, DARK);
            }
        }
    }
    b.bx(Vec3::new(-hx + 0.08, h * 0.5, 0.0), Vec3::new(0.05, h - 0.2, hz * 2.0 - 0.2), body);
    if burst {
        // Dark inside, bent doors and slime
        b.mat(MAT_PLAIN);
        b.quad([Vec3::new(-hx + 0.2, 0.24, -hz + 0.12), Vec3::new(-hx + 0.2, 0.24, hz - 0.12), Vec3::new(-hx + 0.2, h - 0.1, hz - 0.12), Vec3::new(-hx + 0.2, h - 0.1, -hz + 0.12)], [0.012, 0.016, 0.014], Vec3::X);
        b.mat(MAT_RESIN);
        for k in 0..9 {
            let a = k as f32 * 0.7;
            b.blob(Vec3::new(hx - 0.3 - 0.25 * k as f32, 0.24, a.sin() * 0.8), Vec3::new(0.45, 0.06, 0.32), 2.0, Quat::from_rotation_y(a), 12, [0.03, 0.045, 0.03]);
        }
        b.mat(MAT_PAINT);
        for s in [-1.0f32, 1.0] {
            let q = Quat::from_rotation_y(s * 1.95) * Quat::from_rotation_z(0.16);
            b.bx_rot(Vec3::new(hx + 0.18, h * 0.5 - 0.04, s * (hz + 0.52)), Vec3::new(0.06, h - 0.25, hz - 0.06), q, mul_rgb(body, 0.8));
        }
    } else {
        for s in [-1.0f32, 1.0] {
            b.rbox(Vec3::new(hx - 0.05, h * 0.5, s * hz * 0.48), Vec3::new(0.06, h - 0.3, hz * 0.92), 0.012, body);
            for z in [0.25f32, 0.72] {
                b.cyl(Vec3::new(hx + 0.01, 0.2, s * hz * z), Vec3::new(hx + 0.01, h - 0.2, s * hz * z), 0.022, 0.022, 8, [0.72; 3]);
                b.bx(Vec3::new(hx + 0.03, 1.1, s * hz * (z - 0.1)), Vec3::new(0.03, 0.05, 0.26), [0.72; 3]);
            }
        }
    }
    b.finish()
}

fn ring(x: f32, y: f32, z: f32, r: f32, col: Rgb) -> Ring {
    ry(x, y, z, r, r, col)
}

/// Railing around a circular deck.
fn railing(b: &mut MeshBuilder, y: f32, r: f32, n: usize) {
    let p = |k: usize| Quat::from_rotation_y(k as f32 / n as f32 * std::f32::consts::TAU) * Vec3::X * r + Vec3::Y * y;
    for k in 0..n {
        b.cyl(p(k), p(k) + Vec3::Y * 1.05, 0.03, 0.03, 5, YELLOW);
        for h in [0.55f32, 1.05] {
            b.cyl(p(k) + Vec3::Y * h, p(k + 1) + Vec3::Y * h, 0.025, 0.025, 5, YELLOW);
        }
    }
}

/// Storage tank, radius 5 m, 8.5 m tall.
pub fn storage_tank() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    b.loft(&[ring(0.0, 0.0, 0.0, 5.5, srgb(0.45, 0.44, 0.42)), ring(0.0, 0.35, 0.0, 5.4, srgb(0.45, 0.44, 0.42))], 36, false, true);
    b.mat(MAT_PAINT);
    let white = srgb(0.70, 0.71, 0.68);
    let mut rings = Vec::new();
    for k in 0..7 {
        let y = 0.35 + k as f32 * 1.1;
        let c = mul_rgb(white, 0.88 + 0.16 * hash2(k, 3));
        rings.extend([ring(0.0, y, 0.0, 5.0, c), ring(0.0, y + 1.04, 0.0, 5.0, c), ring(0.0, y + 1.05, 0.0, 5.05, mul_rgb(c, 0.8)), ring(0.0, y + 1.09, 0.0, 5.05, mul_rgb(c, 0.8))]);
    }
    rings.extend([ring(0.0, 8.05, 0.0, 5.0, white), ring(0.0, 8.7, 0.0, 2.6, white), ring(0.0, 8.85, 0.0, 0.6, white)]);
    b.loft(&rings, 40, false, true);
    b.loft(&[ring(0.0, 5.0, 0.0, 5.03, YELLOW), ring(0.0, 5.7, 0.0, 5.03, YELLOW)], 40, false, false);
    railing(&mut b, 8.0, 4.9, 22);
    // Spiral stairs
    for k in 0..34 {
        let a = k as f32 * 0.075;
        let q = Quat::from_rotation_y(-a);
        b.bx_rot(q * Vec3::X * 5.45 + Vec3::Y * (0.35 + k as f32 * 0.225), Vec3::new(0.85, 0.05, 0.34), q, STEEL);
        if k % 3 == 0 {
            b.cyl(q * Vec3::X * 5.85 + Vec3::Y * (0.35 + k as f32 * 0.225), q * Vec3::X * 5.85 + Vec3::Y * (1.4 + k as f32 * 0.225), 0.025, 0.025, 5, YELLOW);
        }
    }
    b.mat(MAT_GUNMETAL);
    b.tube(&[Vec3::new(-4.8, 1.0, 0.0), Vec3::new(-6.2, 1.0, 0.0), Vec3::new(-6.6, 0.8, 0.0), Vec3::new(-6.6, 0.0, 0.0)], 0.22, 0.22, 12, RUST);
    b.mat(MAT_GLOW);
    for k in 0..4 {
        b.blob(Quat::from_rotation_y(k as f32 * 1.571 + 0.4) * Vec3::X * 4.9 + Vec3::Y * 9.2, Vec3::splat(0.10), 2.0, Quat::IDENTITY, 8, [1.0, 0.12, 0.06]);
    }
    b.finish_raw()
}

/// Distillation column, 23 m tall, with decks, pipes and lamps.
pub fn column() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    b.rbox(Vec3::new(0.0, 0.3, 0.0), Vec3::new(4.6, 0.6, 4.6), 0.06, srgb(0.45, 0.44, 0.42));
    b.mat(MAT_PAINT);
    let c = srgb(0.62, 0.64, 0.63);
    b.loft(&[ring(0.0, 0.6, 0.0, 1.5, c), ring(0.0, 12.0, 0.0, 1.5, c), ring(0.0, 13.0, 0.0, 1.1, c), ring(0.0, 21.5, 0.0, 1.1, c), ring(0.0, 22.4, 0.0, 0.6, c), ring(0.0, 22.7, 0.0, 0.15, c)], 24, false, true);
    b.loft(&[ring(2.4, 0.6, 0.9, 0.6, RUST), ring(2.4, 15.0, 0.9, 0.6, RUST), ring(2.4, 15.6, 0.9, 0.2, RUST)], 14, false, true);
    for (y, r) in [(4.2f32, 2.5f32), (8.0, 2.5), (12.4, 2.4), (16.2, 2.0), (20.2, 2.0)] {
        b.loft(&[ring(0.0, y, 0.0, 1.0, STEEL), ring(0.0, y, 0.0, r, STEEL), ring(0.0, y + 0.1, 0.0, r, STEEL), ring(0.0, y + 0.1, 0.0, 1.0, STEEL)], 20, false, false);
        railing(&mut b, y + 0.1, r - 0.05, 12);
        b.mat(MAT_GLOW);
        for k in 0..3 {
            b.blob(Quat::from_rotation_y(k as f32 * 2.094 + y) * Vec3::X * (r - 0.1) + Vec3::Y * (y + 1.2), Vec3::splat(0.11), 2.0, Quat::IDENTITY, 8, WARM);
        }
        b.mat(MAT_PAINT);
    }
    b.mat(MAT_GUNMETAL);
    b.tube(&[Vec3::new(0.0, 21.9, 0.0), Vec3::new(-1.4, 22.8, 0.0), Vec3::new(-1.9, 21.5, 0.0), Vec3::new(-1.9, 2.0, 0.0), Vec3::new(-3.2, 1.2, 0.0)], 0.24, 0.24, 10, RUST);
    b.tube(&[Vec3::new(0.4, 13.0, 1.0), Vec3::new(0.6, 12.0, 2.0), Vec3::new(0.6, 1.0, 2.0)], 0.15, 0.15, 8, YELLOW);
    for k in 0..40 {
        b.cyl(Vec3::new(-0.22, 0.8 + k as f32 * 0.5, -1.68), Vec3::new(0.22, 0.8 + k as f32 * 0.5, -1.68), 0.02, 0.02, 4, YELLOW);
    }
    b.mat(MAT_GLOW);
    b.blob(Vec3::new(0.0, 22.95, 0.0), Vec3::splat(0.2), 2.0, Quat::IDENTITY, 10, [1.0, 0.10, 0.05]);
    b.finish_raw()
}

/// Pipe rack, 12 m long along X and 5 m tall: people walk under it.
pub fn pipe_rack() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    for x in [-5.6f32, 0.0, 5.6] {
        for s in [-1.0f32, 1.0] {
            b.rbox(Vec3::new(x, 2.5, s * 1.25), Vec3::new(0.26, 5.0, 0.26), 0.02, STEEL);
            b.rbox(Vec3::new(x, 0.12, s * 1.25), Vec3::new(0.55, 0.24, 0.55), 0.03, srgb(0.45, 0.44, 0.42));
        }
        for y in [3.6f32, 4.8] {
            b.rbox(Vec3::new(x, y, 0.0), Vec3::new(0.24, 0.24, 2.9), 0.02, STEEL);
        }
    }
    b.mat(MAT_GUNMETAL);
    for (y, z, r, c) in [(3.98f32, -0.85f32, 0.24f32, RUST), (3.92, -0.25, 0.18, [0.45, 0.46, 0.44]), (3.90, 0.25, 0.16, YELLOW), (3.96, 0.85, 0.22, [0.10, 0.22, 0.26]), (5.14, -0.6, 0.20, [0.45, 0.46, 0.44]), (5.20, 0.35, 0.28, RUST)] {
        b.cyl(Vec3::new(-6.0, y, z), Vec3::new(6.0, y, z), r, r, 12, c);
        for x in [-6.0f32, -2.8, 2.8, 5.86] {
            b.cyl(Vec3::new(x, y, z), Vec3::new(x + 0.14, y, z), r * 1.35, r * 1.35, 12, mul_rgb(c, 0.7));
        }
    }
    b.finish()
}

/// Flare stack, 24 m, with a flame at the top.
pub fn flare() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    b.loft(&[ring(0.0, 0.0, 0.0, 0.7, STEEL), ring(0.0, 1.0, 0.0, 0.45, STEEL), ring(0.0, 22.5, 0.0, 0.32, STEEL), ring(0.0, 23.0, 0.0, 0.55, RUST), ring(0.0, 24.0, 0.0, 0.55, DARK)], 16, false, true);
    for k in 0..3 {
        let a = Quat::from_rotation_y(k as f32 * 2.094) * Vec3::X;
        b.cyl(a * 7.0, a * 0.35 + Vec3::Y * 18.0, 0.025, 0.025, 5, STEEL);
        b.cyl(a * 5.0, a * 0.4 + Vec3::Y * 10.0, 0.025, 0.025, 5, STEEL);
    }
    b.mat(MAT_GLOW);
    b.loft(&[ring(0.0, 24.0, 0.0, 0.40, [1.0, 0.75, 0.35]), ring(0.15, 25.2, 0.0, 0.85, [1.0, 0.48, 0.12]), ring(0.5, 26.8, 0.1, 0.55, [1.0, 0.32, 0.05]), ring(1.1, 28.6, 0.1, 0.08, [0.9, 0.18, 0.02])], 12, false, true);
    b.finish_raw()
}

/// Landing pad, radius 11 m, flush with the ground.
pub fn landing_pad() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let c = srgb(0.42, 0.43, 0.43);
    b.loft(&[ring(0.0, 0.0, 0.0, 11.2, c), ring(0.0, 0.07, 0.0, 11.0, c)], 48, false, true);
    b.mat(MAT_PAINT);
    let paint = |b: &mut MeshBuilder, r: f32, w: f32, col: Rgb| b.loft(&[ring(0.0, 0.074, 0.0, r, col), ring(0.0, 0.082, 0.0, r, col), ring(0.0, 0.082, 0.0, r + w, col), ring(0.0, 0.074, 0.0, r + w, col)], 48, false, false);
    paint(&mut b, 9.9, 0.35, YELLOW);
    paint(&mut b, 6.0, 0.22, [0.62; 3]);
    for (p, s) in [(Vec3::new(-1.6, 0.08, 0.0), Vec3::new(0.7, 0.012, 5.0)), (Vec3::new(1.6, 0.08, 0.0), Vec3::new(0.7, 0.012, 5.0)), (Vec3::new(0.0, 0.08, 0.0), Vec3::new(2.6, 0.012, 0.7))] {
        b.bx(p, s, [0.62; 3]);
    }
    for k in 0..12 {
        let p = Quat::from_rotation_y(k as f32 * 0.5236) * Vec3::X * 10.65;
        b.mat(MAT_GUNMETAL);
        b.cyl(p, p + Vec3::Y * 0.16, 0.16, 0.12, 10, DARK);
        b.mat(MAT_GLOW);
        b.blob(p + Vec3::Y * 0.18, Vec3::new(0.09, 0.06, 0.09), 2.0, Quat::IDENTITY, 8, if k % 3 == 0 { [1.0, 0.25, 0.08] } else { COLD });
    }
    b.finish_raw()
}

/// Prefabricated colony building, 12 x 4.2 x 7 m, rounded and lit.
pub fn habitat() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (skin, trim) = (srgb(0.66, 0.66, 0.62), srgb(0.38, 0.41, 0.42));
    let hull = |x: f32, k: f32, col: Rgb| Ring { c: Vec3::new(x, 1.95, 0.0), u: Vec3::Z * 3.4 * k, v: Vec3::Y * 2.0 * k, p: 3.6, col };
    b.loft(&[hull(-6.0, 0.80, trim), hull(-5.6, 0.97, trim), hull(-5.0, 1.0, skin), hull(5.0, 1.0, skin), hull(5.6, 0.97, trim), hull(6.0, 0.80, trim)], 32, true, true);
    for x in [-3.4f32, 0.0, 3.4] {
        b.loft(&[hull(x - 0.16, 1.035, trim), hull(x + 0.16, 1.035, trim)], 32, true, true);
    }
    b.mat(MAT_GLOW);
    for x in [-4.6f32, -2.1, 2.1, 4.6] {
        for s in [-1.0f32, 1.0] {
            b.rbox(Vec3::new(x, 2.35, s * 3.36), Vec3::new(1.1, 0.55, 0.14), 0.03, mul_rgb(WARM, 0.8));
        }
    }
    b.mat(MAT_PAINT);
    // Airlock at the front
    b.rbox(Vec3::new(0.0, 1.35, -3.7), Vec3::new(2.4, 2.7, 1.5), 0.12, trim);
    b.rbox(Vec3::new(0.0, 1.2, -4.47), Vec3::new(1.3, 2.2, 0.08), 0.04, YELLOW);
    b.mat(MAT_GLOW);
    b.bx(Vec3::new(0.0, 2.55, -4.48), Vec3::new(0.9, 0.12, 0.06), COLD);
    b.mat(MAT_GUNMETAL);
    b.rbox(Vec3::new(-2.6, 4.15, 0.4), Vec3::new(1.8, 0.7, 1.4), 0.08, STEEL);
    b.cyl(Vec3::new(3.0, 3.8, 0.8), Vec3::new(3.0, 6.6, 0.8), 0.05, 0.03, 6, STEEL);
    b.blob(Vec3::new(1.2, 4.3, -0.6), Vec3::new(0.7, 0.25, 0.7), 2.0, Quat::from_rotation_x(0.6), 14, [0.6; 3]);
    b.finish()
}

/// Greenhouse dome of the colony, radius 9 m.
pub fn dome() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let base = srgb(0.52, 0.52, 0.50);
    b.loft(&[ring(0.0, 0.0, 0.0, 9.6, base), ring(0.0, 1.2, 0.0, 9.3, base), ring(0.0, 1.2, 0.0, 8.9, base)], 40, false, false);
    b.mat(MAT_PLAIN);
    let glass = srgb(0.30, 0.50, 0.46);
    let shell: Vec<Ring> = (0..=8).map(|k| (k as f32 / 8.0 * 1.52).sin_cos()).map(|(s, c)| ring(0.0, 1.2 + s * 6.4, 0.0, 9.0 * c, lerp_rgb(glass, [0.5, 0.7, 0.6], s * 0.4))).collect();
    b.loft(&shell, 32, false, true);
    b.mat(MAT_PAINT);
    for k in 0..16 {
        let q = Quat::from_rotation_y(k as f32 * 0.3927);
        let rib: Vec<Vec3> = (0..=8).map(|j| (j as f32 / 8.0 * 1.5).sin_cos()).map(|(s, c)| q * Vec3::new(9.06 * c, 1.2 + s * 6.45, 0.0)).collect();
        b.tube(&rib, 0.09, 0.06, 5, [0.6; 3]);
    }
    b.mat(MAT_GLOW);
    b.loft(&[ring(0.0, 1.22, 0.0, 9.12, [0.45, 1.0, 0.55]), ring(0.0, 1.32, 0.0, 9.12, [0.45, 1.0, 0.55])], 40, false, false);
    b.finish_raw()
}

/// Work station: desk, screens, sample tubes.
pub fn lab_station() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let white = srgb(0.74, 0.76, 0.76);
    b.rbox(Vec3::new(0.0, 0.88, 0.0), Vec3::new(2.4, 0.06, 0.9), 0.015, white);
    for s in [-1.0f32, 1.0] {
        b.rbox(Vec3::new(s * 1.0, 0.43, 0.0), Vec3::new(0.34, 0.85, 0.8), 0.02, STEEL);
    }
    for (x, turn) in [(-0.55f32, 0.2f32), (0.15, -0.1)] {
        let q = Quat::from_rotation_y(turn);
        b.mat(MAT_MOLDED);
        b.cyl(Vec3::new(x, 0.9, 0.22), Vec3::new(x, 1.12, 0.22), 0.03, 0.03, 8, DARK);
        b.rbox_rot(Vec3::new(x, 1.30, 0.22), Vec3::new(0.62, 0.40, 0.04), q, 0.012, DARK);
        b.mat(MAT_GLOW);
        b.bx_rot(Vec3::new(x, 1.30, 0.22) - q * Vec3::Z * 0.024, Vec3::new(0.57, 0.35, 0.006), q, if turn > 0.0 { [0.10, 0.52, 0.60] } else { [0.14, 0.60, 0.30] });
    }
    for k in 0..4 {
        let x = 0.66 + k as f32 * 0.12;
        b.mat(MAT_GLOW);
        b.cyl(Vec3::new(x, 0.93, 0.1), Vec3::new(x, 1.12, 0.1), 0.028, 0.028, 8, [0.25, 0.9, 0.35]);
        b.mat(MAT_GUNMETAL);
        b.cyl(Vec3::new(x, 1.12, 0.1), Vec3::new(x, 1.16, 0.1), 0.034, 0.034, 8, STEEL);
    }
    b.mat(MAT_MOLDED);
    b.rbox(Vec3::new(-0.35, 0.92, -0.22), Vec3::new(0.5, 0.025, 0.18), 0.008, DARK);
    b.finish()
}

/// Base and cage of a warning beacon; the lamp is animated by the world.
pub fn beacon() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    b.cyl(Vec3::new(0.0, -0.22, 0.0), Vec3::new(0.0, -0.12, 0.0), 0.24, 0.24, 16, DARK);
    for k in 0..6 {
        let a = Quat::from_rotation_y(k as f32 * 1.047) * Vec3::X * 0.2;
        b.tube(&[a - Vec3::Y * 0.12, a + Vec3::Y * 0.12, a * 0.5 + Vec3::Y * 0.22, Vec3::Y * 0.24], 0.010, 0.010, 5, STEEL);
    }
    b.finish_raw()
}

/// Half width, height, back and mouth (z) of the hangar.
pub const HANGAR: (f32, f32, f32, f32) = (24.0, 13.0, -24.0, 26.0);

/// Launch bay of the mothership, open to space at +Z.
pub fn hangar() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (hx, h, z0, z1) = HANGAR;
    let (wall, rib) = (srgb(0.40, 0.42, 0.43), srgb(0.27, 0.29, 0.31));
    let (len, mid) = (z1 - z0, (z0 + z1) * 0.5);
    for i in 0..12 {
        for j in 0..12 {
            let c = Vec3::new(-hx + (i as f32 + 0.5) * hx / 6.0, -0.1, z0 + (j as f32 + 0.5) * len / 12.0);
            b.bx(c, Vec3::new(hx / 6.0 - 0.05, 0.2, len / 12.0 - 0.05), mul_rgb(srgb(0.36, 0.37, 0.38), 0.85 + 0.3 * hash2(i, j + 40)));
        }
    }
    b.bx(Vec3::new(0.0, -0.25, mid), Vec3::new(hx * 2.0, 0.2, len), DARK);
    b.bx(Vec3::new(0.0, h + 0.2, mid), Vec3::new(hx * 2.0, 0.4, len), rib);
    b.bx(Vec3::new(0.0, h * 0.5, z0 - 0.2), Vec3::new(hx * 2.0, h, 0.4), wall);
    for s in [-1.0f32, 1.0] {
        b.bx(Vec3::new(s * (hx + 0.2), h * 0.5, mid), Vec3::new(0.4, h, len), wall);
        for k in 0..9 {
            let z = z0 + 2.0 + k as f32 * (len - 4.0) / 8.0;
            b.mat(MAT_GUNMETAL);
            b.rbox(Vec3::new(s * (hx - 0.35), h * 0.5, z), Vec3::new(0.8, h, 0.9), 0.08, rib);
            b.rbox_rot(Vec3::new(s * (hx - 2.0), h - 1.2, z), Vec3::new(4.6, 0.6, 0.8), Quat::from_rotation_z(-s * 0.6), 0.06, rib);
            b.mat(MAT_GLOW);
            b.bx(Vec3::new(s * (hx - 0.80), 4.4, z), Vec3::new(0.06, 3.2, 0.22), COLD);
        }
        b.mat(MAT_PAINT);
        b.rbox(Vec3::new(s * (hx - 0.5), 1.4, mid), Vec3::new(0.7, 0.3, len), 0.05, YELLOW);
        b.mat(MAT_GLOW);
        b.bx(Vec3::new(s * 11.0, h - 0.05, mid), Vec3::new(0.7, 0.08, len - 6.0), [0.95, 0.97, 1.0]);
        // Launch lanes
        b.mat(MAT_PAINT);
        for e in [-7.0f32, 7.0] {
            b.bx(Vec3::new(s * 11.0 + e, 0.01, mid + 2.0), Vec3::new(0.25, 0.012, len - 6.0), YELLOW);
        }
        for k in 0..5 {
            b.mat(MAT_PAINT);
            b.rbox(Vec3::new(s * (hx - 2.2), 0.6, z0 + 3.0 + k as f32 * 2.1), Vec3::new(1.4, 1.2, 1.6), 0.05, if k % 2 == 0 { srgb(0.33, 0.36, 0.28) } else { STEEL });
        }
    }
    // Troop door and mouth frame with lights
    b.mat(MAT_PAINT);
    b.rbox(Vec3::new(0.0, 2.2, z0 + 0.1), Vec3::new(8.0, 4.4, 0.5), 0.1, rib);
    b.bx(Vec3::new(0.0, 1.9, z0 + 0.38), Vec3::new(6.6, 3.8, 0.05), DARK);
    b.rbox(Vec3::new(0.0, h - 0.5, z1), Vec3::new(hx * 2.0, 1.2, 1.2), 0.1, YELLOW);
    for s in [-1.0f32, 1.0] {
        b.rbox(Vec3::new(s * (hx - 0.4), h * 0.5, z1), Vec3::new(1.0, h, 1.2), 0.1, YELLOW);
    }
    b.mat(MAT_GLOW);
    b.bx(Vec3::new(0.0, 4.2, z0 + 0.42), Vec3::new(5.0, 0.16, 0.06), [1.0, 0.55, 0.15]);
    for k in 0..11 {
        b.bx(Vec3::new(-20.0 + k as f32 * 4.0, 0.03, z1 - 0.5), Vec3::new(1.2, 0.04, 0.2), [1.0, 0.28, 0.08]);
    }
    b.finish_raw()
}

/// Colonial cruiser, 170 m, bow at +Z. Origin at its center.
pub fn mothership() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (hull, plate, dark) = (srgb(0.44, 0.46, 0.47), srgb(0.36, 0.38, 0.40), srgb(0.20, 0.21, 0.23));
    let r = |z: f32, y: f32, w: f32, h: f32, c: Rgb| rz(0.0, y, z, w, h, c).p(7.0);
    b.loft(&[r(-70.0, 0.0, 10.0, 8.0, dark), r(-66.0, 0.0, 13.0, 10.0, hull), r(-34.0, 0.0, 13.0, 10.0, hull), r(-30.0, 0.0, 8.0, 7.0, plate), r(8.0, 0.0, 8.0, 7.0, plate), r(12.0, 0.0, 11.5, 9.0, hull), r(46.0, -0.5, 10.5, 8.0, hull), r(62.0, -1.5, 7.0, 5.0, hull), r(72.0, -2.0, 4.5, 3.0, plate)], 28, true, true);
    // Antenna prongs of the bow
    for (x, y, l) in [(-3.0f32, -2.0f32, 88.0f32), (0.0, -3.0, 94.0), (3.0, -1.4, 85.0)] {
        b.cyl(Vec3::new(x, y, 68.0), Vec3::new(x, y, l), 0.55, 0.18, 8, dark);
    }
    // Plates and machinery
    for i in 0..150 {
        let (a, c, d) = (hash2(i, 1), hash2(i, 2), hash2(i, 3));
        let z = -64.0 + 118.0 * a;
        let (w, h) = if z < -32.0 { (13.0, 10.0) } else if z < 10.0 { (8.0, 7.0) } else { (11.2, 8.7) };
        let size = Vec3::new(1.0 + 3.5 * d, 0.5 + 0.9 * c, 2.0 + 5.0 * hash2(i, 4));
        let col = if i % 3 == 0 { dark } else { plate };
        match i % 4 {
            0 => b.rbox(Vec3::new((c - 0.5) * w * 1.6, h, z), size, 0.12, col),
            1 => b.rbox(Vec3::new((c - 0.5) * w * 1.6, -h, z), size, 0.12, col),
            k => b.rbox(Vec3::new(if k == 2 { w } else { -w }, (c - 0.5) * h * 1.5, z), Vec3::new(size.y, size.x, size.z), 0.12, col),
        }
    }
    b.rbox(Vec3::new(0.0, 11.5, -48.0), Vec3::new(9.0, 5.0, 16.0), 0.6, hull);
    b.rbox(Vec3::new(0.0, 15.0, -52.0), Vec3::new(5.0, 3.0, 7.0), 0.4, plate);
    for s in [-1.0f32, 1.0] {
        b.rbox(Vec3::new(s * 15.5, 0.0, -52.0), Vec3::new(7.0, 9.0, 30.0), 0.8, plate);
        b.mat(MAT_GUNMETAL);
        for y in [-2.4f32, 2.4] {
            b.loft(&[rz(s * 15.5, y, -66.0, 2.0, 2.0, dark), rz(s * 15.5, y, -71.0, 2.5, 2.5, dark), rz(s * 15.5, y, -71.0, 2.1, 2.1, dark), rz(s * 15.5, y, -69.0, 1.8, 1.8, [0.35, 0.65, 1.0])], 20, false, false);
            b.mat(MAT_GLOW);
            b.cyl(Vec3::new(s * 15.5, y, -69.2), Vec3::new(s * 15.5, y, -69.0), 1.85, 1.85, 20, [0.40, 0.70, 1.0]);
            b.mat(MAT_GUNMETAL);
        }
        // Rows of windows
        b.mat(MAT_GLOW);
        for k in 0..34 {
            if hash2(k, 9) > 0.3 {
                b.bx(Vec3::new(s * 11.62, 1.8 - (k % 3) as f32 * 1.3, 14.0 + k as f32 * 0.92), Vec3::new(0.1, 0.22, 0.5), WARM);
            }
            if hash2(k, 12) > 0.35 {
                b.bx(Vec3::new(s * 13.12, 6.0 + (k % 2) as f32, -64.0 + k as f32 * 0.9), Vec3::new(0.1, 0.22, 0.5), COLD);
            }
        }
        b.mat(MAT_PAINT);
    }
    // Open launch bay under the bow section
    b.mat(MAT_PAINT);
    b.rbox(Vec3::new(0.0, -9.6, 28.0), Vec3::new(17.0, 2.4, 22.0), 0.3, plate);
    b.mat(MAT_GLOW);
    b.bx(Vec3::new(0.0, -9.6, 39.05), Vec3::new(14.0, 1.5, 0.1), [0.75, 0.88, 1.0]);
    b.finish_raw()
}

/// Ground under the colony: 240 m of dusty plain with streets, a rim of hills at the horizon.
pub fn colony_ground() -> MeshData {
    let (n, size) = (96usize, 260.0f32);
    let step = size / n as f32;
    let height = |x: f32, z: f32| {
        let r = (x * x + z * z).sqrt();
        smooth(62.0, 128.0, r) * (6.0 + 16.0 * fbm3(Vec3::new(x * 0.03, 7.0, z * 0.03), 4))
    };
    let mut m = MeshData { vertices: Vec::with_capacity((n + 1) * (n + 1)), indices: Vec::with_capacity(n * n * 6) };
    for j in 0..=n {
        for i in 0..=n {
            let (x, z) = (i as f32 * step - size * 0.5, j as f32 * step - size * 0.5);
            let normal = Vec3::new(height(x - 1.0, z) - height(x + 1.0, z), 2.0, height(x, z - 1.0) - height(x, z + 1.0)).normalize();
            let p = Vec3::new(x, 0.0, z);
            let k = fbm3(p * 0.09, 4);
            let mut c = lerp_rgb(srgb(0.42, 0.36, 0.30), srgb(0.55, 0.45, 0.35), k);
            let street = (x.abs()).min((z - 12.0).abs()).min((z + 26.0).abs());
            c = lerp_rgb(c, srgb(0.30, 0.29, 0.28), smooth(5.0, 3.2, street) * smooth(70.0, 55.0, p.length()));
            m.vertices.push(Vertex::pack_full([x, height(x, z), z], normal.to_array(), mul_rgb(c, 0.8 + 0.4 * fbm3(p * 0.5, 3)), 0, MAT_TERRAIN));
        }
    }
    for j in 0..n {
        for i in 0..n {
            let a = (j * (n + 1) + i) as u16;
            let (r, d) = (a + 1, a + n as u16 + 1);
            m.indices.extend_from_slice(&[a, d, d + 1, a, d + 1, r]);
        }
    }
    m
}
