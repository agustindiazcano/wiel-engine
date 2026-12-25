# Isolated ideal birefringent quartz wedge mosaic (2026-12-24 ART)

Primary source: Ghosh, [Dispersion-equation coefficients for the
refractive index and birefringence of calcite and quartz crystals
(1999)](https://doi.org/10.1016/S0030-4018(99)00091-7).
Coefficients cross-checked from [ordinary](https://refractiveindex.info/?book=SiO2&page=Ghosh-o&shelf=main)
and [extraordinary](https://refractiveindex.info/?book=SiO2&page=Ghosh-e&shelf=main)
room-temperature alpha-quartz entries attributing this dispersion data.
Optical mineralogy context: crossed polarizers reveal interference colors
from orientation, thickness and retardance, rather than material paint.

At normally incident ideal parallel ray, angle θ to optic axis,
1/n_eff²=cos²θ/n_o²+sin²θ/n_e². Linear birefringence retardance
δ=2π d(n_eff−n_o)/λ. For projected optic-axis azimuth φ relative to
first linear polarizer, ideal crossed analyzer intensity relative to
already polarized input I=sin²(2φ) sin²(δ/2); parallel I=1−I_cross.
The scalar-control omission of sin²(2φ) is valid at maximum φ=45°
only, so fails at extinctions and stage rotation. At 45° stage change
crossed powers sum to maximum crossed power. No depolarization,
circular birefringence/optical activity, walk-off, Fresnel interfaces,
multiple reflection, temperature variation or measured sample geometry.
Alpha-quartz can be optically active, so ideal optic-axis extinction
here is not a guarantee for real microscopy.

Spectral 400–700 nm, approximate Wyman analytic CIE CMFs, 6500K
Planck-shaped white adapted to display D65 by existing art_pigments
helper, not measured illumination or colorimeter accuracy. 128²
float32 lookup over axis cosine and d=0–180µm at 61 spectral samples,
actual decorative wedge 15–160µm and 25 illustrative Voronoi
orientation domains. Two polarizer stage angles, same wedge/material,
not directional lighting (transmission geometry). Grain outlines are
graphic, not a real micrograph.

- Independent complex rotated Jones amplitudes, 3100 combinations:
  max crossed intensity error5.55e−16, power conservation error6.66e−16,
  45° stage complement error3.33e−16. Ghosh formula at 550nm
  n_o1.54594845/n_e1.55510822, delta .00915977.
- Independent NumPy spectral transform at entire LUT nodes max parity
  5.96e−8 (float32 values), 1024 sampled requests: direct 61 vs301
  spectral integration RGB MAE2.397e−5/max1.27e−4; LUT including
  interpolation vs301 MAE.000667/max.006582. Not exact spectral
  colors, approximation can require finer sampling at high orders.
- Negative display gamut: 42.29% of sampled full-orientation RGB
  triples have one or more channels outside [0,1]; direct channel
  clipping changes linear luminance by mean .007758/max.064349.
  Neutral-axis RGB compression preserves luminance to2.22e−16 for
  valid luminances; not a perceptual hue/gamut solution. Earlier
  clipped-gamut images retained. Actual art still saturated, this is
  an ideal optical model not calibrated microscope photograph.
- Native diagnostic max1 8-bit code vs independent LUT+compression,
  3 images repeat exactly. Retardance-only scalar control unchanged
  under 45° stage rotation, crossed changes by mean85.40 display
  codes and shows real model extinction/rotation. Parallel analyzer
  complementary in linear input power (before display gamut mapping).
- Native single compute dispatch/image, fixed LUT262144B and grain
  data400B, no extra geometry or default integration. SwiftShader
  software process 3 images incl LUT .233/.259s, RSS22688/22396KiB.
  No physical GPU FPS/WASM validation.
- Reproduce offline: `cargo test --offline --profile iter art_birefringence --lib`;
  `cargo build --offline --profile iter --example art_crossed_polar_quartz`.
  Run standalone binary with output prefix. Verify.py independently
  evaluates Jones model, approximate spectral quadrature, display gamut
  diagnostics and actual native captures.
