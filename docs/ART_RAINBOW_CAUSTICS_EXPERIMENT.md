# Atmospheric art rainbow caustics

Independent neutral art witness; no existing renderer or game feature changed.

Primary references:
- Daimon and Masumura (2007), *Measurement of the refractive index of distilled
  water from the near-infrared region to the ultraviolet region*, Applied
  Optics 46, DOI 10.1364/AO.46.003811, 20 C four-term Sellmeier expression.
  Coefficients cross-checked against
  https://refractiveindex.info/?book=H2O&page=Daimon-20.0C&shelf=main.
- Jackson (1999), *From Alexander of Aphrodisias to Young and Airy*,
  Physics Reports 320, DOI 10.1016/S0370-1573(99)00088-5, geometrical optics,
  angular deflection and the darker band between the bows.
- Wyman et al. 2013, https://www.jcgt.org/published/0002/02/01/ for approximate
  CIE 1931 color matching functions, reused from the independent pigment study.

For impact parameter b in units of droplet radius:
i=asin(b), r=asin(b/n), deviation D=mπ+2i−2(m+1)r for internal reflection
order m=1 or 2; angular radius from antisolar direction |D−π|.
Stationary caustic impact b*=sqrt(((m+1)^2−n²)/((m+1)^2−1)).
A uniform incident cross-section uses b=sqrt(u) to sample area.
Each polarization transmits (1−R)^2 R^m across both interfaces and m
internal reflections, using dielectric Fresnel indices. Average the two
polarizations for unpolarized incident flux. Incident energy fraction is
binned before finite solar-disk convolution (projected uniform disk radius
0.266°), and divided by spherical annulus solid angle. Disk convolution
is a one-dimensional small-angle approximation, not exact spherical
convolution; no absolute atmospheric radiance is claimed.

31 wavelength bins 400–700 nm; 0.05° angular bins. Approximate 5778 K thermal
light and approximate CMF conversion to linear RGB using reference-white
adaptation. A baseline sets n=n(550 nm) for all wavelengths; B varies
n(λ). Both integrate Fresnel ray flux. The final offline LUT stores
four RGB curves, 3600 bins each, and is consumed by a standalone native
GPU compute shader with an artistic exposure. Identical angular sky
projection, hill shapes, sky and rain-haze background between A and B.
No calibrated atmosphere, droplet-size distribution, Mie scattering,
wave interference/supernumerary bows, multiple atmospheric scattering or
real rain are simulated. The background is stylized art only.

## Validation

`cargo run --offline --profile iter --example art_rainbow -- /tmp/bows`
produces two 960×540 native wgpu SwiftShader software Vulkan images.
Initial A-style background was overly flat; preserved captures, then
added modest stylized cloud/haze texture and slightly reduced common
exposure. The nondispersive comparator is an intentionally negative
control that has no colored separation. The dispersive output shows
a primary bow red outer/blue inner and secondary opposite, fainter,
with the expected darker gap.

Independent NumPy explicit 2D vector refraction/reflection from entry
to exit (not angular formula): 62 stationary rays agreement max
1.60e-12 degrees; 3162 additional ray-angle cases across 31 wavelengths
and 51 impact parameters per order max 1.92e-11 degrees. Numerical
agreement validates geometrical formula, not observational data.

400/700 nm indices 1.34355668 and 1.33051759. Primary stationary radii
40.5674°→42.4405°, secondary 53.6198°→50.2379°. Display-linear LUT channel
peaks (not monochromatic ray extremes) primary RGB radius
41.975°/41.625°/40.925°, secondary 51.025°/51.675°/52.875°.
Incident cross-section integrated geometric throughput before solar
convolution: primary 4.038–4.152%, secondary 0.608–0.629%, for the 31
wavelengths, no absorption. This is only single-drop ray power; brightness
in the art image has arbitrary common exposure.

Area sampling 16384→32768 rays per wavelength per order, relative L1 change
of both RGB curves within 36–57° = 0.00034588 (0.0346%). Offline LUT setup
~0.154 s measured. Both actual native captures repeat decoded pixels exactly.
59 tests (55 lib, 4 integration), offline Linux all-target check and diff
check pass. Total process ~0.265–0.282 s for 3 LUTs plus 2 image readbacks.
No GPU/FPS/WASM/production performance claim. Source/evidence include
angle and LUT CSVs, independent vector audit script and rejected earlier
background. No remote services or game changes.
