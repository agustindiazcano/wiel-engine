//! What the game decides about the look of a frame: sun, ambient light, fog and sky.

use glam::Vec3;

use crate::types::TimeOfDay;

/// Sun, hemisphere light and fog.
#[derive(Copy, Clone, Debug)]
pub struct Lighting {
    /// Unit vector to the sun, above the horizon.
    pub sun_dir: Vec3,
    pub sun_color: [f32; 3],
    pub ambient: f32,
    pub sky_color: [f32; 3],
    pub ground_color: [f32; 3],
    pub fog_color: [f32; 3],
    pub fog_start: f32,
    pub fog_end: f32,
    /// Strength of the player's flashlight (0..1).
    pub flashlight: f32,
}

/// Parameters of the procedural sky.
#[derive(Copy, Clone, Debug, Default)]
pub struct Sky {
    pub time_of_day: TimeOfDay,
    /// Alien world: gas giant and tinted haze.
    pub alien: bool,
    /// 0 = clear, 1 = covered by a black storm.
    pub scorched: f32,
    /// Angular radius (sine) of the planet when the scene is in space.
    pub space: Option<f32>,
}

/// What the scene is seen through.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Eye = 0,
    /// Black and white, with bright people.
    Thermal = 1,
    /// Amplified light in shades of green.
    NightVision = 2,
}

#[derive(Copy, Clone, Debug)]
pub struct SceneLook {
    pub lighting: Lighting,
    pub sky: Sky,
    /// Tints everything below y = 0 by the meters of water over it.
    pub clear_water: bool,
    /// Height of the waves that move the clear sea, in meters. 0 keeps the surface flat.
    pub waves: f32,
    /// Shapes the clear sea wave by wave, with whirlpools. Replaces `waves`.
    pub sea: Option<crate::sea::Sea>,
    pub view: View,
    /// Changes when the static world does: cached static shadows belong to one scene.
    pub scene: u32,
}

impl Lighting {
    /// Blends toward `b` by `t`, then adds a lightning flash to the sky terms.
    pub fn blend(self, b: Lighting, t: f32, flash: f32) -> Lighting {
        let a = self;
        let bolt = [0.85 * flash, 0.90 * flash, 1.15 * flash];
        let add = |c: [f32; 3]| [c[0] + bolt[0], c[1] + bolt[1], c[2] + bolt[2]];
        Lighting {
            sun_dir: a.sun_dir.lerp(b.sun_dir, t).normalize(),
            sun_color: add(mix3(a.sun_color, b.sun_color, t)),
            ambient: a.ambient + (b.ambient - a.ambient) * t + 0.25 * flash,
            sky_color: add(mix3(a.sky_color, b.sky_color, t)),
            ground_color: mix3(a.ground_color, b.ground_color, t),
            fog_color: { let f = mix3(a.fog_color, b.fog_color, t); [f[0] + 0.25 * bolt[0], f[1] + 0.25 * bolt[1], f[2] + 0.25 * bolt[2]] },
            fog_start: a.fog_start + (b.fog_start - a.fog_start) * t,
            fog_end: a.fog_end + (b.fog_end - a.fog_end) * t,
            flashlight: a.flashlight + (b.flashlight - a.flashlight) * t,
        }
    }
}

fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
