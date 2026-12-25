# Experimental shadow-aware leaf transmission

The old PHOTOREAL foliage term emitted direct backlight even when a separate
opaque surface blocked the sun. The controlled example places two identical
leaves at the same distance, with a shadow-only blocker on the right. The new term first orients the authored leaf normal toward the viewed side, because the two triangle windings share one authored normal. It then evaluates only the backlit side, uses a single bilinear shadow comparison
(and no extra PCF on front-facing leaves), and models the relative internal
optical path by Snell and Beer–Lambert. Skin and TOASTER are unchanged. The
normal-incidence RGB term is inherited from the previous artistic calibration;
the nominal index 1.4 is an illustrative effective slab, not measured species
data. Real leaf scattering and transmitted shadow-through-foliage are not
fully modeled. Opposite-side diffuse sky/ground irradiance is transmitted through a hemispherical integral of the same slab model: RGB coefficients (0.141894, 0.171170, 0.051268) obtained by 100,000 midpoint samples of 2*mu*T(mu). No added textures, passes, uniforms, vertex data, or gameplay.

Primary background: Wang et al., *Real-Time Rendering of Plant Leaves* (2005),
https://graphics.cs.yale.edu/publications/real-time-rendering-plant-leaves;
Tiago Sousa, *Vegetation Procedural Animation and Shading in Crysis*,
https://developer.nvidia.com/gpugems/gpugems3/part-iii-rendering/chapter-16-vegetation-procedural-animation-and-shading-crysis.

Reproduce the native 800×480 fixture:
```sh
cargo run --profile iter --example foliage_transmission -- leaf.png
cargo run --profile iter --example foliage_transmission -- leaf-control.png /path/to/original/shaders
```
The optional shader folder supports direct comparisons using the same binary.

Observed in SwiftShader Vulkan (software, not GPU hardware): in identical
central leaf patches, the blocked-to-unblocked decoded linear-sRGB luma ratio
was 0.99996 before and 0.07433 after. The unblocked patch changed from 0.15137
to 0.13902 luma, so the change primarily corrects visibility rather than
increasing brightness. LOST VALLEY same camera, 960×540: 114,492 of 518,400 sunset pixels changed (mean absolute RGB code difference 5.950). At the day river camera 71,765 pixels changed; the canopy camera changed 103,588; night 85,266. TOASTER remained bit-identical. Geometry and draw counts unchanged. First shadow-only variant gave no change by day; correcting the viewed side revealed the real contrast. The initial no-transmitted-ambient variant overdarkened undersides and was superseded by the slab integral. A native interleaved timer
query reported stale identical values and timed out at shutdown, therefore
no GPU timing result is claimed. Sequential synchronized screenshot timing
includes process startup, software rendering and PNG I/O, with other workloads
running. Assess actual GPU performance and appearance on target hardware before
promoting the experiment.

Final synchronized ten-capture software runs at 640×360, ordered A/B/A/B/A:
11.642, 12.130, 15.121, 12.022, 11.261 seconds wall time, all successful.
No clear end-to-end regression in this small sample; startup and PNG I/O
dominate and a separate Documentary Engine suite was active. Hardware timing
remains unverified. Engine: 30 unit tests passed including WGSL validation,
`cargo check --all-targets --profile iter` passed. Game with local engine
override and previously delivered tree LOD patch: 109 passed, one ignored.

## Revalidation on current main (2026-12-24, engine 0.1.5)

The scoped material patch applies cleanly to main at
`3b2b47f750632a0d112b96b17097dae6dbab5aa0`. Two actual native SwiftShader
neutral fixtures were rebuilt separately from baseline and candidate;
binary hashes differ. In the matched two-leaf fixture, the baseline
masked average linear-display luminance ratio (blocked / lit) is
0.99977; the candidate ratio is 0.09401. The cuticle example changed
52,960 pixels of 960×540, with the same leaf geometry and camera.
Both captures were inspected. The focused foliage texture unit test
passed and the three neutral examples compiled offline. This is
synthetic material appearance, not actual leaf measurements or GPU FPS.
No game scene, visibility rule, or runtime content was modified here.

## Changes before integration (2026-12-25)

- **Side of the leaf.** It came from the authored shading normal, which is not the normal of the triangle, so the halves of one leaf could fall on different sides and change with the camera angle. It now comes from the plane of the triangle.
- **Thinner slab.** The optical depth is a quarter of the first calibration. That one multiplied a transmittance near 0.2 by an albedo that already has the pigment in it, and undersides were almost black at night. The hemispherical coefficients are now (0.611467, 0.641257, 0.471806), from the same integral. It is still an artistic calibration, not a measured leaf.
- **PHOTOREAL only.** The cuticle has its own texture layer (`CUTICLE_LAYER`, 2.7 MiB with mips), so TOASTER keeps its texture and its shader. The numbers above are from before these changes.
