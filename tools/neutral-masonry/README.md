# Neutral masonry relief / authored normal witness

Independent decorative material study; no changes to the engine renderer, game, collision, or production defaults. The witness uses public CC0 physical-material maps and a static solid gallery specimen. It does not model a building or a calibrated wall.

## Problem

The supplied GL normal is an **absolute target shading normal in the flat wall's authored frame**. Naively applying that map again in the tangent basis of a displaced low-resolution surface compounds the macro slopes and creates false diagonal facets. For this single planar UV chart, use the fixed object-space target directly, or re-express it in the actual triangle tangent frame:

`r = transpose([T B N]) * n_target`; `n_recovered = [T B N] * r`.

A target below the geometric hemisphere is incompatible and must be reported. Filtering a local residual texture across different triangle frames does not preserve this equation; the native witness filters the original target texture in its common frame before decomposition. This is not a replacement for generic tangent-space normal maps on arbitrary geometry. It does not remove the need for actual geometric depth, microshadow or silhouette detail.

## Source and methods

- [Slumped Mortar Brick](https://polyhaven.com/a/slumped_mortar_brick), Dimitrios Savva, Poly Haven, June 2026, [CC0 asset license](https://polyhaven.com/license), 1.77 × 1.77 m texture repeat. Four official 1024² JPEG maps are pinned by locally observed SHA-256 in `fetch_source.py`. The normalized displacement was mapped to an illustrative 12 mm 1st–99th percentile range (not measured height).
- [Micro-Mesh Construction, SIGGRAPH 2023](https://research.nvidia.com/publication/2023-08_micro-mesh-construction) motivates separating coarse and fine displacement; no specialized GPU pipeline is implemented.
- [Robust Cone Step Mapping, 2024](https://diglib.eg.org/items/72110813-71ae-4cb3-b438-c9b0f7fc5b7f) motivates distinguishing geometric relief and approximated shading. There is no cone stepping implementation here.

Resolution study: periodic 2px-smoothed height target; uniform and curvature-equidistributed rectilinear triangulation; exact per-triangle gradients. On actual source, equidistribution is only a modest improvement. Gaussian prefilter before downsampling (sigma 4.24px, half-power at coarse Nyquist) lowers geometric sampling error and visible false facets while retaining texture detail through the authored normal. Dense reference: 257×257 vertices / 131,072 surface tris; coarse: 65×65 / 8,192 (16× fewer triangles on the front surface). Finite normal-frame reconstruction diagnostic and quantized independent test. Source and normal map alignment verified.

## Reproduce (local only)

Python with numpy, scipy and Pillow; Blender 4.3.2 CPU optional; Rust wgpu 24, glam/pollster (standalone crate under native/). No required network after fetching maps and dependencies. In this directory:

```sh
python fetch_source.py
python analysis.py
python prefilter.py
python native/pack.py
python -m unittest -v test_witness.py
cargo build --manifest-path native/Cargo.toml --locked
mkdir -p native/renders
for view in main holdout close; do
  for mode in matte photo textured corrected target-direct; do
    native/target/debug/neutral-masonry-witness native/fixture/scene.ntl native/fixture/atlas.rgba8 native/fixture/materials.bin native/renders/$view "$view" "$mode" 8 960 720 1
  done
done
python native/measure.py
python native/verify.py
for view in front grazing; do
  for mode in matte flat naive corrected filtered dense; do
    blender -b --factory-startup --disable-autoexec -P render.py -- "$mode" "$view"
  done
done
python image_metrics.py
```

`textured` means naive full tangent normal layered on macro geometry. `corrected` reconstructs the authored object-frame target; `target-direct` uses the direct authored normal as an independent control. Native standalone model is 8,192 front tris, 8,708 total including decorative backing/floor, one draw, 5,257 vertices. Texture payload 16,777,212 bytes (three 1024² RGBA8 mip chains); no claim of a shipping compression ratio. Pure static direct BRDF, no GI or game/real-GPU performance claim; actual software Vulkan (SwiftShader) evidence in `evidence/`.

## Observed results

- Exact independent continuous sample test (200k points, unsmoothed source): naive p95 normal error 14.94° at 8,192 tris; frame-corrected 8-bit signed quantization p95 0.274°. No negative target hemisphere samples. Adaptive tessellation lowers held-out height RMSE only ~1.4%, so retain uniform.
- Native same geometry/textures/cameras: corrected and target-direct max absolute linear RGB difference <=7.45e−8 across three views; 1, 3, 4 display pixels differ by at most one code; zero diagnostic magenta pixels. Outside wall exactly unchanged. This does not claim full physical target precision.
- Blender dense-reference central ROI display RGB RMSE (includes Monte Carlo noise): front naive .04733 → prefiltered corrected .03132; grazing .06729 → .05552. Flat mapped .03303 and .06376. Real geometric shadows at the deepest cavities still differ. Corrected coarse remains an approximation.
- Five scoped tests passed. Independent visual reviewer saw removal of repeated triangular facets but noted missing deep grazing relief. No production integration or GPU-FPS claim.

The native code is self-contained and not linked into the engine. It should be treated as a reproducible neutral material experiment, not a change to shared shading or map geometry.
