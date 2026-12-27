# Static joint-texture footprint filtering (offline witness)

This is a direct single-scatter isotropic GGX diagnostic on a flat chart under fixed directional illumination and view, not a full render, dynamic-cache, GPU performance or aesthetic claim. Source: actual CC0 Rounded Square Tiled Wall, Charlotte Baglioni, 2024, Poly Haven, https://polyhaven.com/a/rounded_square_tiled_wall; repeat 2×2m (1024² texels, 1.953125mm/texel). Exact 1K files official CDN:
- https://dl.polyhaven.org/file/ph-assets/Textures/jpg/1k/rounded_square_tiled_wall/rounded_square_tiled_wall_nor_gl_1k.jpg (as source/normal.jpg, MD5 4a859d09f5de779734e363e024495095)
- https://dl.polyhaven.org/file/ph-assets/Textures/jpg/1k/rounded_square_tiled_wall/rounded_square_tiled_wall_rough_1k.jpg (as source/rough.jpg, MD5 3909fceba48f97b5623ea5a2e35b2621)
- https://dl.polyhaven.org/file/ph-assets/Textures/jpg/1k/rounded_square_tiled_wall/rounded_square_tiled_wall_diff_1k.jpg (as source/color.jpg, MD5 014ffe734d6165fa323c4eac031d9985).
Source bytes pinned via SHA256 in script and report; no asset redistribution needed. Normal decode OpenGL RGB linear map, upper hemisphere, normalized; roughness linear, source range .396–.961 (unchanged). Color decoded sRGB→linear. Illustrative dielectric F0=.04, alpha=r², fixed unit direct light, single-scatter GGX reflected radiance with simple Lambert base; no geometric shadowing or multiscatter, measured material, absolute photometry claim.

## Exact discrete-footprint integration
Because shading is nonlinear, averaging normal, roughness and color then shading does not generally equal jointly shading each texel then filtering the radiance. Do not lose normal–roughness–color correlations. For an axis-aligned rectangular footprint over a piecewise constant chart, cumulative radiance integral is bilinear within each texel cell. A float64 summed-area table at integer lattice boundaries, bilinearly evaluated at four fractional rectangle corners with inclusion–exclusion, gives weighted mean exactly for this model up to numerical roundoff. Rectangular footprints only; clamped chart interior, not wrapping, perspective, rotated footprints, dynamic lighting or magnification interpolation. Cached data is specific to the exact shading and source. For aligned disjoint integral-size regular blocks, reshape/reduce is exact and avoids the full SAT allocation; benchmarks show it is preferable for one-time full-grid computation.

## Actual measured result
Three fixed angle cases on the genuine source: mirror35, grazing65, and held-out light/view orientation. 4096 random fractional rectangles, sizes2–64 texels, exact results vs independent intersected-cell weights max absolute ~7.1e−12. Naive average attributes underestimates specular mean 19.72% /7.42% and overestimates heldout7.07%; not a general brightness shift. Cached SAT query batch approximately 24–39× (latest concurrent run) faster vs Python explicit weighted integration on this VM, excluding common shading and including neither GPU nor dynamic reuse. SAT build ~0.17–0.19s and ~33.62MB for four float64 channels. Break-even ~6–8.3k queries vs this oracle, subject to actual timings. Aligned disjoint grids compare against vectorized block mean, which avoids the SAT build; do not conflate this with dynamic general-purpose rendering acceleration. Numerical reference is discrete exact joint shaded texels, not a supersampled scene.
Whole-process peak RSS measured 470,852 KiB in latest complete benchmark (includes NumPy/Pillow, source, attributes, multiple tables and diagnostics; not a per-table or renderer memory claim). Seven unit tests (signed values, fractional edges, partition, block mean, constant shade, analytic GGX normal-incidence spec-only, invalid domains). Run:
```
OPENBLAS_NUM_THREADS=1 python -m unittest -q test_postshade
OPENBLAS_NUM_THREADS=1 python benchmark.py > metrics.json
```

Primary research:
- Crow, 1984, summed-area tables https://doi.org/10.1145/964965.808600
- Pharr et al., 2024 filtering after shading https://research.nvidia.com/labs/rtr/publication/pharr2024stochtex/
- Wronski, 2025 sample reuse https://research.nvidia.com/labs/rtr/publication/wronski2025quadcomm/ (magnification caveat)
- Akenine-Möller et al., 2025 collaborative filtering https://research.nvidia.com/labs/rtr/publication/akeninemoller2025collaborative/ (GPU lane communications, not implemented here)

A separate mathematical translated-footprint witness (48 frames, fixed illumination/view) compares point samples and pre-shaded attribute averaging with exact post-shading boxes on actual chart. Frame increment residual specular RMSE for widths2–12 texels: average-then-shade .001132 to .000640, point .006561 to .007111. This is a synthetic chart pan diagnostic, not native video, dynamic scene lighting or a temporal renderer validation. Reproduce via `python pan_witness.py > pan-metrics.json`.
