# Neutral decorative paper: finite-layer diffuse optics and actual lamp witness

An isolated offline research specimen for artistic thin paper. No changes to game, shared renderer, gameplay or defaults. No measured paper parameters, full BRDF, calibrated luminaire, real-time GPU performance, or photoreal claim.

## Primary sources and scope

- P. Kubelka (1948), *New Contributions to the Optics of Intensely Light-Scattering Materials. Part I*, https://doi.org/10.1364/JOSA.38.000448.
- P. Kubelka (1954), layers, https://doi.org/10.1364/JOSA.44.000330.
- Paper spatial light-spread study, https://library.imaging.org/jist/articles/47/4/art00007: a further parameter is needed to describe spatial spread. Two-flux model does not predict lateral spread, point spread function, anisotropic scattering, fibre phase functions or ballistic light.
- Commercial shoji paper optical properties, https://www.jstage.jst.go.jp/article/transjtmsj1972/56/7/56_7_T35/_article/-char/en. Fibres/aggregates and haze matter. Distinct material measurements in stencil lampshades https://doi.org/10.2150/jlve.32.218 cannot be transferred to white paper. Do not infer K,S from an RGB diffuse texture.

Appearance source `Paper001` CC0 from ambientCG https://ambientcg.com/view?id=Paper001, actual 1024×600 color and OpenGL normal maps from https://ambientcg.com/get?file=Paper001_1K-JPG.zip; no documented metric tile size, explicitly assign illustrative repeat 0.30×0.17578125 m (equal texel aspect). Brown packing-paper `Paper004` CC0, https://ambientcg.com/view?id=Paper004 (documented ~0.3 m square repeat), is an unrelated appearance reference, not assumed to be white shade data. Its maps were inspected but not used in final lighting fixture. Hashes in source-manifest.json. No source imagery vendored.

## Mathematical contract

Let K,S ≥0 be absorption and scattering coefficients in inverse length; d≥0 homogeneous layer thickness in the same length unit. For diffuse flux I+,I−, the differential matrix is [[−K−S,S],[−S,K+S]], with I+(0)=1, I−(d)=0. Let z=d√K√(K+2S), h=d tanh(z)/z (limit d at z=0). Exact R=S h/(1+(K+S)h), T=sech(z)/(1+(K+S)h). A calculated directly from stable expm1 rather than subtractive cancellation: [expm1(−z)²/(1+exp(−2z))+K h]/[1+(K+S)h]. Pure scattering R=Sd/(1+Sd), T=1/(1+Sd); pure absorption R=0,T=e^(−Kd), zero thickness transparent. Unitless flux fractions and passive closure; no boundary Fresnel or directional scatter. Layers composed using independent front/back reflectance and reciprocal T: for A then B, denominator D=1−R_Aback R_Bfront, R_front=R_Afront+T_A²R_Bfront/D, R_back=R_Bback+T_B²R_Aback/D,T=T_AT_B/D. Reject singular perfect reflector cavity.

For known diffuse R,T,d, let A=1−R−T, z=2 asinh√[A(A+2R)/(4T)]. c=sinh(z)/z (limit 1), S=R/(Tdc), K=A(1−R+T)/(2Tdc). T lower bound 1e−12 is explicit numerical policy, not measured detection limit; A near zero is poorly conditioned from noisy input. No inversion for opaque T≈0, no recovery of scattering anisotropy or surface interface.

## Independent numerical controls

256 independent matrix exponentials maximum R/T error 1.05e−14; 243 adaptive ODE controls 1.04e−12. 100,000 extreme finite cases energy closure ≤3.33e−16 and all R/T/A passive. Split slab error 4.44e−16, asymmetric three-layer association/reversal and independent transfer error ≤5.12e−15. Inverse 28,783 accepted random synthetic parameters (others T below policy); replay R/T max 2.22e−16/3.33e−16, K relative 1.30e−7, S 3.62e−14 (roundoff and conditioning). Independent additional heldout 9,929 cases replay ≤2.22e−16. Synthetic measurement error ±.001 absolute in R or T at .1mm causes max K shift 2.16%, S .223%; at .4mm .952%/.609%. Model calibration is not equivalent to arithmetic accuracy.

At explicitly illustrative K=.5 mm⁻¹ and S=15 mm⁻¹, 0.1 mm sheet R=.576851,T=.374964,A=.048185; doubled thickness R=.698403,T=.210715,A=.090882 (same homogeneous layer). 0.8 mm T=.017720. Three uniform linear LUTs (128/256/512 rows) were rejected: 256 table 6144 bytes and max abs T error 8.93e−5, but 500k heldout query stage direct 9.44ms vs lookup 26.14ms median (root CPU under simultaneous render; autonomous isolated agent observed direct 8.74 vs 16.45ms). The exact formula remained faster on both tests. This is a numerical stage, not game FPS.

## Actual optional formation and rendering

Seed1271 deposits 90,000 illustrative line fibres in periodic domain (0.3×.17578125 m), lognormal lengths clipped .45–2.8 mm, partial machine-direction orientation, conservative cloud-in-cell interpolation through 12 points per line. Ledger relative deviation 1.182e−16 of integrated synthetic line length. A bounded model formation/thickness field (not calibrated mass density) includes correlated smoothing. Thickness .08951–.11197 mm, mean .099865 mm; exact R/T maps generated from the same stable slab. Mean T=.375653 (single); .211346 (doubled). 16-bit maps quantization error ≤7.63e−6, pairwise codes sum ≤65535. This is an example of spatially variable coefficients, not a reconstructed fibre microstructure or measured translucency map.

Actual thin curved open paper fixture (same geometry in arms) with timber hoops/ribs/pendant, a real point light at same fixed output, identical studio lights/exposure/camera. Cycles materials use the two-flux-derived R/T maps as diffuse/reflection and diffuse/transmission weights; multiply both by authored sRGB photo appearance. Additional attenuation and shading normals mean not an exact instrument reading of K-M flux or spatial scatter. Opaque baseline retains the same R and has T=0 (remainder absorbed). Translucent-off keeps material unchanged but internal source disabled. Nominal doubled hems use second pair of maps. No emissive paint or fake bloom. Texture/normal appearance and transport are separate inputs; no modeled directional fibre scattering or self-shadowing along actual paper microstructure.

The first pilot looked pale and uniformly illuminated; refined source position, external fill, warmer interior, framing, actual ribs, mapped thickness and subtle table texture. Actual high-resolution control and macro details are inspected separately. Rejected pilot preserved. CPU only.

## Reproduce

Python 3.12+ NumPy, SciPy, Pillow; optional Matplotlib; Blender 4.3.2. No external service cost.

```sh
python -m unittest -v test_kubelka_munk.py test_fiber_sheet.py
python benchmark.py --out benchmark.json
python fiber_sheet.py --out ./optical-maps
python plot_optics.py --maps ./optical-maps --out optics.png
# Set exact paths to downloaded assets and generated map directory.
LAMP_OPTICAL_MAPS=/path/to/optical-maps LAMP_WIDTH=960 LAMP_SAMPLES=128 LAMP_POWER=7 blender -b -t 3 -P paper_lamp.py -- translucent overview /path/to/output /path/to/Paper001_1K-JPG_Color.jpg /path/to/Paper001_1K-JPG_NormalGL.jpg .3 .576851 .374964
```
Modes opaque/translucent/translucent-off, views overview/oblique/macro. `LAMP_CONSTANT_OPTICS=1` retains same geometry, mean R/T for each layer, same photo, same lighting. Optional LAMP_SEED for independent noise. Preserve all comparison variables. Eleven test groups, independently reviewed. No game integration.

A separate matched computation comparison uses the actual 90k fibres ×12 samples ×4 CIC corners, identical positions and weights. Warm interleaved nine repetitions include index/weight construction. Existing bincount 48.62 ms vs add.at 56.12 ms (root CPU), 13.35% faster stage / 1.154×; independent agent 44.56 vs 51.85 ms (14.1% less time). Max cell absolute 6.51e−19, relative L2 1.27e−16; both conserve total line length to 1.182e−16 relative. Independent process peak RSS 117120 vs117124 KiB, no meaningful memory gain. Existing approach retained; this is not a rendering or GPU speedup.

Final independent visual QA: the three matched 960×720 overview arms expose actual warm interior transport through paper, with clear horizontal and vertical timber support shadows, and cool/dim external illumination with the internal point light off; a second oblique view confirms geometry. The macro constant-vs-field control is nearly visually indistinguishable and does not establish perceptible fibre detail or a visual benefit of the synthetic thickness map. Keep this negative outcome. No claim of exact quantitative rendered physical radiometry; display-space diagnostics only. Final 6 regular renders plus the constant optical macro, 4 discarded pilot renders.
