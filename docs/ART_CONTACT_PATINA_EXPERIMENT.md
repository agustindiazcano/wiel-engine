# Local isolated contact-guided patina experiment (2026-12-24 ART)

Question: does convex curvature alone select the region that a large blunt
polishing contact can reach? This neutral decorative plaque illustrates that
a convex detail can remain below a surrounding rim. It is not a time-dependent
corrosion, abrasive wear, chemical reaction or friction model.

Relevant primary research: Dorsey/Hanrahan,
[Modeling and Rendering of Metallic Patinas (1996)](https://graphics.stanford.edu/papers/patina/),
describes geometry-modulated processes in layers; Wong et al.,
[Geometric Factors for Modeling Weathering Texture (1997)](https://research.cuhk.edu.hk/en/publications/geometric-factors-for-modeling-weathering-texture-2/),
distinguishes exposure and curvature; Jones et al.,
[Directable Weathering of Concave Rock (2010)](https://doi.org/10.1109/TVCG.2009.39)
models signed curvature with additional erosion mechanisms. This simple mask
is not an implementation of any of those simulations.

For z=f(x,y), normal=(-fx,-fy,1)/sqrt(1+fx²+fy²), with upward-facing convex
curvature H=−[(1+fy²)fxx−2fxfyfxy+(1+fx²)fyy]/[2(1+fx²+fy²)^(3/2)].
Second-order central stencil uses physical coordinate units and requires a
padded domain. A tangent spherical probe has center (x,y,z)+R*n. For each
sample in its lower hemisphere, reject contact if the graph exceeds that
lower sphere's z at the corresponding xy. Maximum positive penetration
determines a smoothly attenuated curvature mask. This is an approximate
sampled access test, does not prove absence of collision between samples,
and works for single-valued graphs (not arbitrary mesh overhangs). Surface
normal/principal curvature and contact geometry are kept separate.
The illustrative radius .24 and attenuation bounds .004/.035 are arbitrary
relative plaque units, not material calibration.

- Tests: upward convexity sign and 1/length scaling, tilted-plane invariance,
  inaccessible raised detail within a ring, invalid input rejection.
- Offline 240² plaque data, same geometry/normals/camera/lighting in the
  three cards: unworn, curvature alone, curvature multiplied by sampled
  accessibility. WGSL computes only light/material from baked field.
- Independent NumPy finite differences: stencil normal max 2.98e-8 and
  curvature max 3.79e-6 versus Rust field (float serialization). Reducing
  derivative step 0.001→0.00025 curvature abs mean .00404, max .06584.
- Probe 320 fixed-seed independent samples against 64x192 dense sphere:
  8x24 mean penetration error .003235→16x48 .000881 (−72.77%),
  max .013992→.004592. Negative: still not exact, coarse vs fine across
  full plaque max .01779 and the fine mask can miss narrow obstruction.
- Mean wear mask .24206 curvature→.09388 gated; 5,584 interior raster
  locations with curvature >.5 fall below .05 after access gating.
  Deliberately not equal total wear: gate models suppression, not redistribution.
- Three native diagnostic modes match CPU bilinear+transfer reference
  within 1 8-bit code, all six images and baked arrays exact repeated.
  Exterior background unchanged for both lighting directions.
- Visual: convex-only looks uniformly polished, contact gate preserves
  more patina inside recessed rosette; edge sampling remains visibly thin
  and slightly jagged. Still illustrative stylized plaque, no material
  calibration or physical-GPU/WASM/FPS claim. Native SwiftShader only.
  No production renderer/asset changes. No new dependencies.

Reproduce offline:
`cargo test --offline --profile iter art_wear --lib`;
`cargo build --offline --profile iter --example art_wear_plaque`;
run native example binary with output prefix, producing three PNGs and
binary float field (N=240, 9 columns: normal, height, H, curvature mask,
gated mask, fine penetration, coarse penetration). Evidence verify.py
reproduces independent numerical checks, visual chart, and metrics.
