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
    /// The same light with the range of an outdoor photograph: a stronger sun against a weaker and
    /// bluer fill, and cleaner air. Alien and burnt skies keep more of their own.
    pub(crate) fn photographic(self, sky: &Sky) -> Lighting {
        if sky.space.is_some() {
            return self;
        }
        let own = if sky.alien { 0.5 } else { 1.0 } * (1.0 - sky.scorched.clamp(0.0, 1.0));
        let (sun, warm, fill, blue, clear) = match sky.time_of_day {
            TimeOfDay::Day => (1.50, [1.04, 1.0, 0.90], 0.74, [0.66, 0.88, 1.16], 1.45),
            TimeOfDay::Sunset => (1.45, [1.04, 0.98, 0.88], 0.96, [0.92, 0.97, 1.16], 1.35),
            TimeOfDay::Night => (1.35, [0.90, 1.0, 1.10], 0.88, [0.86, 0.96, 1.12], 1.25),
        };
        let k = |v: f32| 1.0 + (v - 1.0) * own;
        let tint = |c: [f32; 3], t: [f32; 3], by: f32| [c[0] * k(t[0] * by), c[1] * k(t[1] * by), c[2] * k(t[2] * by)];
        // Dusty air stays the color of its dust.
        let [r, _, b] = self.fog_color;
        let dusty = ((r / b.max(1e-3) - 0.9) * 3.0).clamp(0.0, 1.0);
        let air = blue.map(|v| 1.0 + (v - 1.0) * (1.0 - dusty));
        // Suns that are already strong would burn the sand.
        let sun = 1.0 + (sun - 1.0) * (1.75 - 0.75 * self.sun_color[1]).clamp(0.4, 1.0);
        Lighting {
            sun_color: tint(self.sun_color, warm, sun),
            ambient: self.ambient * k(fill),
            sky_color: tint(self.sky_color, blue, 1.0),
            fog_color: tint(self.fog_color, air, 0.94),
            fog_start: self.fog_start * k(clear),
            fog_end: self.fog_end * k(clear),
            ..self
        }
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_photographic_light_has_more_contrast_and_leaves_space_alone() {
        let plain = Lighting { sun_dir: Vec3::Y, sun_color: [1.0, 0.95, 0.8], ambient: 0.4, sky_color: [0.5, 0.6, 0.8], ground_color: [0.2; 3], fog_color: [0.6, 0.65, 0.7], fog_start: 50.0, fog_end: 150.0, flashlight: 0.0 };
        for time_of_day in [TimeOfDay::Day, TimeOfDay::Sunset, TimeOfDay::Night] {
            let l = plain.photographic(&Sky { time_of_day, ..Default::default() });
            assert!(l.sun_color[1] > plain.sun_color[1] && l.ambient < plain.ambient && l.fog_end > plain.fog_end);
            let storm = plain.photographic(&Sky { time_of_day, scorched: 1.0, ..Default::default() });
            assert_eq!(storm.fog_end, plain.fog_end);
        }
        assert_eq!(plain.photographic(&Sky { space: Some(0.4), ..Default::default() }).ambient, plain.ambient);
    }
}
