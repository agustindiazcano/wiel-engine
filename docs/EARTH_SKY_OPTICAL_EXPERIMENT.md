# Local experiment: daylight cloud optical depth

Baseline local db55b418 (public v0.1.3 a565b33). **Only the visible Earth-sky background in PHOTOREAL day/sunset, eye view, near-clear storm state.** No change to scene lighting, fog/visibility, geometry, material shading, gameplay, alternate view, sky reflections, or public repositories. Night, TOASTER, alien, space and storm paths keep the original formulas. This is a restricted quality-path change, not a weather system and not a full volumetric simulation.

## Method
Primary inspiration: Schneider and Vos, *The Real-Time Volumetric Cloudscapes of Horizon Zero Dawn* (SIGGRAPH 2015), https://www.guerrilla-games.com/read/the-real-time-volumetric-cloudscapes-of-horizon-zero-dawn; Bruneton and Neyret, *Precomputed Atmospheric Scattering* (2008), https://doi.org/10.1111/j.1467-8659.2008.01245.x. Those papers solve substantially more complete light transport; this deliberately cheaper renderer keeps two 2D density evaluations of five value-noise octaves, no extra texture, draw call, CPU pass, or geometry.

Redistribute the existing five octave weights from the previous 0.5/0.25/0.125/... decay to [0.46,.25,.14,.09,.06], and slightly change projected frequency/coverage. Evaluate density in current and sun-shifted coordinates, same fixed two-sample budget for cloudy pixels. Define bounded nonnegative view and solar optical thicknesses with an artist-calibrated directional density difference; T=exp(-tau), opacity=(1-T_view) times horizon fade. Direct illumination uses T_sun and a bounded forward-brightening term. Ambient color mixes a neutral diffuse bounce with the existing zenith radiance (cloud-water droplets scatter broadly across visible wavelengths). Coefficients are art calibration, not measured cloud microphysics. A changing coverage can change the number of pixels executing the second density evaluation; “same worst-case sample count” is not an exact cost claim.

## Verified
- Actual native SwiftShader wgpu compute run extracts the committed WGSL function and compares 4,096 combinations to independent f64 arithmetic of optical coefficients; 496 zero-clear-opacity checks, finite bounds; max errors opacity1.288e-7, direct3.551e-7, rim1.262e-7. This verifies the arithmetic, not atmospheric-model accuracy.
- Isolated actual 960×540 fixture: day/away/sunset local high-pass luma standard deviation (subtract Gaussian sigma4px) .688/.859/1.251 → 2.176/2.352/3.088 codes. That only measures contrast, not quality; visual review selected sharper lit boundaries and cooler internal shade. Same camera opposite azimuth, fixed cloud field, mean RGB difference 3.551 → 6.057. Final refactor actual decoded pixels identical to K. Night/TOASTER/alien/space/storm pixel-identical. Alternate non-eye paths bypassed by shader guard, not exercised as gameplay tests.
- Actual game unchanged mesh/draw counts (day horizon 38 draws /174,164 triangles; up/sunset27 /124,216; night28/128,208; TOASTER16/58,366). Day horizon204,652 pixels changed, up415,038, sunset412,512, night/TOASTER zero. Lower quarter of day horizon pixel-identical. Other up-view lower-quarter includes background sky. Repeated A/A and B/B pixel-identical.
- Software-only synchronized captures, game A/B/A/B wall seconds 12.199/11.509/12.021/13.175, peak child RSS KiB586088/605336/596964/597312; includes startup and five PNGs. Sky-heavy native ten-PNG fixture A/B/A/B 2.942/2.687/3.311/3.007 s, cumulative child RSS235428 KiB. No physical GPU FPS, thermal, or latency claim.
- Each version's own 2x native box-reduced reference: candidate RMSE slightly higher on each of five daylight views (.425/.439/.528/.429/.432 vs baseline .315/.332/.457/.343/.345 code units), still under 0.53/255. This measures static sampling sensitivity, not temporal aliasing or physical ground truth. More spatial structure has a sub-code-unit sampling tradeoff; actual temporal stability/target GPU remain unverified.
- 35 engine tests pass (31+2+2), cargo check all targets passes and shader audit native. No new dependencies or expenditure.

## Experiments rejected
A used unchanged low-frequency density/Beer-Lambert: brighter but flat. B expanded coverage, lacked internal contrast. C stronger directional shadow but overly broad and green-grey under the game palette. D aerial haze lost contrast. E softer coverage/shading but less detail. F unchanged opacity softened the effect. G/H trapezoid two-point slab opacity shaded too uniformly. I/J coarse three-layer integration blurred details. K selected based on actual fixtures plus game, preserved stronger spatial variation with neutral/zenith bounce. This is a pragmatic, low-budget visual layer, not a claim to production volumetric clouds. Future separate work: true 3D cloud fields and temporal derivative filtering only if measured budget permits. Existing successful game systems remain intact.

### Current main revalidation (2026-12-24)
On engine 0.1.5 / 3b2b47f, both neutral sky shader overrides rendered in the
same current binary and fixed-camera fixture. Day and sunset changed
380,694 and 321,324 pixels (of 518,400); the directional lighting variants
also changed. Night, alien, space, simulated storm and TOASTER images were
all pixel-identical. Both examples compile offline; 4,096 native software
Vulkan optical cases agree with the independent reference to maximum
3.56e-7 absolute error across the evaluated quantities. The comparison was
visually inspected. No scene-light, fog, gameplay, weapon or visibility
systems were touched. Background-only procedural approximation, not actual
volumetric cloud microphysics or real-GPU performance measurement.
