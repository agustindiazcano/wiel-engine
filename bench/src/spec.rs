//! Single source of truth for look, cameras and presets. Serialised to JSON so the Three.js pages use
//! exactly the same numbers as the Wiel renderer.
use serde::Serialize;

#[derive(Serialize, Clone, Debug)]
pub struct Look {
    pub sun_dir: [f32; 3],
    pub sun_color: [f32; 3],
    pub sky: [f32; 3],
    pub ground: [f32; 3],
    pub ambient: f32,
    pub clear: [f32; 3],
    pub bloom: f32,
    pub exposure: f32,
    pub shadows: bool,
    pub shadow_center: [f32; 3],
    pub shadow_half: f32,
    pub bias_slope: f32,
    pub bias_min: f32,
}

#[derive(Serialize, Clone, Debug)]
pub struct Cam {
    pub name: &'static str,
    pub eye: [f32; 3],
    pub target: [f32; 3],
    pub fov_y_deg: f32,
    pub near: f32,
    pub far: f32,
}

#[derive(Serialize, Clone, Debug)]
pub struct SeaPreset {
    pub zenith: [f32; 3],
    pub horizon: [f32; 3],
    pub absorb: [f32; 3],
    pub scatter: [f32; 3],
    pub light_dir: [f32; 3],
    pub light_color: [f32; 3],
    pub light_spec_power: f32,
    pub orb_gain: f32,
    pub foam_color: [f32; 3],
}

#[derive(Serialize, Clone, Debug)]
pub struct SceneSpec {
    pub name: String,
    pub look: Look,
    pub cameras: Vec<Cam>,
    pub sea: Option<SeaPreset>,
    pub shadow_res: u32,
    pub width: u32,
    pub height: u32,
    pub msaa: u32,
}

pub const WIDTH: u32 = 640;
pub const HEIGHT: u32 = 360;
pub const SHADOW_RES: u32 = 2048;

fn norm(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / l, v[1] / l, v[2] / l]
}

fn day_look() -> Look {
    Look {
        sun_dir: norm([0.45, 0.8, 0.35]),
        sun_color: [1.55, 1.5, 1.35],
        sky: [0.30, 0.38, 0.52],
        ground: [0.10, 0.10, 0.10],
        ambient: 1.0,
        clear: [0.09, 0.11, 0.14],
        bloom: 0.65,
        exposure: 1.0,
        shadows: true,
        shadow_center: [0.0, 0.0, 0.0],
        shadow_half: 12.0,
        bias_slope: 0.0028,
        bias_min: 0.0008,
    }
}

pub fn sea_preset(preset: &str) -> (Look, SeaPreset) {
    let mut l = day_look();
    l.shadows = false;
    match preset {
        "sunset" => {
            l.sun_dir = norm([-0.8, 0.22, 0.55]);
            l.sun_color = [3.2, 1.45, 0.55];
            l.sky = [0.55, 0.35, 0.4];
            l.ground = [0.18, 0.12, 0.1];
            l.clear = [0.62, 0.36, 0.28];
            let s = SeaPreset {
                zenith: [0.20, 0.22, 0.45],
                horizon: [1.1, 0.5, 0.28],
                absorb: [0.55, 0.16, 0.11],
                scatter: [0.05, 0.12, 0.17],
                light_dir: l.sun_dir,
                light_color: [7.0, 3.0, 1.1],
                light_spec_power: 380.0,
                orb_gain: 1.6,
                foam_color: [1.0, 0.8, 0.65],
            };
            (l, s)
        }
        "night" => {
            l.sun_dir = norm([0.5, 0.55, -0.6]);
            l.sun_color = [0.28, 0.34, 0.55];
            l.sky = [0.05, 0.07, 0.14];
            l.ground = [0.02, 0.025, 0.04];
            l.clear = [0.015, 0.025, 0.06];
            l.bloom = 0.9;
            let s = SeaPreset {
                zenith: [0.01, 0.02, 0.07],
                horizon: [0.04, 0.06, 0.13],
                absorb: [0.70, 0.22, 0.14],
                scatter: [0.004, 0.012, 0.03],
                light_dir: l.sun_dir,
                light_color: [9.0, 10.5, 14.0],
                light_spec_power: 900.0,
                orb_gain: 2.4,
                foam_color: [0.45, 0.5, 0.65],
            };
            (l, s)
        }
        _ => {
            l.sun_dir = norm([0.35, 0.72, -0.4]);
            let s = SeaPreset {
                zenith: [0.22, 0.45, 0.9],
                horizon: [0.7, 0.82, 0.95],
                absorb: [0.45, 0.09, 0.06],
                scatter: [0.08, 0.28, 0.36],
                light_dir: l.sun_dir,
                light_color: [9.0, 8.4, 7.4],
                light_spec_power: 700.0,
                orb_gain: 1.0,
                foam_color: [1.0, 1.0, 1.0],
            };
            (l, s)
        }
    }
}

pub fn scene_spec(name: &str, preset: &str, n: u32) -> SceneSpec {
    let cam = |name, eye, target, fov| Cam { name, eye, target, fov_y_deg: fov, near: 0.1, far: 200.0 };
    let mut look = day_look();
    let mut sea = None;
    let cameras = match name {
        "balls" => {
            look.shadow_half = 11.0;
            vec![cam("main", [6.5, 6.5, 8.0], [0.0, 0.8, 0.0], 45.0)]
        }
        "boxes" => {
            look.shadow_half = 10.0;
            vec![cam("main", [8.0, 5.0, 11.5], [0.0, 1.5, 0.0], 45.0)]
        }
        "ragdolls" => {
            look.shadow_half = 11.0;
            vec![cam("main", [5.5, 4.6, 6.5], [0.0, 0.5, 0.0], 45.0)]
        }
        "water" => {
            look.shadow_half = 9.0;
            vec![cam("main", [0.0, 9.5, 11.5], [0.0, 0.0, 0.0], 45.0)]
        }
        "sea" => {
            let (l, s) = sea_preset(preset);
            look = l;
            sea = Some(s);
            look.shadow_half = 14.0;
            vec![cam("main", [-6.5, 7.5, 8.5], [1.5, -0.6, -0.5], 50.0)]
        }
        "ref" => {
            let s = (n.max(1) as f32 / 48.0).sqrt();
            look.shadow_half = 9.0 * s + 6.0;
            vec![cam("main", [0.0, 8.5 * s + 3.0, 15.0 * s + 5.0], [0.0, 0.0, 0.0], 45.0)]
        }
        _ => {
            // "game": representative scene, three cameras with different visibility
            look.shadow_half = 26.0;
            look.sun_dir = norm([0.5, 0.6, 0.45]);
            vec![
                cam("wide", [0.0, 24.0, 34.0], [0.0, 0.0, 0.0], 45.0),
                cam("close", [4.0, 2.4, 9.0], [2.0, 1.0, 2.0], 55.0),
                cam("sparse", [30.0, 3.0, -30.0], [40.0, 1.0, -48.0], 45.0),
            ]
        }
    };
    SceneSpec { name: name.into(), look, cameras, sea, shadow_res: SHADOW_RES, width: WIDTH, height: HEIGHT, msaa: 4 }
}
