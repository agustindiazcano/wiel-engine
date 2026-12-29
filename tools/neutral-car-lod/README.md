# Static civilian concept-car optimization witness

Independent decorative product art research, not original car modeling, not a game asset registration, not an engine/runtime change. The purpose is to demonstrate that a professionally authored 3D asset can keep its material identity and close-view details while reducing triangle and vertex budgets. No vehicle behavior, game-world geometry, collision, visibility systems, or shared rendering code.

## Sources and license

- [CarConcept](https://github.com/KhronosGroup/glTF-Sample-Assets/tree/main/Models/CarConcept), Eric Chadwick / Darmstadt Graphics Group GmbH, ©2024, CC BY 4.0. Adapted from Unity Fan's CC0 Concept Car 004. Original model, textures, and appearance belong to the credited creators. [Original documentation and attribution](https://raw.githubusercontent.com/KhronosGroup/glTF-Sample-Assets/main/Models/CarConcept/README.md), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), [separate Khronos mark notice](https://raw.githubusercontent.com/KhronosGroup/glTF-Sample-Assets/main/LICENSES/LicenseRef-LegalMark-Khronos.txt). No raw original or modified asset is distributed in this repository. Pinned original 11,778,688 bytes, SHA256 c272098089d78c5cd9fd9f24ff50ee8acf8d932c55f2d55fc10adb6c8998966b.
- [meshoptimizer v1.3](https://github.com/zeux/meshoptimizer/tree/v1.3), Arseny Kapoulkine, MIT; [official attribute-aware simplification documentation](https://meshoptimizer.org/). A few pinned source files are fetched for local C++ compilation; not vendored.
- [Appearance-driven Automatic 3D Model Simplification, 2021](https://research.nvidia.com/publication/2021-04_appearance-driven-automatic-3d-model-simplification) motivates validating appearance from multiple held-out views. Its differentiable method is not implemented here. [Textured Mesh Simplification, 2025](https://arxiv.org/abs/2409.15458v2) provides further background. We use the existing open-source index-only QEM algorithm and a separate empirical gate.

## Method

Static source: 97 objects, 109 material primitives, 213,347 triangles, 162,766 accessor vertices. Candidate ladder uses meshopt_simplifyWithAttributes separately per material primitive, with border locking, absolute approximate error parameter, source normals, tangents and both UV layers. The three error limits .0008/.002/.006 are **algorithmic approximate errors**, not guaranteed metric Hausdorff bounds. The index-only output reuses original complete retained vertex tuples (no displaced/new vertices), compacts vertices and indices and copies all embedded image data byte-for-byte. All material and material-variant bindings and transforms are preserved.

We reject a component unless all its material groups pass bidirectional area-stratified Sobol samples (2,048 screen, 4,096 held-out, 8,192 independent final): p95 distance ≤2.5 mm, max sampled distance ≤15 mm, corner-normal p95 ≤12°, transformed wrapped UV0 phase p95 ≤0.05 cycles for this asset's repeat texture samplers, UV1 atlas coordinate p95 ≤0.01, no degenerate/invalid faces. Select the passing option with the fewest triangles per component; revert to original if none passes. This is a discrete measured allocation, not an optimality proof. The source is known and checksum-pinned; this is intentionally not an arbitrary glTF importer.

Direct triangle nearest-point queries use VTK static cell locator, split by same object/material; triangle corner normals and UVs are interpolated barycentrically. Aggregate quantiles are area-weighted. Coincident thin surfaces may produce rare nearest-neighbor normal/UV ambiguity, even for source-to-source identity; don't interpret maximum corner-normal discrepancy as a demonstrated flipped triangle. Multi-view visual QA and material continuity remain mandatory.

## Observed results

| | Source | Gated static output |
|---|---:|---:|
| triangles | 213,347 | 119,549 |
| vertices | 162,766 | 109,394 |
| GLB bytes | 11,778,688 | 8,689,372 |

- 43.96% fewer triangles; 32.79% fewer vertices; 26.23% smaller binary; 0 new degenerate triangles or zero-length retained normals. All 14 original embedded image byte ranges unchanged. 97 of 97 imported object triangle corner attributes match the independently accepted arm exactly. The exact assembled output SHA256 is 766d54631380e776de2c41ce7835e84546369e4c0cf2db5d368c0f94d9575b3c.
- Actual final aggregate QA: 884,736 area-stratified samples/direction across 108 object/material groups; p95 sampled distance 1.052 / 1.050 mm, RMS .455 / .454 mm, p95 authored corner normal error 2.495° / 2.485°. Worst selected material-group p95 geometry 2.0794 mm, maximum sampled 7.6989 mm, p95 normal 11.2921°, phase p95 .048974 cycles (UV0) and .00164447 (UV1). No invalid geometry. Three measured static silhouette IoUs .999604, .999647, .999969 at 960×720; geometric mask only, not transparency or gameplay visibility.
- 96-sample CPU Cycles matched front/rear/wheel views. Independent visual review passed, with small specular differences and clearcoat noise noted. The original artist's detailed materials and geometry are the basis of the visual quality. This does not establish GPU FPS or adoption in production.
- Negative controls: Blender weighted collapse 123,837 triangles yielded ~6.4mm overall p95 and visually broken window/pillar reflections despite high silhouette IoU; aggressive was worse; nearest custom-normal transfer on four rims failed conservative normal gate. A blanket meshopt .002 candidate reached 89,377 tris and good global p95, but some thin detail/UV groups failed the close-view gate. Kept safer component-specific choices instead of selecting the smallest number.

## Reproduction

Python numpy, scipy, VTK (these were available locally; not engine dependencies), Blender 4.3.2 CPU, C++ compiler. Run locally in this directory. Source fetch is public, $0, with observed SHA verification. Build on Linux; on macOS a dynamic library suffix/compile command may need adaptation. No paid service.

```sh
python fetch_source.py
cd meshopt-lib && g++ -O3 -fPIC -shared -std=c++11 simplifier.cpp allocator.cpp -o libmeshopt.so && cd ..
python meshopt_static.py .006 meshopt006
python meshopt_static.py .002 meshopt002
python meshopt_static.py .0008 meshopt0008
for m in reference meshopt006 meshopt002 meshopt0008; do
  blender -b --factory-startup --disable-autoexec -P studio.py -- "$m" geometry
done
python qa/gate.py results source/CarConcept.glb
python make_choices.py
python meshopt_static.py gated meshopt-gated results/choices.json
python verify_meshopt.py meshopt002 meshopt006 meshopt0008 meshopt-gated
blender -b --factory-startup --disable-autoexec -P studio.py -- meshopt-gated geometry
python verify_assembly.py
python qa/gate.py results source/CarConcept.glb --aggregate-only
for m in reference meshopt-gated; do
  blender -b --factory-startup --disable-autoexec -P studio.py -- "$m" skipgeom
  blender -b --factory-startup --disable-autoexec -P studio.py -- "$m" skipgeom mask
done
python silhouette_metrics.py meshopt-gated
```

`make_choices.py` contains the pinned, independently verified selection; the preceding gate regenerates its metrics and selection. Optional `unbranded` display flag replaces branded tire-sidewall material (both color and normal artwork) with neutral rubber and shallow procedural rings in both arms, in addition to neutralizing the plate and steering emblem. This presentation-only material change does not enter the geometric/attribute evaluations. No endorsement or affiliation implied. Reproducible selected numerical evidence is under evidence/. No raw meshes or copyrighted/third-party texture bundles are published here.
