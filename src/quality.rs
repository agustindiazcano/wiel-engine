//! Settings of the advanced renderer: what PHOTOREAL draws beyond its plain version, and how much
//! of it. Every effect can be turned off, and most of them cost nothing then.

pub use crate::memory::CacheMode;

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

/// Screen-space anti-aliasing / temporal reconstruction mode.
#[repr(u32)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum AaMode {
    #[default]
    Off = 0,
    /// Fast Approximate Anti-Aliasing (single-pass, zero history).
    Fxaa = 1,
    /// Temporal Anti-Aliasing with subpixel jitter and Catmull-Rom history.
    Taa = 2,
}

/// Zero-cost artistic color grading look applied after tonemapping.
#[repr(u32)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum ColorGrade {
    #[default]
    Neutral = 0,
    /// Cool shadows, crisp daylight contrast.
    Tactical = 1,
    /// Warm highlights with subtle cinema shadow lift.
    Filmic = 2,
    /// Rich saturated greens/blues (Minecraft shader style).
    Vibrant = 3,
    /// Desaturated high-contrast wartime look.
    Gritty = 4,
}

/// Screen-space visibility bitmask AO & indirect lighting mode (SSILVB, Therrien et al. 2023).
#[repr(u32)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum GiMode {
    #[default]
    Off = 0,
    /// 32-bit visibility bitmask AO only (zero thin-object halos).
    SsilvbAo = 1,
    /// Bitmask AO + 1-bounce SSGI color bounce with SVGF edge-stopping denoise.
    SsilvbHalf = 2,
    /// High-sample SSILVB GI + stronger multi-bounce diffuse & specular coupling.
    SsilvbHigh = 3,
}

/// Sky cloud rendering mode (synced 2D or Nubis3-inspired SDF-accelerated 3D volumetric clouds).
#[repr(u32)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum CloudMode {
    Off = 0,
    #[default]
    Fast2D = 1,
    /// 12-step Nubis3-style 3D volumetric clouds with STBN jitter & powder multi-scattering.
    VolumetricLow = 2,
    /// 24-step Nubis3-style 3D volumetric clouds with dense silver-lining scattering.
    VolumetricHigh = 3,
}

/// 3D exponential-depth froxel volumetric fog & spotlight scattering quality.
#[repr(u32)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum FroxelMode {
    #[default]
    Off = 0,
    /// 80x45x32 exponential froxel grid (iGPU-friendly volumetric spotlights and shafts).
    Low = 1,
    /// 160x90x64 exponential froxel grid with 6-neighbor variance clipping.
    High = 2,
}

/// `Quality::default()` is the plain PHOTOREAL, without any of this.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Quality {
    /// `false` draws the plain PHOTOREAL and ignores everything but the distances.
    pub advanced: bool,

    /// Side of the image that is drawn, over the one of the screen (0.5 to 2.0; >1.0 = supersampling).
    pub render_scale: f32,
    /// Frames per second to hold by dynamically trimming cost and resolution. 0 leaves it fixed.
    pub target_fps: f32,
    /// Anti-aliasing mode (`Off`, `Fxaa`, `Taa`).
    pub aa: AaMode,
    /// Kept synchronized for callers that inspect TAA directly.
    pub taa: bool,
    /// 0 to 1.
    pub sharpen: f32,
    /// Shutter time over the time of a frame: 0 is off and 0.5 is film.
    pub motion_blur: f32,
    /// Per-object screen-space velocity vectors (`Rg16Float`) for moving units, vehicles, and creatures.
    pub object_velocity: bool,

    /// Side of the shadow map in texels (1024..8192).
    pub shadow_size: u32,
    /// 0 = one tap, 1 = nine taps, 2 = soft PCSS with STBN jitter.
    pub shadow_filter: u32,
    /// Second shadow map for everything static up to 170 m away.
    pub far_shadows: bool,
    /// Short shadows traced on the screen, where small things touch the ground.
    pub contact_shadows: bool,
    /// Ambient occlusion on the screen: taps per pixel, or 0.
    pub ao_taps: u32,
    /// SSILVB visibility bitmask AO & 1-bounce screen-space global illumination mode.
    pub gi_mode: GiMode,
    /// World-space spatial-hash radiance cache + lightweight compute SDF GI (no RT cores).
    pub world_gi: bool,
    /// Large-scale sky visibility (darkens interiors/overhangs, gates sky reflections & rain).
    pub skylighting: bool,
    /// Analytical soft capsule grounding shadows under nearby soldiers and vehicles.
    pub capsule_shadows: bool,

    /// Reflections and ambient light from an image of the sky with clouds.
    pub environment: bool,
    /// Steps of the reflections of the scene on water, metal and wet ground, or 0.
    pub reflections: u32,
    /// Mip-chain Rough SSR (glossy/satin reflections up to roughness 0.78 with virtual motion vectors).
    pub rough_ssr: bool,
    /// Staggered local environment / cubemap probes for zone-accurate reflections & interior bounce.
    pub local_probes: bool,
    /// Lets the game wet the ground (`Renderer::set_wetness`).
    pub wet_surfaces: bool,
    /// Animated concentric raindrop ripples in puddles + wet sheen on units/vehicles.
    pub wet_ripples: bool,
    /// Multi-scale GPU JONSWAP/TMA FFT ocean with Jacobian folding whitecaps & RGB caustics.
    pub fft_ocean: bool,
    /// Resolve opt-in water palettes against the current opaque HDR color and depth.
    pub water_refraction: bool,

    /// Steps of the light shafts, or 0.
    pub light_shafts: u32,
    /// 3D froxel volumetric fog & spotlights (`Off`, `Low` 80x45x32, `High` 160x90x64).
    pub volumetric_fog: FroxelMode,
    /// Stochastic Tile-Based Lighting (SRS) per-pixel evaluation budget (0 = classic 12-light path).
    pub srs_lights: u32,
    /// Physically based Linearly Transformed Cosines (LTC) rectangular/tube area lights.
    pub area_lights: bool,
    /// Haze that settles near the ground, and distance that takes the color of the sky.
    pub height_fog: bool,
    pub cloud_shadows: bool,
    /// Sky cloud mode (Off, Fast 2D, or Nubis3-style 3D volumetric clouds).
    pub cloud_mode: CloudMode,
    /// Physical Rayleigh/Mie sky scattering, aerial perspective, and synced cloud shadows.
    pub physical_sky: bool,
    /// Levels of the glow around bright things, or 0.
    pub bloom_levels: u32,
    /// Subtle reddish film emulsion halation around extreme HDR highlights (0..1).
    pub halation: f32,
    /// Post-pass thermal shimmer & shockwave distortion around fires, explosions and jet exhausts.
    pub heat_haze: bool,

    /// Relief of the ground and the walls.
    pub parallax: bool,
    /// Steep POM raymarch step count (`8` Medium, `12` High, `16` Ultra, `24` Overdrive).
    pub pom_steps: u32,
    /// Heightfield self-shadowing on POM surfaces (rocks, trenches, bricks, bark).
    pub pom_self_shadow: bool,
    /// Analytical soft shadows cast by dense smoke plumes onto terrain and units.
    pub smoke_shadows: bool,
    /// Grass bending around nearby actors/vehicles + wind sway in dynamic foliage shadows.
    pub grass_collision: bool,
    /// RAM-cached octahedral impostors replacing distant trees/palms/clouds with single quads.
    pub impostors: bool,
    /// Projected screen-space combat decals (bullet holes, scorches, craters, blood, acid).
    pub decals: bool,
    /// Explosions and fires simulated beforehand instead of soft puffs.
    pub smoke_sheets: bool,
    /// Relief, glints and light inside the snow, and depth in the ice (`MAT_SNOW`, `MAT_ICE`).
    pub snow_ice: bool,
    /// Compute GPU particles with screen-space depth collisions and curl turbulence.
    pub gpu_particles: bool,
    /// 1 to 16.
    pub anisotropy: u16,
    /// Breaks the repetition of the ground from afar and adds grain up close.
    pub surface_detail: bool,
    /// Hex-tiling anti-repetition and soft ground seam blending.
    pub terrain_blend: bool,
    /// Distance-attenuated WGSL Shader Twins (< 8 m, scaled by ADS zoom) for infinite close-up detail.
    pub shader_twins: bool,

    /// Meters with full shading. Beyond them a shader with a fraction of the cost takes over.
    pub detail_distance: f32,
    /// Multiplies how far small things are drawn.
    pub draw_distance: f32,
    /// Multiplies the detail of the meshes.
    pub mesh_detail: f32,
    /// Multiplies how far grass is drawn. Read by the game.
    pub foliage: f32,

    pub tonemap: Tonemap,
    /// Smoothly adapts exposure to scene brightness.
    pub auto_exposure: bool,
    pub color_grade: ColorGrade,
    pub exposure: f32,
    /// Display brightness/gamma calibration (`0.75..=1.35`, default `1.0`).
    pub gamma: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub vignette: f32,
    pub grain: f32,

    /// RAM caching policy (decoupled from GPU presets; defaults to `Auto` = Max Safe RAM).
    pub cache_mode: CacheMode,
}

impl Default for Quality {
    fn default() -> Self {
        Self {
            advanced: false,
            render_scale: 1.0,
            target_fps: 0.0,
            aa: AaMode::Off,
            taa: false,
            sharpen: 0.0,
            motion_blur: 0.0,
            object_velocity: false,
            shadow_size: 1024,
            shadow_filter: 1,
            far_shadows: false,
            contact_shadows: false,
            ao_taps: 0,
            gi_mode: GiMode::Off,
            world_gi: false,
            skylighting: false,
            capsule_shadows: false,
            environment: false,
            reflections: 0,
            rough_ssr: false,
            local_probes: false,
            wet_surfaces: false,
            wet_ripples: false,
            fft_ocean: false,
            water_refraction: false,
            light_shafts: 0,
            volumetric_fog: FroxelMode::Off,
            srs_lights: 0,
            area_lights: false,
            height_fog: false,
            cloud_shadows: false,
            cloud_mode: CloudMode::Fast2D,
            physical_sky: false,
            bloom_levels: 0,
            halation: 0.0,
            heat_haze: false,
            parallax: true,
            pom_steps: 8,
            pom_self_shadow: false,
            smoke_shadows: false,
            grass_collision: false,
            impostors: false,
            decals: false,
            smoke_sheets: false,
            snow_ice: false,
            gpu_particles: false,
            anisotropy: 1,
            surface_detail: false,
            terrain_blend: false,
            shader_twins: false,
            detail_distance: 1000.0,
            draw_distance: 1.0,
            mesh_detail: 1.0,
            foliage: 1.0,
            tonemap: Tonemap::Aces,
            auto_exposure: false,
            color_grade: ColorGrade::Neutral,
            exposure: 1.0,
            gamma: 1.0,
            contrast: 1.0,
            saturation: 1.0,
            vignette: 1.0,
            grain: 0.0,
            cache_mode: CacheMode::Auto,
        }
    }
}

impl Quality {
    /// Original v0.1.8 ULTRA preset preserved as a fast, crisp default alternative (100% scale,
    /// classic horizon AO, 2D clouds, 2048 PCSS shadows, 24-step SSR, 12-step shafts, ACES, no heavy GI/3D clouds).
    pub fn classic_ultra() -> Self {
        Self {
            advanced: true,
            render_scale: 1.0,
            aa: AaMode::Taa,
            taa: true,
            sharpen: 0.35,
            motion_blur: 0.25,
            object_velocity: false,
            shadow_size: 2048,
            shadow_filter: 2,
            far_shadows: true,
            contact_shadows: true,
            ao_taps: 14,
            gi_mode: GiMode::Off,
            world_gi: false,
            skylighting: false,
            capsule_shadows: false,
            environment: true,
            reflections: 24,
            rough_ssr: false,
            local_probes: false,
            wet_surfaces: true,
            wet_ripples: false,
            fft_ocean: false,
            water_refraction: false,
            light_shafts: 12,
            volumetric_fog: FroxelMode::Off,
            srs_lights: 0,
            area_lights: false,
            height_fog: true,
            cloud_shadows: true,
            physical_sky: false,
            cloud_mode: CloudMode::Fast2D,
            bloom_levels: 6,
            halation: 0.0,
            heat_haze: false,
            parallax: true,
            pom_steps: 8,
            pom_self_shadow: false,
            smoke_shadows: false,
            grass_collision: false,
            impostors: false,
            decals: false,
            smoke_sheets: false,
            snow_ice: false,
            gpu_particles: false,
            anisotropy: 8,
            surface_detail: true,
            terrain_blend: false,
            shader_twins: false,
            detail_distance: 80.0,
            draw_distance: 1.6,
            mesh_detail: 1.4,
            foliage: 1.6,
            tonemap: Tonemap::Aces,
            auto_exposure: false,
            color_grade: ColorGrade::Neutral,
            contrast: 1.08,
            saturation: 1.12,
            vignette: 1.0,
            ..Self::default()
        }
    }

    /// Preset 3: Integrated graphics — near-free SOTA look (physical sky, AgX, halation, hex-tiling,
    /// specular AA, multi-scatter GGX, micro-shadowing) at native 100% scale (downscaling is manual).
    pub fn low() -> Self {
        Self {
            advanced: true,
            render_scale: 1.0,
            aa: AaMode::Taa,
            taa: true,
            sharpen: 0.25,
            object_velocity: true,
            shadow_filter: 0,
            environment: true,
            wet_surfaces: true,
            wet_ripples: false,
            fft_ocean: false,
            water_refraction: false,
            srs_lights: 3,
            area_lights: false,
            volumetric_fog: FroxelMode::Off,
            height_fog: true,
            cloud_shadows: true,
            physical_sky: true,
            bloom_levels: 4,
            halation: 0.25,
            parallax: false,
            pom_steps: 0,
            impostors: true,
            anisotropy: 2,
            surface_detail: true,
            terrain_blend: true,
            shader_twins: false,
            detail_distance: 22.0,
            draw_distance: 0.85,
            mesh_detail: 0.75,
            foliage: 0.85,
            tonemap: Tonemap::Agx,
            auto_exposure: false,
            color_grade: ColorGrade::Neutral,
            contrast: 1.06,
            saturation: 1.08,
            vignette: 0.8,
            smoke_sheets: true,
            snow_ice: true,
            ..Self::default()
        }
    }

    /// Preset 4: Balanced — native 100% scale, adds SSILVB AO, Skylighting, contact & capsule shadows, far shadows, reflections, parallax, light shafts & Shader Twins.
    pub fn medium() -> Self {
        Self {
            render_scale: 1.0,
            shadow_filter: 1,
            far_shadows: true,
            contact_shadows: true,
            ao_taps: 6,
            gi_mode: GiMode::SsilvbAo,
            skylighting: true,
            capsule_shadows: true,
            reflections: 12,
            light_shafts: 6,
            srs_lights: 4,
            area_lights: true,
            volumetric_fog: FroxelMode::Off,
            bloom_levels: 5,
            parallax: true,
            pom_steps: 8,
            grass_collision: true,
            decals: true,
            anisotropy: 4,
            shader_twins: true,
            detail_distance: 36.0,
            draw_distance: 1.0,
            mesh_detail: 0.9,
            foliage: 1.0,
            sharpen: 0.3,
            ..Self::low()
        }
    }

    /// Preset 4: Upgraded former Ultra — native 100% scale, SSILVB 1-bounce SSGI, Nubis3 3D clouds, PCSS+STBN, wet ripples, heat haze, 2048 shadows, 24-step SSR.
    pub fn high() -> Self {
        Self {
            render_scale: 1.0,
            shadow_size: 2048,
            shadow_filter: 2,
            ao_taps: 14,
            gi_mode: GiMode::SsilvbHalf,
            world_gi: false,
            reflections: 24,
            rough_ssr: true,
            local_probes: true,
            wet_ripples: true,
            fft_ocean: true,
            water_refraction: true,
            light_shafts: 12,
            volumetric_fog: FroxelMode::Low,
            srs_lights: 4,
            area_lights: true,
            cloud_mode: CloudMode::VolumetricLow,
            bloom_levels: 6,
            halation: 0.35,
            heat_haze: true,
            motion_blur: 0.25,
            pom_steps: 12,
            pom_self_shadow: true,
            smoke_shadows: true,
            gpu_particles: true,
            anisotropy: 8,
            detail_distance: 80.0,
            draw_distance: 1.5,
            mesh_detail: 1.3,
            foliage: 1.5,
            sharpen: 0.35,
            ..Self::medium()
        }
    }

    /// Preset 5: New AAA Ultra — 4096 shadows, High SSILVB GI, High Nubis3 3D clouds, 40-step SSR, 20-step shafts, 16x aniso, long distances.
    pub fn ultra() -> Self {
        Self {
            shadow_size: 4096,
            ao_taps: 24,
            gi_mode: GiMode::SsilvbHigh,
            world_gi: true,
            reflections: 40,
            rough_ssr: true,
            local_probes: true,
            light_shafts: 20,
            volumetric_fog: FroxelMode::High,
            srs_lights: 4,
            area_lights: true,
            cloud_mode: CloudMode::VolumetricHigh,
            halation: 0.45,
            motion_blur: 0.35,
            pom_steps: 16,
            anisotropy: 16,
            detail_distance: 200.0,
            draw_distance: 2.2,
            mesh_detail: 1.8,
            foliage: 2.0,
            sharpen: 0.3,
            ..Self::high()
        }
    }

    /// Preset 6: OVERDRIVE ("PC Destroyer") — supersampling (150%, up to 200%), max shadows, 32-tap AO,
    /// 64-step reflections, 32-step shafts, and uncapped draw/foliage distances.
    pub fn overdrive() -> Self {
        Self {
            render_scale: 1.5,
            shadow_size: 4096,
            ao_taps: 32,
            reflections: 64,
            light_shafts: 32,
            pom_steps: 24,
            volumetric_fog: FroxelMode::High,
            srs_lights: 6,
            area_lights: true,
            halation: 0.55,
            motion_blur: 0.4,
            detail_distance: 1000.0,
            draw_distance: 3.0,
            mesh_detail: 2.5,
            foliage: 2.8,
            sharpen: 0.25,
            ..Self::ultra()
        }
    }

    /// Legacy alias kept for compatibility with older scripts/tests.
    pub fn maximum() -> Self {
        Self::overdrive()
    }

    /// Whether temporal anti-aliasing is enabled.
    pub fn uses_taa(&self) -> bool {
        self.aa == AaMode::Taa || self.taa
    }

    /// Keeps `aa` and legacy `taa` consistent after external mutation.
    pub fn normalized(mut self) -> Self {
        if self.aa == AaMode::Taa {
            self.taa = true;
        } else if self.taa && self.aa == AaMode::Off {
            self.aa = AaMode::Taa;
        } else {
            self.taa = false;
        }
        self
    }

    /// Whether some effect reads the depth of the scene before it is shaded.
    pub(crate) fn reads_screen(&self) -> bool {
        self.advanced && (self.contact_shadows || self.ao_taps > 0 || self.gi_mode != GiMode::Off || self.world_gi || self.skylighting || self.reflections > 0 || self.light_shafts > 0)
    }

    /// Whether the finished image is kept for the next frame.
    pub(crate) fn keeps_history(&self) -> bool {
        self.uses_taa() || self.reflections > 0 || self.world_gi || matches!(self.gi_mode, GiMode::SsilvbHalf | GiMode::SsilvbHigh)
    }

    /// Whether screen-space indirect lighting (SSGI / world SDF GI) is active.
    pub(crate) fn uses_ssgi(&self) -> bool {
        self.advanced && (self.world_gi || matches!(self.gi_mode, GiMode::SsilvbHalf | GiMode::SsilvbHigh))
    }

    /// Whether the history target needs a mip-chain for Rough SSR.
    pub(crate) fn uses_rough_ssr(&self) -> bool {
        self.advanced && self.rough_ssr && self.reflections > 0
    }

    /// Whether the per-object velocity pass (`Rg16Float`) is active for TAA or motion blur.
    pub(crate) fn uses_velocity(&self) -> bool {
        self.advanced && self.object_velocity && (self.uses_taa() || self.motion_blur > 0.0)
    }
}

/// Lowest side of the image that `Governor` reaches, over the one chosen.
const FLOOR: f32 = 0.6;
/// Frames between two decisions.
const PERIOD: usize = 8;

/// Dynamic performance regulator (`LUT-Opt` inspired): trims least-noticeable raymarch steps first
/// (volumetrics -> reflections -> AO) before reducing resolution, keeping frame times smooth.
#[derive(Clone, Debug)]
pub struct Governor {
    scale: f32,
    /// 0 = full quality, 1 = trim shafts, 2 = trim reflections, 3 = trim AO + scale down.
    trim: u8,
    times: [f32; PERIOD],
    count: usize,
    calm: usize,
}

impl Default for Governor {
    fn default() -> Self {
        Self { scale: 1.0, trim: 0, times: [0.0; PERIOD], count: 0, calm: 0 }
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
            if self.trim < 3 && slow < budget * 1.35 {
                self.trim += 1;
            } else {
                self.trim = 3;
                self.scale = (self.scale * ratio.max(0.85)).max(FLOOR);
            }
            self.calm = 0;
        } else if slow < budget * 0.80 {
            self.calm += 1;
            if self.calm >= 6 {
                if self.scale < 0.999 {
                    self.scale = (self.scale * ratio.min(1.04)).min(1.0);
                } else if self.trim > 0 {
                    self.trim -= 1;
                }
                self.calm = 0;
            }
        } else {
            self.calm = 0;
        }
        self.scale
    }

    /// Applies the current trim tier to a copy of `q` without altering the user's saved settings.
    pub fn adjust(&self, mut q: Quality) -> Quality {
        if self.trim >= 1 {
            if q.light_shafts > 6 {
                q.light_shafts = (q.light_shafts / 2).max(6);
            }
            if q.volumetric_fog == FroxelMode::High {
                q.volumetric_fog = FroxelMode::Low;
            }
            if q.cloud_mode == CloudMode::VolumetricHigh {
                q.cloud_mode = CloudMode::VolumetricLow;
            }
        }
        if self.trim >= 2 {
            if q.reflections > 8 {
                q.reflections = (q.reflections / 2).max(8);
            }
            if q.srs_lights > 4 {
                q.srs_lights = 4;
            }
            if q.gi_mode == GiMode::SsilvbHigh {
                q.gi_mode = GiMode::SsilvbHalf;
            }
            q.world_gi = false;
            q.rough_ssr = false;
            q.fft_ocean = false;
            q.pom_self_shadow = false;
        }
        if self.trim >= 3 && q.ao_taps > 6 {
            q.ao_taps = (q.ao_taps * 2 / 3).max(6);
        }
        q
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
        for _ in 0..800 {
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
        for _ in 0..4000 {
            scale = g.step(5.0, 60.0);
        }
        assert_eq!(scale, 1.0);
        assert_eq!(g.trim, 0);
        g.step(100.0, 60.0);
        assert_eq!(g.step(100.0, 0.0), 1.0);
    }

    #[test]
    fn presets_go_from_less_to_more() {
        let all = [Quality::low(), Quality::medium(), Quality::high(), Quality::ultra(), Quality::overdrive()];
        for pair in all.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            assert!(a.advanced && b.advanced);
            assert!(a.render_scale <= b.render_scale && a.shadow_size <= b.shadow_size && a.ao_taps <= b.ao_taps);
            assert!(a.detail_distance < b.detail_distance && a.draw_distance < b.draw_distance && a.foliage < b.foliage);
        }
        assert!(!Quality::default().advanced);
        assert!(Quality::overdrive().render_scale > 1.0);
    }
}
