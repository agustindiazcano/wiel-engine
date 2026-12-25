# Isolated decorative woven relief witness
2026-12-24 ART, no production integration. Compare exactly the same plain
two-colour yarn silhouette and pigment assignment with flat normals versus
a curved upper envelope and illustrative fibre striations.

References: [Irawan and Marschner, Specular Reflection from Woven Cloth
(2012)](https://www.cs.cornell.edu/~srm/publications/TOG12-cloth.html)
describes how yarn geometry and fibres determine angle-dependent appearance;
[Zhao et al., Building Volumetric Appearance Models of Fabric Using Micro
CT Imaging (2011)](https://doi.org/10.1145/2010324.1964939) emphasizes internal
geometry. This is a simpler orthographic surface model, not either paper's
scattering model and not a measured material.

In pitch units, nearest lane i has coordinate v=(b-i)/a. Orthographic
upper ellipse z=±A cos(pi*(a_long+i)) + b_z sqrt(1-v²) with alternate signs
for warp/weft. a=.36, b_z=.11, A=.27. Both families have projected width
.72. In overlapping strips the absolute centre separation is at least
2 A cos(pi*.36), so the vertical clearance bound is .009920817. The bound
rejects an unsafe low-crimp input rather than silently allowing intersection.
Ideal projected coverage=1-(1-.72)²=.9216. Normals use the exact gradient
scaled by sqrt(1-v²) at edges; unit and finite-difference tests confirm.
GPU fragment-like compute witness samples the same envelope, adds illustrative
helical fibre relief to the shading normal and a broad directional glint.
The older smooth-only version is retained as a negative visual: reads as
smooth plastic lattice. Refined looks more like woven ribbon than flat print,
not photographic closeup; no shadowing, fibre transmission, fuzz, true tilted
camera or cloth mechanics. No added dependencies, textures or general renderer
changes. One compute dispatch per example image (not a production draw claim).

Evidence:
- Rust tests check 40,000 samples, alternation, periodicity, no conservative
  interpenetration, exact coverage and normal finite differences.
- Independent NumPy finite difference against native 8-bit diagnostic:
  215,040 pixels (198,140 covered), mean error .00254 display codes,
  maximum 1 code, exact two halves. Three captures repeated exactly.
- On same orthographic swatch, changing key direction changes flat control
  mean by 6.32 codes vs relief by 31.23; all hole/background pixels exact.
  Two views differ from flat by 23.49 and 22.45 mean codes.
- Negative minification stress: 9.1 cycles/pitch fibre carrier sampled
  at 3 px/pitch has RMS .7071, box-filtered RMS .00776; alias RMSE .71486.
  Requires derivative-driven prefilter on a real rasterized surface; do not
  activate for arbitrary scale. Distinct from routine BRDF or mips work.
- No hardware GPU FPS or WASM claim. Software Vulkan SwiftShader only.
- Reproduction: `cargo test --offline --profile iter art_weave --lib`,
  `cargo build --offline --profile iter --example art_woven_relief`.
  Run example binary with prefix; it outputs three PNGs, third is diagnostics.
  Evidence verify.py independently regenerates finite difference check and
  comparison. Earlier smooth PNGs preserve failed artistic iteration.
