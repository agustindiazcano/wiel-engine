# Finite-slab porcelain relief witness

Neutral standalone decorative material study, $0. No production integration
or model of a specific commercial porcelain.

Primary source: Paul Kubelka, [New Contributions to the Optics of Intensely
Light-Scattering Materials, Part I (1948)](https://doi.org/10.1364/JOSA.38.000448).
The homogeneous plane-parallel two-flux equation with inward and outward
diffuse flux F and B in depth x is
dF/dx=−(K+S)F+SB, dB/dx=−SF+(K+S)B.
The incidence boundary conditions are F(0)=1, B(d)=0.
For g=sqrt(K(K+2S)), the exact finite-layer fractions are
R=S sinh(gd)/(g cosh(gd)+(K+S)sinh(gd)),
T=g/(g cosh(gd)+(K+S)sinh(gd)), and A=1−R−T.
For K=0, R=Sd/(1+Sd), T=1/(1+Sd); S=0 recovers Beer attenuation.
The implementation scales away the growing exponential and uses expm1
for thin slabs. Finite coefficients and domain are bounded explicitly.

The synthetic relief is an analytic tilted circular porcelain panel,
with procedurally carved curved leaves, engraving, variable wall
thickness and computed normal derivatives. Absolute thickness is in
millimetres; the three broadband K,S coefficient pairs are **illustrative**,
not measured ceramic constants or spectral colorimetry. The local model
does not transport photons laterally and does not model glazing
physically, Fresnel interfaces, directional scattering, shadowing within
the carving, or repeated layers; the decorative glaze accent is the
same in both renders and excluded from flux accounting. The disk is
viewed orthographically, with local two-flux responses under a smooth
warm broad backlight and cool front light. A shared Reinhard display map
and sRGB encoding are applied only after radiometric approximations.

Negative control: same exact geometry, ray samples, normals, lighting,
colors, display mapping and composition; only the local optical thickness
is forced to 2.55 mm. The candidate uses the computed relief thickness.
This is a causal illustration of thickness dependence, not a BSSRDF,
a photograph or calibrated lamp output. The unchanged background is
asserted bit-for-bit. A separate CSV records 401 thicknesses in each of
three bands, with R/T/A and input coefficients. The code tests the
analytical expression against an independent thin-layer first-order
recursive doubling solver (including all diffuse inter-layer returns),
energy conservation, monotonicity and pure absorption/scattering limits.

Reproduction without touching the crate or game:
```sh
rustc --edition=2021 --test src/art_porcelain.rs -O -o /tmp/porcelain-tests
/tmp/porcelain-tests
rustc --edition=2021 -O examples/art_translucent_porcelain.rs -o /tmp/porcelain
/tmp/porcelain /tmp/porcelain-witness
```
The standalone source intentionally imports only its dedicated art module.
No engine library or application wiring is required.


Validation, 2026-12-24: two focused native Rust tests passed. At 840×720,
four samples/pixel, the first lighting/material pilot produced a flat-looking
plate (7.9552 mean absolute display-code difference over the specimen).
The selected higher-absorption, softer-front-light variant produces 14.3577
codes with the same scene and identical 280,459 background pixels. The two
native renders together took 4.878 s on the CPU-only environment. 1,203
native flux CSV samples independently checked by 1,024-step RK4 integration:
max R error 6.33e-15, max T error 1.49e-13; R+T+A residual 1.11e-16.
This is not a GPU performance result; the reproduction commands above regenerate the selected model outputs.
