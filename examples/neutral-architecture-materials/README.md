# Neutral architectural floor and wall material witness

Isolated, decorative terracotta floor and brick wall sample. This changes no engine, gameplay, camera, simulation, runtime or production configuration. The actual neutral specimen was tested using generic renderer v0.1.6, exact commit 6cfaa5a93762ae5e21f897907878e01ede275d64, SwiftShader Vulkan software renderer. This is not an in-game scene nor a hardware GPU benchmark.

![Matched actual renderer comparison](comparison.jpg)

Each panel 3.2 m × 2.4 m, 15,805 vertices, 31,104 triangles. Uniform control and baked candidate both contain exactly 1,260,280 GLB bytes and use identical geometry, normals, material and indices; only RGB vertex colors differ, not buffer sizes. The existing generic importer accepts the RGB component of COLOR_0. The bake uses periodic physically scaled diffuse sampling, sRGB linearization, prefiltering, and bounded adaptive spacing based on actual diffuse gradient. For equal-count grids, independent area-weighted raw diffuse MAE improved .00452→.00361 on floor (~20.1%), .02216→.02079 on wall (~6.2%). These are offline sample errors, not perceptual beauty or runtime speed.

This is a temporary representation for an importer without arbitrary UV/PBR images. It is much denser than a two-triangle textured plane; it cannot represent fine per-pixel normals, roughness or height independently. A separate bounded relief variant was visually subtle and is not included here as the accepted asset.

## Reproduce
Requires Python, NumPy, SciPy, Pillow. Create reference/ and save the original 1K diffuse JPEGs from the author source below as floor-diff.jpg and wall-diff.jpg. Then run python bake_panels.py in this folder. This regenerates both the control and selected candidate and metrics.

- Terracotta Floor Tiles by Dimitrios Savva, Poly Haven CC0, 2.1m nominal coverage: https://polyhaven.com/a/terracotta_floor_tiles
  https://dl.polyhaven.org/file/ph-assets/Textures/jpg/1k/terracotta_floor_tiles/terracotta_floor_tiles_diff_1k.jpg
  SHA256 966ff423065e4a4ce9490864fba61fdb491985d4a2c60eb2b85181c7e7edcd5d
- Brick Wall 13 by Rob Tuytel, Poly Haven CC0, 2m nominal coverage: https://polyhaven.com/a/brick_wall_13
  https://dl.polyhaven.org/file/ph-assets/Textures/jpg/1k/brick_wall_13/brick_wall_13_diff_1k.jpg
  SHA256 8ea6dc05692e57f5601a14a192795cb5fb22f4547ec0fe7a0621b20591d06b1a
  Full source hash in bake-metrics.json.

Source dimension is physically mapped; material maps are photographic references, not a calibrated specimen.
