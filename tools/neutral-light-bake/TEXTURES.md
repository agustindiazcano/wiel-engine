# Neutral photographic diffuse detail witness

Standalone extension of the static diffuse bake/viewer, **not** a shared
shader, runtime importer, game lighting path or production default. No
hardware FPS, exact texel-scale light transport, normal mapping, glossy BRDF,
or photorealism claim. No new Rust dependencies.

## Derivation

A physical base reflectance rho per flat rectangular patch, repeating
linear-light texture T(u,v), and shared material-group mean mu:
M = 1 + beta (T/mu - 1). The normalized mean uses area and base-reflectance
weights per channel, so Σ A rho M = Σ A rho over the group. Integrate the
bilinear texel-center basis exactly against each rectangular domain; wrap
weights periodically including negative UV and whole repeats. Use the
actual patch-average rho M for the cached static transport re-solve.
Bound beta to keep every material endpoint below the declared cap.
Constant and zero channels have explicit safe behavior. No per-patch
renormalization that would produce seams.

Corner outgoing radiance already contains the original base albedo; use the
updated incident field with that base, and apply M once in the fragment
shader on selected **nonemitting** surfaces. Do not multiply baked
exitance by another base color. Emission is never modulated. The matte
toggle uses this same *updated* incident field without local detail; it
does not reproduce a prior untextured solve bitwise. This preserves transport
at patch-average resolution, not exact interreflection between texels.
No added lighting. Limitations: static geometry, diffuse-only approximation,
rectangular flat neutral material areas with explicitly supplied metric UVs.
General UV charts, rough diffuse/specular transport and contact refinement
need separate physical validation.

Source: Goral et al. SIGGRAPH 1984 (see README), Heckbert, *Fundamentals of
Texture Mapping and Image Warping* (1989),
https://www.cs.cmu.edu/~ph/texfund/texfund.pdf ; linear-light color and
radiometric units: https://google.github.io/filament/Filament.html ;
texture sampling and derivatives: https://www.w3.org/TR/WGSL/ .
The native GPU path computes derivatives unconditionally, then uses explicit
gradient sampling with repeat, trilinear mips and bounded anisotropy.
Linear mips are derived directly from the base, quantized once per level.
Texture array is RGBA8Unorm (NOT sRGB), because the source has already been
decoded into linear light. The viewer applies a single display transfer.

## Reproduce a synthetic control

Run the neutral fixture / trace from README.md first. No external downloads
are needed for this control; its test texture is deliberately synthetic.

```sh
cd tools/neutral-light-bake
python -m unittest -v test_transport test_pack_viewer test_material_modulation test_pack_textured
python make_textured_fixture.py /tmp/neutral-bake /tmp/neutral-texture-control
cd ../..
cargo test --example neutral_textured_bake
cargo run --example neutral_textured_bake -- /tmp/neutral-texture-control/scene.ntl /tmp/neutral-texture-control/atlas.rgba8 /tmp/neutral-texture-control/materials.bin /tmp/neutral-texture-control/view main both 4 800 540 1
```

The generic packer is `pack_textured.py scene.npz corners.npz mapping.npz output-directory`.
The neutral scene and corner arrays use the preceding viewer schema. Mapping
contains identical scene_sha256, UV T×3×2 f64, per-triangle integer material
slot, textures L×512×512×3 **linear uint8** (L=1..8), norms 16×4 as (muRGB,
beta) and integer layers16. Slot zero matte beta=0; unselected slots may use
any valid layer with beta=0. Compute norms with material_modulation, not with
arbitrary artistic constants. Fingerprint binds geometry and materials;
manifest records atlas, materials and mesh hashes. Packer verifies finite
shape/ranges, source identity, nonemission, endpoint headroom, exact dedup.
It does not certify the caller's UV domains, means, or incident field. Use
trusted validated local data only. Native parser validates sizes, finite
vertices/radiance, flat material selector and layer ranges, not provenance.
No asset/network loading in runtime.

NTL1: magic, version=1, stride=56, vertex count, index count, index byte
width (2/4), flags=0, exact indexed 56-byte records. Position f32x3, direct
front/back and full front/back radiance f16x4, UV f32x2, u32 material slot.
Materials: sixteen 32-byte records LE (f32 muRGB, beta; u32 layer, zeros×3).
Atlas: mip-major then layer, RGBA8 linear, 512² through 1². Single indexed
draw, no runtime ray tracing. CLI main|holdout|close|grazing|orbit|floor-orbit;
matte|textured|both|sequence-matte|sequence-textured|bench-matte|bench-textured,
optional -display suffix, anisotropy 1/2/4/8/16, optional width height frames.

## Actual independent neutral specimen validation, 2026-12-26

Same previous 5,606-triangle neutral gallery geometry, 2,566 static
transport patches. Real CC0 diffuse sources: [Wood Floor](https://polyhaven.com/a/wood_floor)
(Dimitrios Savva, 1.7m; SHA256 2a1c07687b6dbb214c4b9213739c6d92d425f1f0fc8ab3ac157f105d78240789),
[White Plaster 02](https://polyhaven.com/a/white_plaster_02) (Rob Tuytel, prior
periodic 0.25m crop processed for the neutral wall study), [Dirty Carpet](https://polyhaven.com/a/dirty_carpet)
(Rohit Seervi, .6m; SHA256 b0ef2b248cb7dfa1d33f1b2215fb3b83e815527d4091a2c3a423bdcd63bef60a).
Actual source photos and game-specific gallery assets not copied here.
Floor and rug 1K sRGB photos verified against official manifest MD5,
decoded to linear and averaged to512². A constant per-channel scaling
before RGB8 quantization improves use of its byte range; it cancels in T/mu.
Plaster source previously decoded from the neutral optional material pack.
Group-wide beta floor1, plaster.7, rug.4. 546 selected rectangular front
patches + 48 rug backs; no changed geometry. Integrated mean diffuse
reflectance preserved to <2e-16; independently implemented general
normalizer reproduces all patch values to 7.78e-16. Local reflectance upper
bound .976631. Direct irradiance bit identical prior to local modulation;
full incident field relative L2 change .0004483. Energy closure
<=1.613e-10. Cached relight .154s vs 1.020s for solve+reciprocal balance
in one CPU round, excludes ray tracing and all frame-time claims.

Actual native payload: 5,584 vertices (312,704 bytes) + u16 indices
(33,636 bytes), 3 layers of RGBA8 linear mips (4,194,300 bytes) plus512-byte
material uniform. 800×540 SwiftShader/Vulkan software, one indexed draw; no
GPU device or runtime FPS claim. Generic packer reproduced exact geometry
and atlas bytes; generic viewer reproduced raw native photo pixels
byte-for-byte. Native render vs the same camera/geometry with 2× native
supersampling, downsample linear 2×2: isotropic to anisotropy4 full-image
relative L2 main .025139→.022838, holdout .022568→.020552, close
.036485→.027972, grazing .032333→.028711. This is 8.9–23.3% reduced
sampling/raster error on this control; 8/16 anisotropy mostly plateau.
Not an independent path-tracing or shimmer metric.

Independent Blender Cycles diffuse 96 spp, 12 bounces, two CPU threads,
same geometry/light/UV, 800×540 main reference, ~218.63s. Actual full
linear RMSE matched matte .043192→photo .042840. Manually selected
floor-only ROI (not automated mask) .027726→.025264; carpet ROI
.025482→.023287. After identical 1.2px Gaussian floor .017256→.014583;
carpet .008947→.007504. Wall change negligible. Reference still noisy and
native mean brightness ~8.4% lower, so transport and appearance are not
calibrated. Independent visual review: visibly better wood detail,
carpet repeats and is planar, sofa and contact detail remain stylized.
96 distinct native decoded frames over four seconds, two synchronized
camera views in video. No claim of flicker-free temporal sampling.
Generic 568-triangle control also exercised. Nine new Python tests, two
scoped Rust tests and preceding transport/packer tests. Current engine
example compiled in exact v0.1.9 isolated local source with the unrelated
web workspace excluded only in the test copy due offline dependency
availability. Main, game assets, shared renderer untouched.
