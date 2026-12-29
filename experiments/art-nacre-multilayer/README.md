# Nacre-inspired decorative multilayer optics

Standalone, neutral art experiment for a polished pearl and an invented decorative shell fragment. No engine APIs, game assets, runtime, gameplay, or production materials modified. No external assets or costs.

## Research and model

- Fan et al., *Investigation of nacre nanostructure by analyzing its structural color pattern* (2021), [DOI 10.1038/s41598-021-99327-4](https://doi.org/10.1038/s41598-021-99327-4). Nominal example in their study: aragonite n=1.685, organic n=1.3, tablet 350 nm, interlayer 25 nm. This illustrative experiment varies tablet 300–450 nm and uses 12 pairs with deterministic ±6.5% variation across four independently averaged domains. Not a fitted distribution or measurement.
- [Numerical Analysis of Structural Coloration of Dark Color Pearls by Nacre Crystal Multilayers](https://doi.org/10.15748/jasse.12.152) (2025) uses an anisotropic Maxwell 4×4 treatment; this simpler model deliberately omits birefringence, diffraction, absorption and particulate scattering.
- [GIA 2025 review, Fig. 39](https://www.gia.edu/gems-gemology/summer-2025-phenomenal-gemstones) visual reference inspected: dark Tahitian cultured pearl, irregular abalone pearls and shell. Real nacre appearance also depends on subsurface light transport and surface diffraction. The original photos are not reproduced here.
- Wyman, Sloan and Shirley, *Simple Analytic Approximations to the CIE XYZ Color Matching Functions* (2013), analytic CMFs, approximate 6500K Planck illuminant and Bradford adaptation to display D65; not calibrated spectral colorimetry.

Each lossless layer uses the characteristic matrix `[[cos δ, i sin δ/q], [i q sin δ, cos δ]]`, with phase delta `2π n d cos θ / λ`; s/p admittances are `n cos θ` and `n / cos θ`, obtained from Snell's law. Ordered products give reflected and transmitted power, average of polarizations under unpolarized light. Matrix uses four real numbers because off-diagonal terms are pure imaginary. Validate `R+T=1`, normal Fresnel, matching/zero-thickness layers, analytic quarter-wave reflector and independent complex Fresnel amplitude recursion. Domains incoherently average power, not the field. Exact grazing endpoint uses a small positive cosine limit; matched mediums remain transparent. R/T is lossless; the rendered dark substrate is artistic approximation, not a full BRDF. 

## LUT and preview

Build tables in linear RGB on external incidence cosine × nominal tablet thickness. `main.rs` creates float PFM maps and physical spectra CSV from the analytic optics, without external assets. Rendering uses a lookup on absolute normal–view cosine and a restrained irregular thickness field; the color is applied to a rough reflection lobe mixed with neutral diffuse body. This does not implement true angle-dependent multilayer BSDF for every microfacet/light direction. Both pearl and shell are original procedural meshes, same studio lighting, no photos/texture imports. No claim of measured appearance, game FPS or real GPU performance.

```
rustc --edition=2021 --test -O model.rs -o /tmp/nacre-tests && /tmp/nacre-tests
rustc --edition=2021 -O main.rs -o /tmp/nacre-bake && /tmp/nacre-bake lut
blender -b --factory-startup -t 6 --python render.py -- --lut lut --out fine.png --mode fine --size 900 --samples 72
```

Use `--mode single` for one bilayer without domain disorder, `--mode compact` for 32×24 of the same 12-pair/4-domain solver, `--shape shell` for an independent specimen. At 700 deterministic held-out positions, 2100 channel differences to direct 161-band integration: 128×96 mean linear error 0.0000893, p95 0.0002775; 64×48 0.0002664/p95 0.0008144; 32×24 0.0010374/p95 0.0032381, max0.0062631. These pre-clipping color errors are not perceptual similarity. Float32 RGB map payload fine 147,456 bytes, compact 9,216 bytes (-93.75%); same-format hypothetical GPU payload reduction, no GPU timing. Repeat all five LUTs byte-identical; 8 Rust tests pass; energy residual at heldout max 2.22e-15. Bakes observed ~4.92 s vs 0.31 s, not runtime shading speed.

## Packed preview and final validation

`python pack_lut.py lut/compact.pfm lut/compact.rgba16f` produces an actual little-endian RGBA16Float payload and JSON descriptor. Fine 128×96 = 98,304 bytes, compact 32×24 = 6,144 bytes: both actual row strides align to 256 bytes for common WebGPU copy layouts; 93.75% reduction with the same channel format. Compact maximum per-channel half-float quantization error 0.0002441. Three stdlib packing tests passed, including row alignment, padding, malformed input and NaN. Import the packed artifact directly in the offline Blender witness with `--packed`; this verifies the stored values, not GPU upload or runtime shader behavior.

The final 900×900 matched Cycles CPU renders (72 samples max, same scene) compare one bilayer, fine 12-pair, float compact, and packed-half compact. In the fixed central ellipse (264,999 pixels; deliberately excludes the boundary/background), packed half vs fine is MAE 0.08175/255, RMSE 0.29180/255, p95 1 code and max 16; whole image MAE 0.03015/255. The single-bilayer control differs in that ROI by 7.451/255 MAE, p95 33, demonstrating visibly changed optical response; not a quality score. CPU wall 26.61 s fine vs compact float 27.65 s; half-float preview time is recorded in metrics, no speedup claim. The fine vs packed pictures were visually inspected at native resolution. The independent shell sample demonstrates the same approximate lookup on a second shape, not a matched optimization test. The first two pilot appearances were dark/glossy and excessively regular; selected lower-contrast broad luster and reduced thickness-band amplitude. The final pearl remains a synthetic decorative render, not a match to the reference photograph; the shell sample is stylized. No renderer/game/default integration.

For the exact proof layout (optional Pillow/NumPy only for reporting):
```
/tmp/nacre-bake lut-final
/tmp/nacre-bake lut-finalcheck > bake-finalcheck.log
python pack_lut.py lut-final/fine.pfm lut-final/fine.rgba16f
python pack_lut.py lut-final/compact.pfm lut-final/compact.rgba16f
mkdir -p final
for m in single fine compact; do blender -b --factory-startup -t 6 --python render.py -- --lut lut-final --out final/$m.png --mode "$m" --size 900 --samples 72 > final-$m.log 2>&1; done
blender -b --factory-startup -t 6 --python render.py -- --lut lut-final --out final/compact-half.png --mode compact --packed --size 900 --samples 72 > final-compact-half.log 2>&1
blender -b --factory-startup -t 6 --python render.py -- --lut lut-final --out final/shell.png --mode fine --shape shell --size 900 --samples 72 > final-shell.log 2>&1
python metrics.py && python chart.py
```
