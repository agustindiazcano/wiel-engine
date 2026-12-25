//! Settings of the advanced renderer: what PHOTOREAL draws beyond its plain version, and how much
//! of it. Every effect can be turned off, and most of them cost nothing then.

/// Curve that maps scene light to the screen.
#[repr(u32)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum Tonemap {
    /// High contrast, the one of the plain modes.
    #[default]
    Aces = 0,
    /// Softer highlights that lose their color like film.
    Agx = 1,
    /// Keeps the hue and the colors of the materials (Khronos PBR Neutral).
    Neutral = 2,
}

/// `Quality::default()` is the plain PHOTOREAL, without any of this.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Quality {
    /// `false` draws the plain PHOTOREAL and ignores everything but the distances.
    pub advanced: bool,

    /// Side of the image that is drawn, over the one of the screen (0.5 to 1).
    pub render_scale: f32,
    /// Frames per second to hold by lowering the resolution. 0 leaves it fixed.
    pub target_fps: f32,
    /// Joins several frames: smooths edges and rebuilds the detail that `render_scale` takes away.
    pub taa: bool,
    /// 0 to 1.
    pub sharpen: f32,
    /// Shutter time over the time of a frame: 0 is off and 0.5 is film.
    pub motion_blur: f32,

    /// Side of the shadow map in texels.
    pub shadow_size: u32,
    /// 0 = one tap, 1 = nine taps, 2 = soft far from what casts them.
    pub shadow_filter: u32,
    /// Second shadow map for everything static up to 170 m away.
    pub far_shadows: bool,
    /// Short shadows traced on the screen, where small things touch the ground.
    pub contact_shadows: bool,
    /// Ambient occlusion on the screen: taps per pixel, or 0.
    pub ao_taps: u32,

    /// Reflections and ambient light from an image of the sky with clouds.
    pub environment: bool,
    /// Steps of the reflections of the scene on water, metal and wet ground, or 0.
    pub reflections: u32,
    /// Lets the game wet the ground (`Renderer::set_wetness`).
    pub wet_surfaces: bool,

    /// Steps of the light shafts, or 0.
    pub light_shafts: u32,
    /// Haze that settles near the ground, and distance that takes the color of the sky.
    pub height_fog: bool,
    pub cloud_shadows: bool,
    /// Levels of the glow around bright things, or 0.
    pub bloom_levels: u32,

    /// Relief of the ground and the walls.
    pub parallax: bool,
    /// 1 to 16.
    pub anisotropy: u16,
    /// Breaks the repetition of the ground from afar and adds grain up close.
    pub surface_detail: bool,

    /// Meters with full shading. Beyond them a shader with a fraction of the cost takes over.
    pub detail_distance: f32,
    /// Multiplies how far small things are drawn.
    pub draw_distance: f32,
    /// Multiplies the detail of the meshes.
    pub mesh_detail: f32,
    /// Multiplies how far grass is drawn. Read by the game.
    pub foliage: f32,

    pub tonemap: Tonemap,
    pub exposure: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub vignette: f32,
    pub grain: f32,
}

impl Default for Quality {
    fn default() -> Self {
        Self {
            advanced: false,
            render_scale: 1.0,
            target_fps: 0.0,
            taa: false,
            sharpen: 0.0,
            motion_blur: 0.0,
            shadow_size: 1024,
            shadow_filter: 1,
            far_shadows: false,
            contact_shadows: false,
            ao_taps: 0,
            environment: false,
            reflections: 0,
            wet_surfaces: false,
            light_shafts: 0,
            height_fog: false,
            cloud_shadows: false,
            bloom_levels: 0,
            parallax: true,
            anisotropy: 1,
            surface_detail: false,
            detail_distance: 1000.0,
            draw_distance: 1.0,
            mesh_detail: 1.0,
            foliage: 1.0,
            tonemap: Tonemap::Aces,
            exposure: 1.0,
            contrast: 1.0,
            saturation: 1.0,
            vignette: 1.0,
            grain: 0.0,
        }
    }
}

impl Quality {
    /// For integrated graphics: fewer pixels, rebuilt over time, and the cheapest of each effect.
    pub fn low() -> Self {
        Self {
            advanced: true,
            render_scale: 0.6,
            taa: true,
            sharpen: 0.6,
            shadow_filter: 0,
            environment: true,
            height_fog: true,
            cloud_shadows: true,
            bloom_levels: 4,
            parallax: false,
            surface_detail: true,
            detail_distance: 18.0,
            draw_distance: 0.8,
            mesh_detail: 0.7,
            foliage: 0.8,
            contrast: 1.08,
            saturation: 1.12,
            ..Self::default()
        }
    }

    pub fn medium() -> Self {
        Self {
            render_scale: 0.7,
            shadow_filter: 1,
            contact_shadows: true,
            ao_taps: 6,
            anisotropy: 2,
            detail_distance: 28.0,
            draw_distance: 1.0,
            mesh_detail: 0.85,
            foliage: 1.0,
            sharpen: 0.5,
            ..Self::low()
        }
    }

    pub fn high() -> Self {
        Self {
            render_scale: 0.85,
            shadow_size: 2048,
            far_shadows: true,
            ao_taps: 9,
            reflections: 14,
            wet_surfaces: true,
            bloom_levels: 5,
            parallax: true,
            anisotropy: 4,
            detail_distance: 45.0,
            draw_distance: 1.25,
            mesh_detail: 1.0,
            foliage: 1.25,
            sharpen: 0.4,
            ..Self::medium()
        }
    }

    pub fn ultra() -> Self {
        Self {
            render_scale: 1.0,
            shadow_filter: 2,
            ao_taps: 14,
            reflections: 24,
            light_shafts: 12,
            bloom_levels: 6,
            motion_blur: 0.25,
            anisotropy: 8,
            detail_distance: 80.0,
            draw_distance: 1.6,
            mesh_detail: 1.4,
            foliage: 1.6,
            sharpen: 0.35,
            ..Self::high()
        }
    }

    /// Everything, for powerful GPUs and captures.
    pub fn maximum() -> Self {
        Self {
            shadow_size: 4096,
            ao_taps: 24,
            reflections: 40,
            light_shafts: 24,
            motion_blur: 0.4,
            anisotropy: 16,
            detail_distance: 1000.0,
            draw_distance: 2.5,
            mesh_detail: 2.0,
            foliage: 2.2,
            ..Self::ultra()
        }
    }

    /// Whether some effect reads the depth of the scene before it is shaded.
    pub(crate) fn reads_screen(&self) -> bool {
        self.advanced && (self.contact_shadows || self.ao_taps > 0 || self.reflections > 0 || self.light_shafts > 0)
    }

    /// Whether the finished image is kept for the next frame.
    pub(crate) fn keeps_history(&self) -> bool {
        self.taa || self.reflections > 0
    }
}

/// Lowest side of the image that `Governor` reaches, over the one chosen.
const FLOOR: f32 = 0.6;
/// Frames between two decisions.
const PERIOD: usize = 8;

/// Holds the time of the GPU under a budget by changing the resolution. It goes down fast and comes
/// back slowly, so it does not oscillate.
#[derive(Clone, Debug)]
pub struct Governor {
    scale: f32,
    times: [f32; PERIOD],
    count: usize,
    calm: usize,
}

impl Default for Governor {
    fn default() -> Self {
        Self { scale: 1.0, times: [0.0; PERIOD], count: 0, calm: 0 }
    }
}

impl Governor {
    /// `ms` is the GPU time of the last frame. Returns the factor over the chosen resolution.
    pub fn step(&mut self, ms: f32, target_fps: f32) -> f32 {
        if target_fps <= 0.0 {
            *self = Self::default();
            return 1.0;
        }
        if ms <= 0.0 {
            return self.scale;
        }
        self.times[self.count % PERIOD] = ms;
        self.count += 1;
        if self.count % PERIOD != 0 {
            return self.scale;
        }
        let mut sorted = self.times;
        sorted.sort_unstable_by(f32::total_cmp);
        let slow = sorted[PERIOD * 3 / 4];
        // What is left of the frame is for the driver and the CPU.
        let budget = 1000.0 / target_fps * 0.90;
        let ratio = (budget / slow).sqrt();
        if slow > budget * 1.05 {
            self.scale = (self.scale * ratio.max(0.85)).max(FLOOR);
            self.calm = 0;
        } else if slow < budget * 0.80 {
            self.calm += 1;
            if self.calm >= 6 {
                self.scale = (self.scale * ratio.min(1.04)).min(1.0);
                self.calm = 0;
            }
        } else {
            self.calm = 0;
        }
        self.scale
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_governor_settles_under_the_budget() {
        let mut g = Governor::default();
        let mut scale = 1.0f32;
        // A scene of 24 ms with every pixel, 4 of them whatever the resolution
        let cost = |s: f32| 4.0 + 20.0 * s * s;
        for _ in 0..600 {
            scale = g.step(cost(scale), 60.0);
        }
        assert!(cost(scale) <= 1000.0 / 60.0, "{scale}");
        assert!(scale > 0.65, "{scale}");
        let settled = scale;
        for _ in 0..200 {
            scale = g.step(cost(scale), 60.0);
            assert!((scale - settled).abs() < 0.05);
        }
        // Light scenes get every pixel back, and off means off
        for _ in 0..3000 {
            scale = g.step(5.0, 60.0);
        }
        assert_eq!(scale, 1.0);
        g.step(100.0, 60.0);
        assert_eq!(g.step(100.0, 0.0), 1.0);
    }

    #[test]
    fn presets_go_from_less_to_more() {
        let all = [Quality::low(), Quality::medium(), Quality::high(), Quality::ultra(), Quality::maximum()];
        for pair in all.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            assert!(a.advanced && b.advanced);
            assert!(a.render_scale <= b.render_scale && a.shadow_size <= b.shadow_size && a.ao_taps <= b.ao_taps);
            assert!(a.detail_distance < b.detail_distance && a.draw_distance < b.draw_distance && a.foliage < b.foliage);
        }
        assert!(!Quality::default().advanced);
    }
}
