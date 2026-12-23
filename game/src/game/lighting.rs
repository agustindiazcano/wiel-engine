//! Light, fog and sky of each map.

use glam::Vec3;

use toaster_engine::lighting::{Lighting, SceneLook, Sky, View};
use toaster_engine::types::TimeOfDay;
use crate::game::ids::MapId;

/// Look of the frame. `storm` (0 clear, 1 scorched) and `flash` only matter on BLACKSTORM; `space`
/// is the angular radius (sine) of the planet while the scene is in orbit.
pub fn look(time_of_day: TimeOfDay, map: MapId, storm: f32, flash: f32, space: Option<f32>, view: View) -> SceneLook {
    let storm = if map == MapId::Blackstorm { storm.clamp(0.0, 1.0) } else { 0.0 };
    let mut lighting = lighting_preset(time_of_day, map);
    if map == MapId::Blackstorm {
        lighting = lighting.blend(storm_preset(), storm, flash.clamp(0.0, 1.5));
    }
    if space.is_some() {
        lighting = space_preset();
    }
    if view == View::Thermal {
        // Even light and no haze: the sensor sees through the night.
        lighting = Lighting { sun_dir: Vec3::new(0.35, 0.85, -0.40).normalize(), sun_color: [0.34; 3], ambient: 0.55, sky_color: [0.36; 3], ground_color: [0.22; 3], fog_color: [0.10; 3], fog_start: 700.0, fog_end: 3000.0, flashlight: 0.0 };
    }
    SceneLook {
        lighting,
        sky: Sky { time_of_day, alien: map == MapId::AlienHive, scorched: storm, space },
        clear_water: matches!(map, MapId::Carrier | MapId::Fortress),
        view,
        scene: map as u32,
    }
}

fn lighting_preset(time_of_day: TimeOfDay, map_id: MapId) -> Lighting {
    match map_id {
        MapId::EarthOutpost => match time_of_day {
            TimeOfDay::Day => Lighting {
                sun_dir: Vec3::new(0.55, 0.78, 0.30).normalize(),
                sun_color: [1.05, 0.96, 0.82],
                ambient: 0.44,
                sky_color: [0.48, 0.60, 0.78],
                ground_color: [0.24, 0.19, 0.13],
                fog_color: [0.58, 0.64, 0.70],
                fog_start: 48.0,
                fog_end: 148.0,
                flashlight: 0.0,
            },
            TimeOfDay::Sunset => Lighting {
                sun_dir: Vec3::new(0.84, 0.27, -0.47).normalize(),
                sun_color: [1.25, 0.66, 0.36],
                ambient: 0.34,
                sky_color: [0.55, 0.32, 0.44],
                ground_color: [0.20, 0.12, 0.09],
                fog_color: [0.52, 0.30, 0.26],
                fog_start: 38.0,
                fog_end: 130.0,
                flashlight: 0.45,
            },
            TimeOfDay::Night => Lighting {
                sun_dir: Vec3::new(-0.42, 0.72, -0.55).normalize(),
                sun_color: [0.22, 0.34, 0.58],
                ambient: 0.18,
                sky_color: [0.08, 0.13, 0.24],
                ground_color: [0.03, 0.04, 0.06],
                fog_color: [0.04, 0.06, 0.11],
                fog_start: 26.0,
                fog_end: 105.0,
                flashlight: 1.0,
            },
        },
        MapId::NeonCity => match time_of_day {
            TimeOfDay::Day => Lighting {
                sun_dir: Vec3::new(0.35, 0.82, 0.45).normalize(),
                sun_color: [0.92, 0.90, 0.86],
                ambient: 0.50,
                sky_color: [0.55, 0.60, 0.70],
                ground_color: [0.20, 0.20, 0.22],
                fog_color: [0.58, 0.61, 0.67],
                fog_start: 50.0,
                fog_end: 170.0,
                flashlight: 0.0,
            },
            TimeOfDay::Sunset => Lighting {
                sun_dir: Vec3::new(0.82, 0.30, -0.48).normalize(),
                sun_color: [1.30, 0.55, 0.35],
                ambient: 0.32,
                sky_color: [0.50, 0.28, 0.45],
                ground_color: [0.16, 0.10, 0.12],
                fog_color: [0.42, 0.22, 0.32],
                fog_start: 40.0,
                fog_end: 150.0,
                flashlight: 0.5,
            },
            TimeOfDay::Night => Lighting {
                sun_dir: Vec3::new(-0.30, 0.80, -0.52).normalize(),
                sun_color: [0.26, 0.27, 0.44],
                ambient: 0.36,
                sky_color: [0.26, 0.17, 0.38],
                ground_color: [0.15, 0.08, 0.15],
                fog_color: [0.07, 0.04, 0.11],
                fog_start: 36.0,
                fog_end: 140.0,
                flashlight: 1.0,
            },
        },
        // Clear pre-strike sky; `look` blends toward `storm_preset()`.
        MapId::Blackstorm => Lighting {
            sun_dir: Vec3::new(0.30, 0.80, 0.52).normalize(),
            sun_color: [1.12, 1.04, 0.92],
            ambient: 0.46,
            sky_color: [0.62, 0.68, 0.78],
            ground_color: [0.25, 0.22, 0.18],
            fog_color: [0.60, 0.67, 0.78],
            fog_start: 70.0,
            fog_end: 215.0,
            flashlight: 0.0,
        },
        // Jungle: humid green air.
        MapId::Jungle => match time_of_day {
            TimeOfDay::Day => Lighting {
                sun_dir: Vec3::new(0.38, 0.80, 0.34).normalize(),
                sun_color: [1.16, 1.06, 0.80],
                ambient: 0.46,
                sky_color: [0.52, 0.62, 0.56],
                ground_color: [0.20, 0.22, 0.12],
                fog_color: [0.55, 0.64, 0.54],
                fog_start: 30.0,
                fog_end: 140.0,
                flashlight: 0.0,
            },
            TimeOfDay::Sunset => Lighting {
                sun_dir: Vec3::new(0.76, 0.32, -0.50).normalize(),
                sun_color: [1.32, 0.68, 0.34],
                ambient: 0.34,
                sky_color: [0.46, 0.36, 0.38],
                ground_color: [0.18, 0.13, 0.08],
                fog_color: [0.52, 0.36, 0.24],
                fog_start: 28.0,
                fog_end: 125.0,
                flashlight: 0.4,
            },
            TimeOfDay::Night => Lighting {
                sun_dir: Vec3::new(-0.40, 0.72, -0.50).normalize(),
                sun_color: [0.20, 0.32, 0.42],
                ambient: 0.20,
                sky_color: [0.09, 0.15, 0.20],
                ground_color: [0.03, 0.05, 0.04],
                fog_color: [0.03, 0.06, 0.065],
                fog_start: 20.0,
                fog_end: 95.0,
                flashlight: 1.0,
            },
        },
        // Antarctica: low sun and blowing snow.
        MapId::Antarctica => match time_of_day {
            TimeOfDay::Day => Lighting {
                sun_dir: Vec3::new(0.62, 0.50, 0.44).normalize(),
                sun_color: [0.92, 0.88, 0.82],
                ambient: 0.46,
                sky_color: [0.56, 0.68, 0.86],
                ground_color: [0.38, 0.42, 0.48],
                fog_color: [0.72, 0.79, 0.87],
                fog_start: 34.0,
                fog_end: 165.0,
                flashlight: 0.0,
            },
            TimeOfDay::Sunset => Lighting {
                sun_dir: Vec3::new(0.80, 0.26, -0.46).normalize(),
                sun_color: [1.20, 0.62, 0.42],
                ambient: 0.36,
                sky_color: [0.44, 0.42, 0.62],
                ground_color: [0.28, 0.24, 0.32],
                fog_color: [0.60, 0.46, 0.50],
                fog_start: 30.0,
                fog_end: 150.0,
                flashlight: 0.35,
            },
            TimeOfDay::Night => Lighting {
                sun_dir: Vec3::new(-0.42, 0.66, -0.52).normalize(),
                sun_color: [0.22, 0.34, 0.50],
                ambient: 0.26,
                sky_color: [0.10, 0.18, 0.28],
                ground_color: [0.07, 0.10, 0.14],
                fog_color: [0.05, 0.085, 0.13],
                fog_start: 24.0,
                fog_end: 115.0,
                flashlight: 1.0,
            },
        },
        // Open sea: clear air, so the ship is seen from far away.
        MapId::Carrier => match time_of_day {
            TimeOfDay::Day => Lighting {
                sun_dir: Vec3::new(0.46, 0.66, 0.52).normalize(),
                sun_color: [1.22, 1.14, 1.00],
                ambient: 0.50,
                sky_color: [0.52, 0.66, 0.86],
                ground_color: [0.16, 0.22, 0.26],
                fog_color: [0.62, 0.72, 0.82],
                fog_start: 260.0,
                fog_end: 1150.0,
                flashlight: 0.0,
            },
            TimeOfDay::Sunset => Lighting {
                sun_dir: Vec3::new(0.62, 0.22, 0.75).normalize(),
                sun_color: [1.45, 0.70, 0.34],
                ambient: 0.38,
                sky_color: [0.52, 0.40, 0.52],
                ground_color: [0.16, 0.12, 0.14],
                fog_color: [0.72, 0.42, 0.30],
                fog_start: 220.0,
                fog_end: 1050.0,
                flashlight: 0.3,
            },
            TimeOfDay::Night => Lighting {
                sun_dir: Vec3::new(-0.42, 0.62, 0.66).normalize(),
                sun_color: [0.26, 0.36, 0.56],
                ambient: 0.24,
                sky_color: [0.10, 0.16, 0.28],
                ground_color: [0.03, 0.05, 0.08],
                fog_color: [0.035, 0.055, 0.10],
                fog_start: 140.0,
                fog_end: 760.0,
                flashlight: 1.0,
            },
        },
        // Fortress island: early sun over the sea, a little haze.
        MapId::Fortress => match time_of_day {
            TimeOfDay::Day => Lighting {
                sun_dir: Vec3::new(0.62, 0.46, -0.58).normalize(),
                sun_color: [1.32, 1.10, 0.84],
                ambient: 0.50,
                sky_color: [0.52, 0.62, 0.78],
                ground_color: [0.16, 0.22, 0.26],
                fog_color: [0.70, 0.73, 0.76],
                fog_start: 180.0,
                fog_end: 1000.0,
                flashlight: 0.0,
            },
            TimeOfDay::Sunset => Lighting {
                sun_dir: Vec3::new(0.62, 0.22, 0.75).normalize(),
                sun_color: [1.45, 0.70, 0.34],
                ambient: 0.38,
                sky_color: [0.52, 0.40, 0.52],
                ground_color: [0.16, 0.12, 0.14],
                fog_color: [0.72, 0.42, 0.30],
                fog_start: 180.0,
                fog_end: 1000.0,
                flashlight: 0.3,
            },
            TimeOfDay::Night => Lighting {
                sun_dir: Vec3::new(0.46, 0.60, -0.62).normalize(),
                sun_color: [0.20, 0.29, 0.48],
                ambient: 0.62,
                sky_color: [0.055, 0.085, 0.16],
                ground_color: [0.030, 0.038, 0.055],
                fog_color: [0.020, 0.030, 0.058],
                fog_start: 170.0,
                fog_end: 900.0,
                flashlight: 0.6,
            },
        },
        // LV-2: thin ochre air by day, cold and industrial by night.
        MapId::Refinery => match time_of_day {
            TimeOfDay::Day => Lighting {
                sun_dir: Vec3::new(-0.48, 0.70, -0.52).normalize(),
                sun_color: [1.08, 0.94, 0.76],
                ambient: 0.42,
                sky_color: [0.50, 0.52, 0.58],
                ground_color: [0.26, 0.20, 0.15],
                fog_color: [0.58, 0.50, 0.42],
                fog_start: 55.0,
                fog_end: 190.0,
                flashlight: 0.25,
            },
            TimeOfDay::Sunset => Lighting {
                sun_dir: Vec3::new(-0.66, 0.42, -0.62).normalize(),
                sun_color: [1.22, 0.70, 0.42],
                ambient: 0.36,
                sky_color: [0.38, 0.36, 0.50],
                ground_color: [0.20, 0.13, 0.10],
                fog_color: [0.40, 0.27, 0.25],
                fog_start: 45.0,
                fog_end: 175.0,
                flashlight: 0.55,
            },
            TimeOfDay::Night => Lighting {
                sun_dir: Vec3::new(-0.40, 0.74, -0.54).normalize(),
                sun_color: [0.24, 0.30, 0.46],
                ambient: 0.24,
                sky_color: [0.12, 0.15, 0.26],
                ground_color: [0.06, 0.05, 0.06],
                fog_color: [0.05, 0.055, 0.09],
                fog_start: 32.0,
                fog_end: 130.0,
                flashlight: 1.0,
            },
        },
        MapId::AlienHive => match time_of_day {
            TimeOfDay::Day => Lighting {
                sun_dir: Vec3::new(0.45, 0.72, 0.38).normalize(),
                sun_color: [0.68, 0.86, 0.84],
                ambient: 0.34,
                sky_color: [0.18, 0.34, 0.38],
                ground_color: [0.06, 0.09, 0.08],
                fog_color: [0.14, 0.24, 0.26],
                fog_start: 30.0,
                fog_end: 115.0,
                flashlight: 0.45,
            },
            TimeOfDay::Sunset => Lighting {
                sun_dir: Vec3::new(0.80, 0.28, -0.52).normalize(),
                sun_color: [1.15, 0.38, 0.48],
                ambient: 0.26,
                sky_color: [0.34, 0.16, 0.36],
                ground_color: [0.08, 0.05, 0.07],
                fog_color: [0.22, 0.12, 0.20],
                fog_start: 26.0,
                fog_end: 105.0,
                flashlight: 0.65,
            },
            TimeOfDay::Night => Lighting {
                sun_dir: Vec3::new(-0.38, 0.70, -0.58).normalize(),
                sun_color: [0.14, 0.32, 0.36],
                ambient: 0.14,
                sky_color: [0.04, 0.11, 0.14],
                ground_color: [0.02, 0.04, 0.04],
                fog_color: [0.02, 0.05, 0.06],
                fog_start: 20.0,
                fog_end: 90.0,
                flashlight: 1.0,
            },
        },
    }
}

/// Sky scorched by the nanite cloud: almost no sun, fires bounce red light off the ground.
fn storm_preset() -> Lighting {
    Lighting {
        sun_dir: Vec3::new(0.20, 0.90, 0.36).normalize(),
        sun_color: [0.12, 0.12, 0.15],
        ambient: 0.40,
        sky_color: [0.16, 0.15, 0.19],
        ground_color: [0.16, 0.06, 0.04],
        fog_color: [0.035, 0.034, 0.042],
        fog_start: 24.0,
        fog_end: 125.0,
        flashlight: 1.0,
    }
}

/// Vacuum: hard sun, no haze.
fn space_preset() -> Lighting {
    Lighting {
        sun_dir: Vec3::new(0.52, 0.46, 0.72).normalize(),
        sun_color: [1.25, 1.18, 1.08],
        ambient: 0.34,
        sky_color: [0.34, 0.40, 0.50],
        ground_color: [0.16, 0.16, 0.18],
        fog_color: [0.0, 0.0, 0.0],
        fog_start: 4000.0,
        fog_end: 5000.0,
        flashlight: 0.0,
    }
}
