# Neutral unoccluded rectangular-light optics

An **opt-in standalone numerical material specimen**, not a game or runtime
renderer change. This study evaluates direct light from a finite, planar,
one-sided, unoccluded rectangle onto an opaque nonmetallic surface. It does
not infer scene occlusion, geometry, shadows, indirect glossy transport,
normal-map filtering, or view-dependent visibility of any runtime scene.
Do not add it over an existing baked diffuse term: replace the corresponding
direct material response, and separately account for the remaining transport.
No dependencies or renderer settings change.

## Physical model

Inputs are metres and linear RGB radiance/reflectance. The area emitter is
C + u U + v V, u,v in [-1,1], with orthogonal half-axes and emission along
normalize(U×V). Its area-to-solid-angle Jacobian is
`dω = max(0,n_e·(-l)) |U×V| du dv / |q-p|²`. Both the geometric receiving
normal and the shading normal must support the incident ray. Input view and
normal vectors must be unit and the view must lie in both receiving
hemispheres; the module rejects invalid directions rather than silently
changing them.

IOR=1.5 fixed (normal F0=.04), exact unpolarized Fresnel. The single-scattering
isotropic GGX microfacet distribution is D, perceptual roughness r maps to
α=r². Separable Smith G1. For cosine μ, define
`d(μ)=μ+sqrt(α²+(1−α²)μ²)`. Then
`f_s = F(v·h) D(n·h)/(d(μ_i)d(μ_o))`, with the cosine cancellation avoiding
division by μ at grazing. Direct outgoing radiance integrates
`L_e (f_s + f_d) μ_i dω` on the rectangle.

The reduced reciprocal diffuse complement (not an exact multilayer coating)
uses directional-hemispherical single scatter energy
`E_s(r,μ_v)=∫ f_s(l,v) μ_l dω_l`, A=1−E_s,
`Abar=2∫₀¹ A(μ)μ dμ`. With substrate linear reflectance ρ,
`f_d=(ρ/π) A(μ_i)A(μ_o)/Abar`. Its outgoing integrated energy for a uniform
unit furnace and fixed view is ρ A(μ_o), so the combined ideal model returns
E_s+ρ(1−E_s)≤1 for ρ≤1. No second diffuse color multiplication. The actual
table is finite-resolution, and the numerical furnace acceptance is stated
below, not claimed exact physical equivalence to a measured dielectric.

Primary references:
- Walter et al., *Microfacet Models for Refraction through Rough Surfaces*
  (2007), [paper](https://www.cs.cornell.edu/~srm/publications/EGSR07-btdf.pdf).
- Heitz, *Understanding the Masking-Shadowing Function in Microfacet-Based
  BRDFs* (2014), [JCGT](https://jcgt.org/published/0003/02/03/).
- Heitz, *Sampling the GGX Distribution of Visible Normals* (2018),
  [JCGT](https://jcgt.org/published/0007/04/01/). Independent VNDF oracle.
- Kulla and Conty (SIGGRAPH 2017), [Revisiting Physically Based Shading at
  Imageworks](https://blog.selfshadow.com/publications/s2017-shading-course/imageworks/s2017_pbs_imageworks_slides_v2.pdf),
  energy compensation and layered reflectance. This example is a reduced
  complementary model, not their complete implementation.
- Heitz et al., *Real-Time Polygonal-Light Shading with Linearly Transformed
  Cosines* (2016), [author page](https://eheitzresearch.wordpress.com/415-2/).
  An LTC material fit was considered but not used; this implementation uses
  explicit quadrature and an independent exact diffuse spherical polygon
  reference. No visibility/occlusion approximation is implied.

## Deterministic quadrature and angular clipping

Directional table: 65 quadratic roughness nodes in [.18,.98], 193 quadratic
view cosines in [0,1]. Double-precision Gauss 96×192 clusters elevation near
both endpoints via μ_l=sin²(πt/2), azimuth near mirror via φ=π−πu³ with bilateral
symmetry. Exact piecewise-linear cosine integral of A is stored for Abar.
Interpolate linearly in **physical roughness/cosine**, not linearly in their
square-root lookup coordinates. Quantized float32 LUT uses a recomputed exact
interpolant integral. Structurally valid table data is not a certificate of
its physical origin: use the local generator/trusted table and manifest hashes.

Rectangle quadrature: fixed tensor orders 4/8/12/16/24/32, plus 48 CPU oracle.
Fast uncut rectangle path. When the source crosses a receiving geometric or
shading horizon, clip the convex unit rectangle against each exact linear
half-plane in (u,v). Triangulate its remaining polygon and apply a Duffy
map (s,t from [0,1], Jacobian |det(B−A,C−A)|(1−s)) to Gauss nodes. No cusp
integration across the clipped support, and no scene visibility query.
Fully unsupported receiver or back-facing emitter yields exact zero.

Adaptive mode 0 is restricted to receiver plane separation >=3× maximum
half-axis, uses nominal angular width/α corrected by a conservative grazing
factor: `ratio = (max_half_axis / abs(dot(p−C,n_e))) / (r²(.4+.6 μ_v))`.
Orders 4,8,12,16,24,32 for ratio thresholds 1.65,3.25,4.5,6,8. This is an
empirically selected **heuristic**, not a universal quadrature error bound;
high-risk or closer emitters use a caller-selected fixed order and an
independent higher-order/adaptive convergence check. A clipped polygon may
require multiple triangle quadratures; reported nominal node counts exclude
that additional work. Narrow glints with the previous roughness-only rule
were rejected: >7% individual point error in targeted mirror-aligned tests.

## Reproduce

Python 3, NumPy; independent tests also require SciPy for VNDF and adaptive
reference. Optional local specimen composer uses Pillow. Rust uses the existing
wgpu/glam/pollster dependencies. No downloads, no additional dependencies in
the engine manifest. From repo root:

```sh
cd tools/neutral-area-optics
python directional_albedo.py /tmp/neutral-albedo.npz
python -m unittest -v test_directional_albedo test_area_optics
python reference_rectangle.py --out /tmp/neutral-rectangle-reference.json
# Diagnostic procedural sample, not a photorealistic source.
python material_specimen.py build /tmp/neutral-albedo.npz /tmp/neutral-specimen --synthetic --width 320 --height 216 --frames 12
cd ../..
cargo test --example neutral_area_optics
cargo run --example neutral_area_optics -- /tmp/neutral-specimen/points.bin /tmp/neutral-specimen/lights.bin /tmp/neutral-specimen/albedo.bin /tmp/neutral-specimen/native --sequence
python tools/neutral-area-optics/material_specimen.py compose /tmp/neutral-specimen /tmp/neutral-specimen/native /tmp/neutral-specimen/images
```

For photographs, supply the licensed source files locally (sRGB diffuse,
OpenGL normal, linear roughness):
```sh
python tools/neutral-area-optics/material_specimen.py build /tmp/neutral-albedo.npz /tmp/neutral-photo --width 720 --height 486 --frames 96 --maps wood_floor_diff_1k.jpg wood_floor_nor_gl_1k.png wood_floor_rough_1k.jpg --repeat 1.7 --second-maps stone_tiles_diff_1k.jpg stone_tiles_nor_gl_1k.png stone_tiles_rough_1k.jpg --second-repeat 3.2
cargo run --example neutral_area_optics -- /tmp/neutral-photo/points.bin /tmp/neutral-photo/lights.bin /tmp/neutral-photo/albedo.bin /tmp/neutral-photo/native --sequence
python tools/neutral-area-optics/material_specimen.py compose /tmp/neutral-photo /tmp/neutral-photo/native /tmp/neutral-photo/images --exposure 2.3
```

Source [Wood Floor](https://polyhaven.com/a/wood_floor), Dimitrios Savva, CC0,
1.7m; [Stone Tiles](https://polyhaven.com/a/stone_tiles), Christopher Melani,
CC0, 3.2m; both official 1K source maps verified against publisher manifests.
Input SHA256s in generated specimen JSON, no photographs committed here.
Texture sampling is periodic bilinear at fixed camera pixel coordinates,
no mip/normal-distribution filtering. Source GL normal orientation in this
fixed swatch is +X, +Y, −Z for positive green after direct decoding. For
view-facing-incompatible proxy normals, the *specimen constructor* explicitly
falls back to the macro normal in both comparison arms and counts it; this
is a view-conditioned approximation, not an energy correction or a validated
moving-camera strategy. Display encodes the same exposure and Reinhard+sRGB
transfer on all arms. Actual light center is swept, not an animated overlay
or postprocessed specular mask.

CPU pack_case accepts rows of five vec4 (float4): P, V, N, G and
rhoRGB/roughness. First four padding components are 0. Maximum 1,000,000
points, finite positions bounded to 10km, bounded metre half-axes and
nonnegative radiance, positive receiving direction/horizon, nondegenerate
source plane separation; explicit no-occlusion contract. Work in local
coordinates for sub-centimetre detail: float32 input world-coordinate
quantization cannot be undone. Shader computes node displacement **relative
to receiver**, avoiding extra loss from adding millimetre offsets to
large absolute coordinates.

Native one-case ABI little-endian: points (80 bytes each), one 64-byte
light configuration (centre/order, half-U/pad, half-V/pad, radiance/pad),
canonical LUT float32 array (65×193 A row-major, followed by 65 Abar). Output
three RGB+zero vec4s per point: full layered direct, specular direct, plain
Lambert direct. No interpretation of file URLs or asset paths by kernel.
Native launcher validates shape, finite/ranges, directions, emitter
orthogonality, near-field policy, Abar consistency, output finite/nonnegative.
Sequence concatenates at most120 light configs, reuses device and storage,
writes one raw buffer per frame to a new directory; max aggregate output
2GB. Output path is a new file/directory. The standalone kernel has no
runtime renderer entry point.

## Measured acceptance and limitations (2026-12-26)

- Seven deterministic-table tests, nine area/contract tests, four scoped
  Rust tests (20 total). Independent high-order furnace holdout, 11
  roughnesses×19 view cosines including grazing, max signed absolute
  normalized energy discrepancy 6.9382e-5 (0.00694%), actual roughness
  endpoints and independent 2^18 scrambled VNDF comparison; no claim of
  perfect numerical closure beyond this measured tolerance. Exact diffuse
  polygon integral vs SciPy adaptive in six rotated/translated/near/horizon
  cases <=3.6e-15 absolute.
- Fresh holdout after adaptive rule selection: 10 distinct rigs, random
  positions/angles and deliberate aligned specular peaks, 358–384 points per
  rig. Full RGB relative L2 vs 48×48 ≤9.38e-5 (0.00938%); maximum individual
  full RGB relative error 0.00107 (0.107%). Average nominal samples
  ~72–248 per rig, rather than 2304; not a universal error bound. Original
  roughness-only heuristic rejected targeted worst point ~7.29%.
- Clipped angular support: forty additional independent horizon samples;
  8×8 plain Lambert vs exact spherical polygon. Median relative error
  0.002377 uncut →1.956e-8 clipped; worst 0.03388→2.676e-6. Two simultaneous
  half-plane area/moment, triangular and empty-domain controls pass.
- Actual native software Vulkan SwiftShader, not hardware GPU: 8192 real
  stone source points, rotated/translated 1024, 24 near-field fixed32,
  reversed emitter16, two-plane horizon64 and 48 millimetre-scale source
  points translated to 9,999 m. CPU/native relative L2 across all channels
  and cases ≤3.664e-6, exact zero for reversed source. Raw float32 numerical
  matching, not full-frame performance. Relative displacement correction
  validated the small-source large-coordinate case.
- Independent Cycles direct-only Principled (48 spp), plus black-base
  specular control, same stone texture maps, emitter radiance, camera and
  plane. The native reduced separable-Smith material is not the identical
  BRDF. Final native implementation matched mean specular luminance
  within0.52% (.00867493 vs .00872009), centroid within0.333 px, raw
  spatial correlation .98841 (blurred 1px .99930). Full layered mean
  .0285289 vs .0279902 (1.93% difference); raw correlation .98542.
  Actual 346,000 source points, native/CPU raw all-channel relative L2
  1.17e-6. Cycles uses a different Principled microfacet model, texture
  filtering and shading-normal treatment. This is a
  meaningful direct-light reflection witness; no measured material
  calibration, indirect glossy response, occluded scene, moving-camera AA,
  whole-room/game rendering, or real GPU/FPS claim.
- Diagnostic prior directional-diffuse grid (not part of this change)
  restored normal response on an unoccluded floor but gave too little
  visible improvement and did not consistently improve absolute reference
  error. Not promoted merely because the numerical response was plausible.

- Actual 8192 stone samples, three matched CPU stage measurements including
  validation/quad evaluation: adaptive .214s, fixed16 .467s, fixed32 1.792s
  medians (8.38x vs 32, 2.19x vs 16). Nominal adaptive117.61 nodes/pixel vs
  1024; adaptive all-output relative L2 2.70e-5 vs fixed48, spec4.34e-5.
  Ten-rig fresh holdout and clipped horizon controls above support the
  chosen accuracy/cost heuristic. Three rounds software Vulkan native warm
  compute-submit medians adaptive15.597ms, fixed16 17.137ms, fixed32 61.169ms
  (~3.92x vs 32 under this software witness; not a hardware GPU speedup).
- Actual final two-photographic-material sequence: 271,220 fixed-camera
  samples per frame, 106 reported common geometric-normal fallbacks;
  nominal adaptive87.68 nodes per point before mixed-support extra triangles.
  Native compute moved the physical rectangle across oak and stone in
  96 frames at24fps (4s; unique decoded frames verified), first raw frame
  vs CPU all-output relative L2 3.10e-7. SwiftShader software sequence
  46.96s including compute/readback/raw-file writes, excluding setup and
  composition. Same display exposure2.3 all arms. Independent reviewer
  checked physically moving highlight on source stone, measured specular
  lobe location and width; no claim of flicker-free or moving-camera AA.
