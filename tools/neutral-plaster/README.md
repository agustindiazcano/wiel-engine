# Neutral architectural plaster: scale-aware optical distribution witness

This is an offline, opt-in research tool for decorative materials. It does not touch the engine's shared renderer, actual game, visibility, gameplay, or defaults. No claim of measured GPU FPS, measured material BRDF, calibrated scanning or photorealistic whole-room geometry.

## Source and model

- White Plaster 02, Rob Tuytel, CC0: https://polyhaven.com/a/white_plaster_02 (1 m × 1 m).
- Beige Wall 002, Dimitrios Savva / Rico Cilliers, CC0: https://polyhaven.com/a/beige_wall_002 (3 m along its 1024-pixel width; texture images 1024 × 256). This is independent material data; only normal/roughness maps used numerically.
- Optional prior holdout Poly Wool Herringbone, colormass / Rico Cilliers, CC0: https://polyhaven.com/a/poly_wool_herringbone (1024 × 1045 in downloaded source).
- Olano and Baker, LEAN Mapping (2010), author bibliography https://userpages.cs.umbc.edu/olano/papers/index.html.
- Dupuy et al., LEADR Mapping (2013), https://doi.org/10.1145/2508363.2508422; author PDF https://perso.liris.cnrs.fr/victor.ostromoukhov/publications/pdf/SAsia2013-LEADR.pdf.
- Filtering Distributions of Normals for Shading Antialiasing (2016), https://research.nvidia.com/publication/2016-06_filtering-distributions-normals-shading-antialiasing.

For tangent-space authored normal n with positive n_z define tilt s=(n_x/n_z,n_y/n_z). Interpret the authored roughness r as local Beckmann alpha=max(.02,r²), an explicit illustrative choice, not measured optics. The local slope distribution is isotropic Gaussian with covariance alpha² I/2. With normalized positive equal-area texel weights, filter five raw moments [E(sx), E(sy), E(sx²+alpha²/2), E(sx sy), E(sy²+alpha²/2)]. Recover the covariance using E[ssᵀ]−E[s]E[s]ᵀ; filter raw moments rather than averaging covariances. The projected-area NDF is D(q)=P(q)(1+||q||²)². Compare directly to the exact finite mixture of the texel Gaussian PDFs, not a photograph. This estimates NDF only: no Smith masking, Fresnel, multiple scattering, BRDF or full pixel radiance, and no exact GGX convolution. Gaussian moments cannot recover arbitrary multimodal distributions; tested equal-moment counterexample is retained.

Mips integrate exact overlap of texel rectangles even for odd dimensions, direct from the base. Stratified alternative stores occupied mass + five unnormalized moments per fixed roughness bin, then divides by mass and combines weighted PDFs. Empty bins contribute zero. Source-specific quantile boundaries are trained solely on the left half; the right half supplies disjoint held-out footprints. Fixed weights and raw moments are linear under area filtering. Streaming emits one component and mip at a time. No claim of a production texture allocation.

## Results (CPU, one query-stage benchmark; separate Cycles material inspection)

Baseline 8 random footprint patches per configuration, actual 1K maps. Mean relative L2 NDF error (mean-only/diagonal/full covariance): white plaster 16²: 1.128/.532/.526%; 64²: 1.310/.651/.637%. Beige 16²: 6.106/2.978/.894%; 64²: 7.330/3.636/1.095%. Near-mirror held-out original angular queries at 20° and 60° respectively: beige mean-only 7.590%, 7.464% → full covariance .841%, .868%; white .428%, .440% → .552%, .544% **worse**. This invalidates unconditional deployment of the single-Gaussian approach.

The two-component correction on the exact original white regression patches improves to .284%/.257%; four .155%/.124% (these patches overlap training half, so regression only). Independent right-half holdout white near20/60 full covariance .641/.764% → two .282/.342% → four .143/.176%; beige .714/.822% → .631/.803% → .536/.762%. A few beige individual patches worsen: evaluate source-specific errors, avoid automatic defaults. The 1K five-channel f32 full mip pyramid is ~28MB; 2/4 components require 12/24 channels (~67/134MB), 2.4×/4.8× the storage; omitting level zero is not implemented in a runtime allocator. CPU timing is isolated approximate NDF evaluation of 847/1681 query directions with moments precomputed, not actual rendering speed or bit-identical acceleration. See JSON for measured medians, exact controls, negative results.

Separate Cycles witness uses official 4K source maps (sRGB diffuse; Non-Color roughness and OpenGL tangent normal) at the physical 1m repeat. Unchanged wall plane (2 triangles) and matched camera/area lights, matte mean albedo vs authored diffuse map vs diffuse+roughness+normal. Normal maps are shading detail, not displaced 3D wall shape; wide appearance mainly from photographed albedo. Blender is not using the NDF fit. They are independent demonstrations.

## Reproduce

Python 3.12+ with NumPy, Pillow; Matplotlib optional for figure. Blender 4.3 tested. Source maps are not vendored. Download CC0 maps from prefix `https://dl.polyhaven.org/file/ph-assets/Textures/jpg/{1k|4k}/{name}/{name}_{diff|nor_gl|rough}_{1k|4k}.jpg`. Verify MD5/SHA256 in `source-manifest.json`. Place 1K and 4K maps together in source directory. For optional textile use same 1K paths as other sources.

```sh
python -m unittest -v test_slope_moments.py
python benchmark.py --source /path/to/source --out benchmark.json
python angular.py --source /path/to/source --out angular.json
python stratified_benchmark.py --source /path/to/source --out stratified.json
python plot_density.py --source /path/to/source --out density.png
blender -b -t 3 -P plaster.py -- mapped macro /path/to/output /path/to/source/white_plaster_02_diff_4k.jpg /path/to/source/white_plaster_02_rough_4k.jpg /path/to/source/white_plaster_02_nor_gl_4k.jpg 1 1 white_plaster_02.json
```

Use modes matte/photo/mapped and shots overview/macro/oblique. All comparisons must use same samples, seed and exposure. Optional PLASTER_RENDER_SEED permits independent noise-control repeat. This research is not integrated into any game.

Independent QA: exact overlap-matrix replay of streamed weighted bins on odd 17×23 map differs at most 1.887e−15; per-level sum of bin weights deviates at most 1.776e−15. An adverse actual patch (white y=536, x=998, 16×17; 20°) still has mean-only .0563%, one .7976%, two .3746%, four .1837% relative NDF error. This defeats universal model selection; no oracle/fallback selection is implied. Wide render most detail comes from photographic diffuse; normal map contribution is subtle. No independent perceptual improvement from NDF filtering itself has yet been measured.

As a separate deterministic temporal check, a 16×32 footprint moves by 60 source texels along previously held-out right-half data while one half-vector direction varies analytically. In white plaster two-bin relative NDF error .150% versus one-bin .385% and mean-only .564%. RMS temporal differences of the NDF residual .0000343 versus .0000588 and .0000844. Beige two-bin decreases temporal residual RMS .001203 vs one-bin .001425 and mean-only .003433, yet worsens absolute fit 1.043% against one-bin .894%. This is not a frame-shimmer test or full light transport. Reproduce with `python temporal.py --source /path/to/source --out temporal.json`.

Actual repeated macro renders use independent seeds 7391 and 1823: high-pass (display luma minus Gaussian sigma=2px, 24px interior exclusion) pixel correlation matte .0834, photo .9770, mapped .9733. High-frequency detail therefore persists beyond render noise, chiefly from the source diffuse. Photo vs mapped normalized sRGB RMSE .00760 at overview and .01689 at macro. These are display-image diagnostics, not linear physical error, not a beauty score.

Second independent, physically uncalibrated raking-light rig (PLASTER_LIGHT_RIG=grazing; same wall/camera/exposure in both paired images): normal+roughness visibly changes directional relief and microcontrast compared with diffuse alone, confirmed independently. Surface remains planar; no actual displaced relief/occlusion measurement. This material validation is independent of numerical NDF fit. 11 renders total (6 regular, 3 independent-seed, 2 grazing); 9 tests pass. All offline CPU, no external spending.
