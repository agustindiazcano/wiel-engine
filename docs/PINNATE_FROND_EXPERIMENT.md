# Local botanical frond geometry experiment

Question: can a static compound-leaf asset gain believable curvature and smooth
illumination without using dense geometry or a new shader?

Primary methodological reference: Prusinkiewicz et al., *The Use of Positional
Information in the Modeling of Plants*, SIGGRAPH 2001,
https://www.algorithmicbotany.org/papers/positional.sig2001.html.
Also Mündermann et al., *Modeling lobed leaves*, CGI 2003,
https://www.algorithmicbotany.org/papers/leaves.cgi2003.html.
These motivate gradual positional variation, branching axes and deformed leaf
surfaces. This implementation is an illustrative procedural model, NOT their
algorithm, a measured species, or a morphogenesis simulation.

Rachis uses a curved polynomial, and leaflet width follows a tapered
\(\sin^p(\pi s)\) profile. Seeded leaflets are attached along the central
axis with upper tip taper and modest asymmetry. A local coordinate sheet
uses transverse quadratically bowed cross-sections and longitudinal curvature.
Normals are derived from finite differences of this same surface, not a
flat-face normal. Endpoints have unique vertices (no degenerate triangles).
The same indexed triangle sheets can face either direction. Material is the
existing foliage material; no new texture, shader, physics, scene defaults or
per-frame CPU workload. Flat=2 longitudinal strips (no camber), medium=6,
fine=14. Medium/fine sample the same curved mathematical surface, with
fine a higher-resolution reference. Five native render instances reuse a
single source frond. Counts are reported for full LOD in the standalone
fixture to avoid conflating the result with automatic simplification.

Reproduce with `cargo run --offline --profile iter --example pinnate_frond --
medium /tmp/frond` (also flat and fine). Three matched cameras and stationary
light; actual native wgpu Vulkan software device, not a GPU FPS benchmark.
The graphics are stylized; material microstructure, rachis branching,
growth, wind, optical translucency and biological calibration remain outside
this experiment.

## Results (2026-12-24, CPU software Vulkan)
Initial variant A had overlapping and excessively saturated pinnae; variant B
narrows the pinnae (0.038→0.028 length factor), uses darker linear colour and
slightly varied fixture poses. Initial captures remain in evidence/A.

| Geometry | Vertex count | Triangles | Raw bytes |
|---|---:|---:|---:|
| Flat |262|442|7892|
| Medium |610|1370|20420|
| Fine |1306|3226|45476|

Medium uses 55.10% fewer raw bytes and 57.53% fewer triangles than fine. Native
geometry allocations including common pedestal: medium 12,680 + 16,584 bytes,
fine 26,600 + 38,856 bytes (55.29% reduction). Whole/macro/top captures show
consistent shape and lighting improvements compared with flat. The thresholded
green-pixel silhouette IoU (display-space proxy, not ground-truth segmentation)
medium vs fine is 0.9310/0.9306/0.9609 across the three cameras, compared with
flat vs fine 0.4859/0.4443/0.6608. Medium/fine union colour MAE is
5.48/5.61/3.80 display-code levels on [0,255]. Medium/fine repeats were exact
(three views each). The A/B wall time was similar; no speedup demonstrated
on this CPU software renderer. Real GPU, animation and WASM not measured.

47 tests passed including 2 new geometry checks (16 seeds × 3 detail bands;
finite vertices and nondegenerate triangles, deterministic packed bytes,
bounded input and detail budget). Linux offline all-target check passed.
