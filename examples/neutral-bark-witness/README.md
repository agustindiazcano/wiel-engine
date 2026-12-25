# Neutral bark material asset witness (experimental)

Standalone decorative trunk asset pair. No game code, camera behavior, interaction, renderer, configuration, or production defaults are changed. The left image is uniform vertex color and the right image uses spatial diffuse color from CC0 Tree Bark 03. The comparison uses the actual generic Wiel Engine v0.1.5 renderer (pinned 3b2b47f750632a0d112b96b17097dae6dbab5aa0), SwiftShader Vulkan software rasterization; not an in-game screenshot or GPU performance benchmark.

![Matched whole and macro renders](native-comparison.jpg)

Both GLBs: 15,898 vertices, 31,792 triangles, exactly 637,084 file bytes. Same positions/normals/indices/material; only linear COLOR_0 RGB values change. Actual importer packed vertex buffer 317,960 bytes / index buffer 190,752 bytes, no added texture objects. Repeat images decoded bit-identically. Against an independently evaluated continuous diffuse triplanar target, area-weighted sRGB display-code MAE 17.50 → 10.92 on 127,168 sampled surface points. Not a photorealistic texture, high-frequency detail is limited by vertex spacing; no UV/roughness/normal-map implementation or hardware speedup claimed.

To reproduce the diffuse bake, download the CC0 1K diffuse JPEG for [Tree Bark 03 by Rob Tuytel / Poly Haven](https://polyhaven.com/a/tree_bark_03), and verify SHA256 from the accompanying metrics. Run `python bake_color.py uniform.glb <diffuse-jpeg> baked-check.glb` using NumPy and Pillow. The script changes only the existing RGB vertex color bytes. The resulting file was verified byte-identical to baked.glb. The materials/crops are illustrative, not calibrated to a tree species.

Source: Poly Haven CC0, Rob Tuytel, Tree Bark 03, 1m nominal texture. Separate optical surface gradient normal experiment (Mikkelsen JCGT 2020, https://jcgt.org/published/0009/03/04/) numerically improved angular error but was not visually convincing enough to include here.
