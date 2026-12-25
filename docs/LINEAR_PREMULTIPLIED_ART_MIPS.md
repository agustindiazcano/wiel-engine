# Linear-light mip filtering for transparent decorative artwork

Primary standards:
- Khronos glTF 2.0 specification, base color RGB encoded with sRGB, alpha
  coverage linear: https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html
- W3C Compositing and Blending Level 1, source-over compositing:
  https://www.w3.org/TR/compositing-1/

A translucent source pixel contributes linear RGB multiplied by coverage.
A mip texel representing multiple source texels must average that contribution,
not average encoded RGB and multiply average coverage afterward. For source
linear color C and alpha A the stable pair is (P,A)=(C*A,A), and over opaque
background B the composed color is P+(1-A)*B. Filtering commutes with this
operation when B is constant. The prototype stores sRGB-encoded P and linear
A in RGBA8; an sRGB sampling view decodes P before interpolation. Source-over
must use premultiplied blending (One, OneMinusSrcAlpha). These bytes are **not**
glTF straight-alpha interchange, not normal maps, and not for alpha-tested
geometry. No production renderer, existing texture, scene or material
changed; this is an offline opt-in neutral art helper.

Power-of-two dimensions <=1024 allowed; rectangular textures supported.
Every pair or quartet averaged in f64, with no intermediate byte quantization;
each stored mip quantized independently. Tests check exact direct source
average, unchanged opaque constants, transparent hidden RGB invariance,
and bounded input. No new dependencies.

## Reproduction and results

`cargo run --offline --profile iter --example art_mip_composite -- /tmp/art`
generates a synthetic translucent ornament PNG (no external asset) and three
complete mip pyramids, each 1,398,100 bytes for 512² RGBA including all levels.
Native actual wgpu Vulkan software device SwiftShader renders:
- A: independent average of sRGB bytes, straight-alpha composition
- B: independent average of linear RGB and alpha, then straight composition
- C: average of premultiplied linear RGB and alpha, then correct composition

Both A and B are intentionally simple comparators, not claimed to be the
engine's existing texture implementation. Native textureLoad views at mips
2,4,5 show exact texel values enlarged; textureSampleLevel with bilinear and
trilinear filters at LOD 4.5, LOD0 source view, and actual 128/32/16-pixel
decorative size on both light and dark backgrounds. First actual-size
layout clipped bottom of the 128 px motif; corrected, prior capture retained.

At the 32² mip, partially covered source pixels' linear premultiplied RGB
mean absolute error relative to direct source integration:
A=.06519385, B=.04420407, C=.00047355 (C −98.93% vs B). Mean alpha maximum
absolute quantization error remains <=0.001961 across evaluated levels.
A/B both retained as negative comparators: gamma correction alone cannot
fix the loss of color contribution. All seven tested mips improve.

Independent NumPy direct integration from source PNG compared with actual
native displayed composited pixels. At 32² on light background:
A/B/C mean absolute display RGB error 15.390/10.074/0.102 code levels.
On dark background: 33.262/21.631/0.169. Candidate maximum difference <=1
code value across all tested integer levels (2,4,5) and both backgrounds
on 292,192 unambiguous partially covered displayed pixels per treatment.
Samples exactly on diagnostic nearest-texel boundaries excluded identically
for all treatments; see measure.py in proof. Actual all six native captures
repeat byte-identical at decoded pixel level. No inference about linear
sampling numerical precision at fractional LOD from the integer audit.

The visible advantage is that gold edging and teal lines retain correct
energy at small size rather than appearing too dark. Evidence board
explicitly distinguishes enlarged mip texels from actual-sized samples.
54 tests passed and Linux offline all-target check, git diff --check.
Native software process wall ~0.37–0.38 s including startup, CPU mip
generation, six readbacks and PNG encoding; no production GPU/FPS claim.
No target hardware/WASM measurements.
