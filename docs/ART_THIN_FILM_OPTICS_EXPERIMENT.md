# Spectral thin-film interference — isolated neutral art optics study

Primary reference: Laurent Belcour & Pascal Barla (2017), *A practical
extension to microfacet theory for the modeling of varying iridescence*,
DOI 10.1145/3072959.3073620,
https://belcour.github.io/blog/research/publication/2017/05/01/brdf-thin-film.html.
This is a simpler smooth dielectric single-film study, not their complete
rough-film BRDF or spectral analytic approximation.

For an incident medium n0, film n1, substrate n2, Snell's law sets
cosθj. Fresnel signed field amplitudes use characteristic tangential
admittance q=n cosθ for s and q=n/cosθ for p, r_ij=(q_i−q_j)/(q_i+q_j).
Round-trip phase δ=4π n1 d cosθ1/λ. Airy coherent reflectance for each
polarization is
R=(r01²+r12²+2 r01 r12 cosδ)/(1+(r01 r12)²+2 r01 r12 cosδ).
Average s and p. All internal coherent reflections included. No external
absorption, conducting substrate, evanescent waves, rough-surface angular
filtering, film thickness variation within a subpixel, or complete
transmission handling. Input indices restricted to film/substrate >=
incident and finite bounded wavelengths/thickness. Example indices
1 / 1.38 / 2.1 illustrative dielectrics, not a measured material.
Uses Wyman et al. approximate CIE CMFs and 6500K thermal white adapted
to D65 as in prior pigment study (not actual D65). Display RGB unclipped in
API, nonnegative clamp only for artistic native screen output.

## Reproduction/results

`cargo run --offline --profile iter --example art_thinfilm -- /tmp/film`
generates 80×128 offline LUT over incidence cosine and 0–1200nm thickness.
Three modes: uncoated control, naive three monochromatic wavelength point
samples assigned to RGB (610/550/460nm), and full 61-band spectral quadrature.
GPU uses ordinary bilinear interpolation from the LUT. Combined fixture LUT
491,520 bytes (three treatments including redundant uncoated values),
single candidate table 163,840 bytes, no changes to production textures
or shaders. Actual native SwiftShader renders same ellipsoid/softboxes
with two material orientations and a flat angle/thickness diagnostic
sweep. Curved object environment reflection is illustrative and its
view angle corresponds to a mirror-reflected white environment; not
a calibrated microfacet renderer or actual glass transmission. Initial
type-inference compile failure corrected; initial psychedelic noisy
thickness variation retained and replaced by a smoother field.
All three actual native 960×420 captures repeat decoded pixels exactly.

Independent complex characteristic-matrix solver (measure.py)
matches Rust Airy reflectance on 2,562 values, max4.44e-16, RMS6.00e-17.
Zero thickness matches direct substrate Fresnel, equal film/substrate
index removes thickness effect, bounded reflectance tests passed.
Against 301-band 1nm quadrature over 1,323 channels, linear RGB MAE:
three point samples 0.0176598, 61-band direct 0.000004106, interpolated
61-band LUT 0.00027674 (−98.43% vs point samples); individual max errors
0.076735, 0.00002826, 0.0020525 respectively. Independent complex-matrix
and dense spectral conversion on 1,875 native diagnostic display RGB
channels: three-point MAE9.1749 codes, full spectral LUT MAE0.1925
(−97.90%), maxima 79 and 8 codes. Display diagnostic is specific to
the chosen stack, angle, thickness, illumination and transform, not
an empirical observation.

63 tests (59 library +4 integration), Linux offline all-target check,
git diff --check. Native software end-to-end process .212/.222s, offline
LUT generation ~.098 s; no production FPS, physical GPU/WASM or measured
film claim. No production renderer, shader, material, defaults, remote
or game changes.
