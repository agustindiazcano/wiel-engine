//! Shape of the clear sea (`SceneLook::clear_water`): a sum of waves and up to two whirlpools. The
//! water shader draws the same formula (`waves` in common.wgsl), so what floats where `Sea::surface`
//! says is where the eye sees the water.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3};

pub const MAX_WAVES: usize = 8;
pub const MAX_WHIRLPOOLS: usize = 2;
/// Vectors of the scene uniform.
pub const SEA_VECTORS: usize = 15;

/// How light meets the water. The last two are Agustin Diaz-Cano's formulas, ported from his ocean
/// demo with its default numbers; each is a variant of the known technique named here.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Optics {
    /// Fresnel by Schlick, absorption by Beer-Lambert.
    #[default]
    Standard = 0,
    /// Reflection `(1 - cos)^(phi^2)` (Schlick with another exponent) and the "light brake"
    /// `1 - (S / 0.25)^phi` for the color of the depth, with golden ripples and caustics.
    Golden = 1,
    /// The same with the reflection curve `phi^(-(pi/2) / theta)`, "sapito".
    Sapito = 2,
}

/// Height `height * sin(number . p - phase)`, or the crested shape of `Sea::hooke`.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Wave {
    /// Heading times wave number (radians per meter).
    pub number: Vec2,
    /// Radians. Grows with the time, at the angular speed of the wave.
    pub phase: f32,
    pub height: f32,
    /// Exponent of the crest. Only `Sea::hooke` uses it.
    pub pressure: f32,
}

/// Funnel `-depth / (1 + (r / radius)^1.65)` with three spiral arms, gone at `REACH` radii.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Whirlpool {
    pub at: Vec2,
    pub radius: f32,
    /// 0 takes it away.
    pub depth: f32,
    /// Phase of the arms in radians. Growing, they turn from +X to +Z.
    pub turn: f32,
    /// Flattens the bottom of the funnel: `-depth (1 + k) / (1 + k + (r / radius)^1.65)`.
    pub saturation: f32,
}

impl Whirlpool {
    /// Radii from the center to still water.
    pub const REACH: f32 = 5.0;

    /// 1 around the funnel, 0 from `REACH` radii on.
    pub fn fade(&self, r: f32) -> f32 {
        1.0 - smoothstep(Self::REACH * 0.5, Self::REACH, r / self.radius)
    }

    fn height(&self, p: Vec2) -> f32 {
        let q = p - self.at;
        let s = q.length() / self.radius.max(0.01);
        if self.depth == 0.0 || s >= Self::REACH {
            return 0.0;
        }
        let arms = 0.06 * (3.0 * q.y.atan2(q.x) + 3.77 * s - self.turn).sin() * smoothstep(0.15, 1.0, s);
        self.depth * (arms - (1.0 + self.saturation) / (1.0 + self.saturation + s.powf(1.65))) * self.fade(q.length())
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Sea {
    pub waves: [Wave; MAX_WAVES],
    pub whirlpools: [Whirlpool; MAX_WHIRLPOOLS],
    /// Diaz-Cano's "Hooke crest", from 0 (plain sines) to 1: `(1 - |sin|)^pressure`.
    pub hooke: f32,
    /// Second harmonic that rounds the troughs ("silk").
    pub silk: f32,
    pub optics: Optics,
}

/// Height and derivative of a wave of 1 m at `phase`.
fn profile(phase: f32, pressure: f32, hooke: f32, silk: f32) -> (f32, f32) {
    let (s, c) = phase.sin_cos();
    if hooke == 0.0 && silk == 0.0 {
        return (s, c);
    }
    let (s2, c2) = (2.0 * phase).sin_cos();
    let u = (1.0 - s.abs()).max(1e-4);
    let (smooth, sharp) = (s + silk * 0.8 * c2, (u.powf(pressure) - 0.45) * 2.15);
    let (d_smooth, d_sharp) = (c - silk * 1.6 * s2, -2.15 * pressure * u.powf(pressure - 1.0) * s.signum() * c);
    (smooth + (sharp - smooth) * hooke, d_smooth + (d_sharp - d_smooth) * hooke)
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Sea {
    /// Four deep-water waves of up to `height` meters: what `SceneLook::waves` shows. `waveAt` in
    /// web/npm/index.js has the same numbers.
    pub fn swell(height: f32, time: f32) -> Self {
        let mut sea = Self::default();
        let table = [(0.2271, 0.0827, 1.539, 0.42), (0.3674, -0.1713, 1.993, 0.24), (0.2886, 0.6190, 2.587, 0.13), (-0.3980, 1.0934, 3.377, 0.06)];
        for (w, (x, z, speed, share)) in sea.waves.iter_mut().zip(table) {
            *w = Wave { number: Vec2::new(x, z), phase: time * speed, height: share * height, pressure: 1.0 };
        }
        sea
    }

    /// Height of the water at `p` (x, z) and its slope along x and z.
    pub fn surface(&self, p: Vec2) -> Vec3 {
        let mut out = Vec3::ZERO;
        for w in self.waves.iter().filter(|w| w.height != 0.0) {
            let (s, c) = profile(w.number.dot(p) - w.phase, w.pressure, self.hooke, self.silk);
            out += Vec3::new(s, c * w.number.x, c * w.number.y) * w.height;
        }
        for w in self.whirlpools.iter().filter(|w| w.depth != 0.0 && p.distance(w.at) < w.radius * Whirlpool::REACH) {
            const E: f32 = 0.1;
            let h = w.height(p);
            out += Vec3::new(h, (w.height(p + Vec2::X * E) - h) / E, (w.height(p + Vec2::Y * E) - h) / E);
        }
        out
    }

    /// No water rises above this.
    pub fn crest(&self) -> f32 {
        let top = if self.hooke == 0.0 { 1.0 } else { 1.1825 } + 0.8 * self.silk;
        self.waves.iter().map(|w| w.height.abs()).sum::<f32>() * top + self.whirlpools.iter().map(|w| w.depth.abs() * 0.06).sum::<f32>()
    }

    /// The order `waves` reads in common.wgsl.
    pub fn pack(&self) -> [[f32; 4]; SEA_VECTORS] {
        let mut out = [[0.0; 4]; SEA_VECTORS];
        for (i, w) in self.waves.iter().enumerate() {
            let (group, k) = (i / 4, i % 4);
            out[group][k] = w.number.x;
            out[2 + group][k] = w.number.y;
            // Small angles keep their precision in the shader.
            out[4 + group][k] = w.phase.rem_euclid(TAU);
            out[6 + group][k] = w.height;
            out[11 + group][k] = w.pressure;
        }
        for (i, w) in self.whirlpools.iter().enumerate() {
            out[8 + i] = [w.at.x, w.at.y, w.radius.max(0.01), w.depth];
            out[10][i] = w.turn.rem_euclid(TAU);
            out[14][i] = w.saturation;
        }
        out[10][2] = self.whirlpools.iter().any(|w| w.depth != 0.0) as u32 as f32;
        out[10][3] = self.waves[4..].iter().any(|w| w.height != 0.0) as u32 as f32;
        out[13] = [self.hooke, self.silk, self.optics as u32 as f32, 0.0];
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Sea {
        let mut sea = Sea::swell(1.0, 7.3);
        sea.waves[5] = Wave { number: Vec2::new(0.9, -0.4), phase: 2.0, height: 0.2, pressure: 1.0 };
        sea.whirlpools[0] = Whirlpool { at: Vec2::new(4.0, -3.0), radius: 5.0, depth: 2.5, turn: 1.0, saturation: 0.0 };
        sea
    }

    #[test]
    fn slopes_match_the_heights_and_nothing_passes_the_crest() {
        let sea = sample();
        for k in 0..400 {
            let p = Vec2::from_angle(k as f32 * 2.4) * (k as f32 * 0.09 + 0.3);
            let s = sea.surface(p);
            let e = 0.02;
            let dx = (sea.surface(p + Vec2::X * e).x - sea.surface(p - Vec2::X * e).x) / (2.0 * e);
            let dz = (sea.surface(p + Vec2::Y * e).x - sea.surface(p - Vec2::Y * e).x) / (2.0 * e);
            assert!((s.y - dx).abs() < 0.12 && (s.z - dz).abs() < 0.12, "{p}: {s} vs {dx} {dz}");
            assert!(s.x <= sea.crest());
        }
    }

    #[test]
    fn crested_waves_keep_their_slope_and_their_limit() {
        let mut sea = Sea { hooke: 0.65, silk: 0.273, ..Sea::swell(1.0, 3.1) };
        sea.waves.iter_mut().for_each(|w| w.pressure = 1.25);
        let e = 0.01;
        let far = (0..500)
            .filter(|&k| {
                let p = Vec2::from_angle(k as f32 * 2.4) * (k as f32 * 0.09);
                let s = sea.surface(p);
                assert!(s.x <= sea.crest());
                let dx = (sea.surface(p + Vec2::X * e).x - sea.surface(p - Vec2::X * e).x) / (2.0 * e);
                (s.y - dx).abs() > 0.05
            })
            .count();
        // Only at the crests, where the slope jumps
        assert!(far < 25, "{far}");
    }

    #[test]
    fn a_whirlpool_is_deepest_at_its_center_and_ends() {
        let mut sea = Sea::default();
        assert_eq!((sea.crest(), sea.surface(Vec2::ONE)), (0.0, Vec3::ZERO));
        sea.whirlpools[1] = Whirlpool { at: Vec2::X, radius: 4.0, depth: 2.0, turn: 0.0, saturation: 0.25 };
        assert!((sea.surface(Vec2::X).x + 2.0).abs() < 1e-4);
        assert!(sea.surface(Vec2::new(5.0, 0.0)).x > -1.3);
        assert_eq!(sea.surface(Vec2::new(21.5, 0.0)).x, 0.0);
    }
}
