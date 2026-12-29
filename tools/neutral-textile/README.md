# Offline neutral textile optics witness

This is an opt-in numerical material specimen for decorative textiles. It is
not a shared renderer, game/runtime change, measured cloth BRDF, nor a
fiber-level multiple-scattering solver. Core uses NumPy only; the optional
CPU curved swatch requires Pillow. No new Cargo dependencies, scene
tracing, gameplay systems, or GPU performance assumptions.

## Model and research
- Conty Estevez & Kulla, *Production Friendly Microfacet Sheen BRDF*, SIGGRAPH
  2017 course: https://blog.selfshadow.com/publications/s2017-shading-course/imageworks/s2017_pbs_imageworks_sheen.pdf
  (Charlie distribution; intentionally omit the artistic nonreciprocal
  terminator softening; no renderer code copied).
- Irawan & Marschner, *Specular Reflection from Woven Cloth*, ACM TOG 2012,
  https://doi.org/10.1145/2077341.2077352 (macroscopic reflectance differs from
  detailed yarn textures).
- Zeltner, Burley & Chiang, *Practical Multiple-Scattering Sheen Using
  Linearly Transformed Cosines*, SIGGRAPH 2022,
  https://disneyanimation.com/publications/practical-volumetric-sheen/
  (more complete volumetric fiber response, not equivalent to Charlie;
  Blender Principled fabric images use this different model).
- Yu et al., *Realistic Cloth Rendering with a Ray-Wave Hybrid Shading
  Model*, SIGGRAPH Asia 2025,
  https://research.nvidia.com/labs/rtr/publication/yu2025realistic/
  (simulation-derived ply optics, more costly and not needed for this
  ordinary rough upholstery specimen).
- Khronos glTF sheen extension material layering discussion:
  https://github.com/KhronosGroup/glTF/blob/main/extensions/2.0/Khronos/KHR_materials_sheen/README.md

Isotropic NDF D(r,μh)=(2+1/r)/(2π)(1−μh²)^(1/(2r)),
r∈[.1,1], normalized projected area ∫D μh dω=1. Derive projected
P(μ)=∫ D(m)[v·m]+ dω directly from the NDF, rather than using a fitted
masking curve. At m_z=t, a=μt, b=√(1−μ²)√(1−t²), integrate azimuth
analytically: 2πa if a≥b, otherwise
2[a acos(−a/b)+√(b²−a²)]. Split the polar integral at
t=√(1−μ²), with analytic tail μ^(3+1/r); evaluate the other term with
Gauss quadrature. Correlated Smith Λ=P/μ−1, hence stable denominator
4[μ_l P_v+μ_v P_l−μ_l μ_v] (reject exactly simultaneous tangent pair).
Only aligned geometry/shading normals. No measured fiber Fresnel.

For RGB tint s, specular directional albedo budget E_s,c=s_c E,
A=1−E_s,c, Abar=2∫μA dμ; diffuse complement
ρ A_i A_o/(π Abar). With exact E this is reciprocal and energy bounded.
We compute E with numerical quadrature; at μ_v=0 the analytical limit
E=1 from half-vector change of variables canceling fμ. Table interpolated
in r and μ; exact piecewise-linear cosine average. A separately derived
numerical upper budget min(1,E+1e−4) conservatively reserves slightly more
energy; this is empirical validation over sampled heldout domains, not a
formal safety certificate for arbitrary inputs or measured reflectance.
No artistic additive rim.

## Reproduce
Test on NumPy 2.3.5, Pillow 13.0.0 (optional swatch), Linux CPU:
```
python fabric_sheen.py table.npz
python -m unittest -v
OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1 python benchmark.py
python render_swatch.py swatch --albedo /path/to/verified-diffuse.jpg --width 480 --height 360 --samples 128
```
Use only trusted locally generated NPZ data; not an adversarial archive
parser. Data stored as physical E separately from numerical budget.
No asset is distributed in source repository.

## Actual results
Eight test groups passed. Default 65×193 lookup table (203,304 bytes f64).
Independent 12 roughness × 19 view angles with 192×384 quadrature,
original directional E interpolation ≤4e−5 absolute, actual unguarded
lookup visibility max furnace discrepancy .000133739. Numerical budget
actual signed error [−.000233739,+2.13e−11] (roundoff); tested no meaningful
excess. Reciprocity and zero tint exact within floating tolerance. NDF
normalization and grazing endpoints independently integrated.

Measured five warm CPU runs with 96 heldout directions: varying roughness
fresh exact per-query projected-area integration vs cached direct lobe
86.08×, relative L2 3.8749e−5; fixed roughness vs vectorized exact
4.17×, relative L2 1.2184e−4. Varying roughness directional albedo
evaluation 470×, rel L2 2.8423e−5. These are isolated stages,
table precomputation excluded; parallel CPU renders were present, and
no whole-frame/GPU acceleration is claimed. Includes benchmark script.

Actual curved optical swatch used photography-derived CC0 Poly Wool
Herringbone diffuse map recolored to illustrative base RGB; source
https://polyhaven.com/a/poly_wool_herringbone, photographer colormass,
processing Rico Cilliers, https://polyhaven.com/license. Official API
physical dimensions .270078854867×.275700002909 m, actual 1024×1045 map.
Exact overlap linear mip area reduces odd dimensions all the way to 1×1
with mean drift ≤6.19e−13. Uses geometric normals, no invented bump.
Unit-integral broad directional cap radius 12°, identical exposure and
geometry, 20° and 65° incidence. At 480×360, 128 angular samples:
mean linear radiance .0475469→.0550382 and .0282650→.0298318;
mean of 6 outer columns on each side .0153250→.0340265 and
.0306780→.0397125. 96×72 independent angular refinement 64→256
relative L2 .0015459/.0022356 for Charlie. A restrained edge lift changes
with lighting; this is a controlled optical witness, not a photo or
Blender volumetric sheen pixel-equivalence claim.

Separate private Blender evidence uses photographic diffuse, roughness
and GL tangent normal maps, matched four arms (box baseline, rounded
matte, texture only, texture + volumetric sheen). Independent quality
review rejected first overly bright smooth/foam-like pilot; refined
lower-key lighting and full source normal improve macro detail. Still
static shaped cushion (not deformation physics), no game integration.
Adaptive chord subdivision preserves the seam and mandatory flattened
contact-transition rings; 96×32 sampled local-nearest max .547 mm and
worst projected outer support .471 pixels in heldout numerical study,
not a certified global Hausdorff bound. Whole specimen material optical
change is separate from the exact Charlie lobe proof.

## Adaptive geometric profile
`adaptive_profile.py` is a second standalone numerical tool: a bounded,
deterministic fixed-budget chord refinement for separable parametric
surfaces, with mandatory feature knots and heldout transverse probes.
It is not a certified global error bound, dynamic game LOD, or cloth
simulation. Unconstrained refinement incorrectly allocated no complete flat
underside triangles even though support error was small; rejected it and
placed explicit C1 transition/flat-contact rings before adaptive allocation.
96×32 refined cushion grid reproduces the tested knots exactly, 2,978
vertices / 5,952 faces; top/bottom poles exact, outward winding, manifold,
positive volume and no degenerate faces. Near-contact footprint .125380 m²
at deliberate 0.15 mm support gap (no force-based contact model).
Heldout local sampled one-sided nearest RMS/P95/max .1757/.3401/.5467 mm,
projected outer convex-support errors .348/.471 pixels, normal P95 4.459°
(geometry face normals). 64×24 is a possible overview-only candidate
with .938/.673 px support errors; not default. Independent ellipsoid:
same θ32 budget max heldout chord 3.749→2.937mm; φ16 unchanged 4.104mm.
This is not proof all surfaces benefit or all details are sampled.

Matched actual Cycles 4.3.2 960×720 at 64 samples: same final shape,
physical map, lighting and camera, dense uniform 14,080 total triangles
including piping vs adaptive 7,488 (−46.82%). Full-image normalized
display RGB RMSE .003429 overview, .011676 macro; equal Gaussian σ2
diagnostics .000975/.003117. Visual comparison does not reveal obvious
silhouette degradation at this resolution; metrics are not a general
photorealism score and dense geometry is not analytic ground truth.
Cross-seed independent actual fixed macro ROI (x100:850,y80:300),
Gaussian highpass σ2 of mean display RGB: rounded matte correlation
.05823, photographed texture .89916 and fabric .87939; mean RGB
RMS codes 1.34, 4.32, 3.74 respectively, no >250 code clipping. Actual
texture is reproducible and not stochastic render grain. The additional
volumetric sheen on the Cycles cushion is subtle, not claimed as a major
perceptual improvement on this shape. The isolated Charlie angular
response is independently visible in the curved swatch.
11 actual test groups pass, including separate sampled geometry controls.
A tight initial area assertion differed by 2.7e−9 m² on root; replaced
with explicit 1e−8 m² tolerance, retained topology/shape/hash checks.
No frame-time or production-render claims.
