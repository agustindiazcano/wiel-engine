# Spectral diffuse pigment mixtures — isolated art experiment

Purpose: distinguish mixing light/color channels from the approximate
subtractive mixing of diffusely scattering opaque colorants.

Primary references:
- *Reconstructing Van Gogh’s palette to determine
  the optical characteristics of his paints* (2019),
  https://www.nature.com/articles/s40494-018-0181-6 — wavelength-dependent
  absorption and scattering are measured/fitted; 400–700 nm at 10 nm steps.
- Wyman, Sloan and Shirley, *Simple Analytic Approximations to the CIE XYZ
  Color Matching Functions* (2013),
  https://www.jcgt.org/published/0002/02/01/ — analytic 2° CMF fit Eq. 4.

The infinite optically thick Kubelka–Munk two-flux reflectance relation is
K/S=(1-R)^2/(2R). To avoid catastrophic subtraction, evaluate
R=1/(1+K/S+sqrt((K/S)*(2+K/S))). Mixtures combine K and S separately as
normalized concentration-weighted sums; averaging ratios is only valid
under equal scattering. A pure reflectance spectrum alone cannot determine
K and S separately. The supplied spectra and scattering parameters are
**illustrative, not measured pigments**, not spectral reconstruction from
sRGB, and not a prediction of a particular brand of paint.

31 spectral bands, trapezoidal quadrature 400–700 nm; approximate CMFs,
Planck-shaped illuminants normalized by Y, 6500 K reference white adapted
to display D65 by Bradford. This is not CIE standard D65 daylight and not
metrologically calibrated. For display we hold 6500 K white balance fixed
even under a 3200 K thermal illuminant and use common exposure 0.64; channels
are clipped only when encoded to sRGB. The unclipped linear RGB API makes
gamut limitation explicit. Not a layered glaze, fluorescence, polarized
optics or finite-thickness paint solver.

## Native standalone art witness

`cargo run --offline --profile iter --example art_pigment_mixing -- /tmp/pigment`
generates two actual native wgpu software Vulkan images. Same tile shapes,
same illustrative shading and exact center audit chips; four pairs of
synthetic pigments at 0/25/50/75/100% B, under 6500/3200 K. RGB baseline is
linear-light blend of endpoint display RGB. Spectral mode mixes K/S before
integration. First WGSL witness failed a type cast (log retained); second
witness used highly saturated spectra and too-bright warm white, so was
rejected visually due excessive clipping (saved images/source). The final
fixture uses less extreme reflectance and common exposure; 0 clipped
channels at 6500 K; 3 clipped spectral-mode endpoint channels at 3200 K.

Independent NumPy reproducer measure.py reads the exported coefficient CSV,
stacks 10,000 finite two-flux slabs over black backing and compares to the
closed-form model. Over 620 spectral cases (4 pairs × 5 proportions × 31):
maximum absolute reflectance difference 3.54e-14, RMS 4.63e-15. The arithmetic
reflectance blend (equivalent to linear RGB blend after linear integration)
RMS .14642 versus this model reference. This validates implementation and
the difference between models, not empirical paint fidelity.

Actual native GPU flat audit chips equal the independent CPU display values
exactly (120 channels per illuminant). At interior mixtures, RGB baseline
display error versus independent finite slab is 31.72/31.94 codes mean
absolute per illuminant; K-M result matches after quantization. For the
synthetic 50/50 yellow/blue case, 6500 K RGB blend [145,154,133] versus
spectral [84,146,85], 3200 K [182,145,74] versus [122,135,41].
Two full 960×720 native images repeat pixel-exact. The flat center chips
are deliberate diagnostic inserts, not a pattern in a physical paint sample.

57 tests (53 lib +4 integration), Linux offline all-target check,
git diff --check. No new dependencies, no existing renderer/shader/material,
default scene, or game changes. Actual software-device invocation wall
0.091–0.203s including setup and both images; no production performance
or physical GPU/WASM claim. No empirical real-world measurements.
