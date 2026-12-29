# Decorative tile anisotropic filtering study

Source-only, independent art experiment for a planar original procedural
glazed-tile motif. No game, engine runtime, combat or other integration.
No external data, paid services, or new runtime dependencies. Python,
NumPy, Pillow and optional FFmpeg for local demonstration.

## Why

A pixel on a receding floor maps to a long, narrow footprint in UV space.
A single isotropic square mip level sized by the major axis loses details
along the short axis. Following the principle of bounded elliptical line
filtering, compute the eigenvalues of J Jᵀ, where J contains the two view
pixel UV differentials; major/minor scales are its singular values. Use
the minor footprint for the mip level, bounded by major / max_taps and one
texel. Place uniformly weighted sample positions along the major axis,
with span sqrt(major² − effective_minor²). This moment-matches a simple
rectangle line convolution in the major direction, not an exact Gaussian
EWA kernel and not a reproduction of a vendor GPU algorithm.
Filtering and mipmaps are in linear RGB. Wrap periodic textures, preserve
DC and handle singular derivatives. Group pixels by mip level once to
reuse the per-level allocation and decisions across taps; exact same
Float32 outputs as the ungrouped baseline.

Primary sources:
- McCormack et al., SIGGRAPH 1999, *Feline: Fast Elliptical Lines for
  Anisotropic Texture Mapping*, https://merl.com/publications/TR2000-22
- Pharr, Jakob & Humphreys, PBRT 4th ed., *Image Texture*,
  https://www.pbr-book.org/4ed/Textures_and_Materials/Image_Texture
- Recent context: AMD GPUOpen, *Anisotropic filtering for neural texture
  compression* (Dec 2026), https://gpuopen.com/learn/af-ntc-anisotropic-filtering-research/
  and NVIDIA HPG 2025 *Collaborative Texture Filtering*,
  https://arxiv.org/abs/2506.17770. These are research directions; no
  neural compression or GPU wave intrinsics implemented here.

## Evidence and limitations

Original 1024² periodic motif, blue and gold ornament, mathematically
projected perspective rays to a plane, same camera trajectory and smooth
fixed diffuse illumination in both variants and reference. Ray-plane
positions are recomputed at each subpixel for independent numerical
reference; shading is deliberately evaluated at the center in all
comparisons to isolate the texture. No physical BRDF/light transport,
calibrated photographic material, hardware GPU or game render assertion.
Far views beyond the measured footprint may still exhibit moiré or blur.
Do not enable this approximation in production until a real GPU backend
and held-out natural textures are separately validated.

Six 600×360 poses, 96,340 ROI pixels/pose (minor ≥1 texel, aspect >2 and
major <120 texels); 12² screen-pixel quadrature with bilinear base
sampling, candidate mean MSE 0.00016642 vs 0.00064226, reduction 74.1%.
Temporal difference MSE versus the reference 0.00139461 → 0.00039402,
71.7% lower across adjacent poses. A fresh 24² reference at identical
600×360 pose 2 yielded 0.000634760 → 0.000159985 (74.8% reduction).
Separate 300×180 12² vs 24² reference refinement MSE 9.00e−6; reference
is numerical, not exact ground truth. Candidate's average tap count
3.746, maximum 8. Texture+mips are retained identically in both paths.
Anisotropic filtering costs MORE than isotropic: ~0.33s versus ~0.076s
for this full NumPy CPU image; it is not an overall rendering optimization.
Grouped equivalent candidate median 0.26147s vs 0.32600s ungrouped
(1.247×); 7 alternating pairs, exact outputs and tap counts. Four tests
(including 1024 SVD matrices and 6 tap limits, DC, periodic and degenerate
cases). 48 actual native frames for each method, 24 fps H/V, all unique
decoded hashes. Camera translation is intentional to test motion aliasing;
the floor itself is static. No motion interpolation.

## Reproduce locally

```sh
python -m unittest -v
python experiment.py
python benchmark.py
python refined_reference.py
python motion.py
python compose_motion.py
python chart.py
# All artifacts are in /tmp/wiel-anisotropic-tile-proof.
ffmpeg -framerate 24 -i /tmp/wiel-anisotropic-tile-proof/H/%04d.png -c:v libx264 -pix_fmt yuv420p -an /tmp/wiel-anisotropic-tile-proof/Anisotropic-Tile-H.mp4
```
