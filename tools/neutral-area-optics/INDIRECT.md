# Neutral indirect angular field compression and material partition

Standalone offline extension of the unoccluded direct-area material study.
No shared renderer, game, scene visibility or GPU integration. The angular
representation accepts caller-supplied sampled incident directions, PDFs
and first-hit patch IDs on a declared neutral optical specimen, using a
pre-existing diffuse radiosity field. It does not trace a scene itself. Use
a local tangent frame with the geometric normal +Y. This is not a fully
coupled glossy transport solution or physically certified asset format.

## Incident energy partition

Given a solved diffuse outgoing exitance field B that includes emission E,
the indirect radiance source is (B−E)/π at the first hit along the incident
direction. Calibrated scalar indirect irradiance H_ind=H_full−H_direct.
Emitted direct is deliberately excluded. Evaluate direct separately with
the coated BRDF; do not add it to a baked total. Existing radiosity used
diffuse reflectance, so adding a receiving glossy response does not
propagate changed multiple-bounce energy back into the environment.

For diffuse complement A(r,μ) from the prior deterministic dielectric table:
K(n,r)=∫ L_ind(ω) A(r,max(n·ω,0)) max(n·ω,0)dω;
H(n)=∫ L_ind(ω) max(n·ω,0)dω.
L_ind_diffuse=(ρ/π) A(r,n·v)/Abar(r) K(n,r).

Separate single-scattering GGX visible-normal sampling estimator weight is
F(v·h) G1(n·l). Missing/lower receiving hemisphere rays are counted as zero
in the unconditional sample count. Sampling uses the sphere-cap GGX VNDF
parameterization from Dupuy & Benyoub,
[Sampling Visible GGX Normals with Spherical Caps](https://arxiv.org/abs/2306.05044)
(2023), consistent with [Heitz 2018](https://jcgt.org/published/0007/04/01/).
The indirect glossy term is one bounce against a previous diffuse radiance
field, not full path tracing. Source emission must be excluded.

## Compact angular representation

Per sampled upper hemispherical D and hit j, RGB weight
w=(B_j−E_j)/(π p(D) N), with PDF on solid angle. Unresolved rays zero.
Normalize per channel so sampled flat Σw D_y=1 and retain compatible
cached H_ind separately; positive H_ind with no observations rejects.
Equal-solid-angle bins (uniform D_y, periodic azimuth) accumulate W=Σw
and per-RGB M=ΣwD. Estimate μ_bar=clamp(n·M/W,0,1),
K≈Σ W μ_bar A(r,μ_bar).
Do not normalize M/W to unit length; this loses the correct first moment.
Nonlinear angular integration is approximate, and sharp indirect specular
is not stored here.

FP16 normalized weights/moments reduce storage; restore ||M||≤W after
independent rounding and rescale per channel to exact flat H_ind. Reject
severe nonphysical moments, inactive channel contamination, invalid
hemisphere/PDFs, lost positive energy, overflow and unbounded shapes.
Spatial blending of calibrated W/M is linear; caller establishes static
patch geometry and interpolation. The optimized evaluate_queries shares
the roughness lookup row across bins, uses physical cosine interpolation
fractions (fast quadratic-axis indexing only for exactly matching axes),
and evaluates one patch/channel matrix at a time. evaluate_weighted
accepts caller-interpolated distributions per receiver.

## Reproduce

NumPy; SciPy for independent VNDF tests. No engine dependency changes.

~~~
cd tools/neutral-area-optics
python -m unittest -v test_indirect_angular test_indirect_partition
# Neutral source.npz: directions[P,N,3], pdf[P,N], hits[P,N] (−1 unresolved),
# nonemissive_exitance[J,3], target_indirect[P,3].
python indirect_angular.py compress source.npz bins.npz --ny 12 --nphi 24 --storage f16
# queries.npz: normals[Q,3], roughness[Q] same declared local frame.
python indirect_angular.py evaluate bins.npz queries.npz /tmp/neutral-albedo.npz response.npz
~~~

Output K,H patch×query×RGB and source SHA256, not display colors. Local
bounded NPZ members, no pickle. Fingerprint binds supplied archive, not a
physical measurement certificate. Independently validate new scene/material.
compose_indirect keeps coated diffuse, isolated indirect specular and
plain diffuse baseline separate. Neither the partition nor the sampling
functions query geometry or runtime scene visibility.

## Actual validation 2026-12-26

**Compression.** Actual fixed neutral gallery, 130 floor patches with two
independently shifted 4,096-ray hemispherical samples per patch (532,480
draws per trace). Real stone normals and roughness from CC0 Stone Tiles,
3.2m. Specialist sweep 4×8,8×16,12×24,16×32,24×48,32×64; heldout ray
sampling dominated fine compression. Chosen12×24, normalized FP16 W/M
898,560 bytes + H_ind, versus12,779,520 raw float32 direction/RGB weights
(92.97% smaller angular payload; not a GPU storage claim). Specialist
same-trace relative L2 .04203%, heldout .14815%; dark contacts higher
relative error but small absolute values. Flat target exact after decode.

Final generic optimized evaluator, separate272 paired stone normal and
roughness queries (256 Sobol real texels+16 extreme real texels), 130
patches, 3 warm single-BLAS-thread CPU runs: exact4096 rays2.678s median,
compact bins .471s (5.68× CPU evaluation stage, not full-frame or GPU FPS).
Same-trace relative L2 .0004774 (0.04774%), independent trace .0017516,
sampling alone .0016893. Flat H error3.89e−16. Generic pack reproduces
prior FP16 byte-for-byte; generic spatially interpolated diffuse room
evaluation matched prototype to 6.76e−17 global relative L2. Nine new
Python tests, including flat closure, nonlinear independent rays,
overflow/malformed inputs, fingerprint, single-direction, independent
VNDF furnace, and direct exclusion/complement.

**Offline neutral room witness.** Existing5,606-triangle decorative
gallery; real stone diffuse/normal/roughness same CC0 maps verified in
the previous study, 800×540 fixed close camera. Nonfloor native static
photo pixels retained bit-exact. 181,459 native floor pixels selected by
standalone material mask. Actual BVH only for optical segments of this
fixed neutral scene; the prototype is not shipped as runtime code.
Direct finite rectangle area QMC, 256 draws per pixel =46,453,504 optical
segments, 2,200,775 obstructed, zero unresolved,170.90s CPU. Tried
area+VNDF MIS based on [Veach & Guibas 1995](https://graphics.stanford.edu/papers/combine/);
only ~4% VNDF draws hit rectangle for this view. Matched actual 3,063
heldout pixels: 64 area196,032 rays, .01168 layer/.02492 spec relL2 vs
independent1024 total-draw area+VNDF reference; 64+64 was .01225/.02548
at slightly higher rays. Rejected MIS for this specific camera/light.
256 area .003634/.007551 heldout, no universal preference.

Indirect diffuse two angular traces plus exact prior scalar calibration.
Indirect glossy128 VNDF samples/pixel, 23,226,752 draws,21,834,341 above
geometric horizon,375 unresolved+99 unsupported back hits (zero),
135.83s CPU. Heldout32/64/128 vs512 indirect-spec relative L2
.04534/.03045/.01795. Generic VNDF and estimator reproduced prototype
on3063 points to2.23e−16. B remains prior diffuse solve; this is one
glossy response, not fully coupled response.

Independent actual Cycles64 spp, no denoise, same camera/light/geometry/
photographic maps, full Principled coated floor vs Lambert remainder
with diffuse/glossy bounces. Reference coated/flat floor mean
.051607/.034487 in eroded165,021-pixel mask. Matching local matte
mean .032442; hybrid coated .049718 (3.66% lower than coated reference).
Raw floor RGB RMSE vs full coated reference: prior baked diffuse .032072;
matched local matte .027902; coated-direct+indirect diffuse .022480;
hybrid with indirect spec .016581. Relative reduction vs matched matte
40.58%. Identical Gaussian σ2 all images .022371→.003170 (~85.83% lower,
low-frequency diagnostic, not photorealism score). Nonfloor pixels of
hybrid/matte bit-identical. Contact shadows and restrained floor
reflections changed; furniture stylized, reference noise visible, no
actual hardware performance/whole-room material equivalence. Ray count
precludes a real-time FPS claim. Actual evidence and scripts delivered
separately; no gallery or materials committed here.

**Held-out camera.** Independent 480×324 Cycles 48 spp coated/flat
references, eye [-1.90,1.22,1.58], look [.25,.42,-.45]. Real floor mask
23,043 pixels (18,504 eroded); direct128 + indirect spec64 draws, same
calibrated angular field. Matte .032558, hybrid .042919 vs coated
reference .0441968 (−2.89%). Raw floor RMSE .023003→.019174 (−16.65%);
Gaussian σ2 diagnostic .0127876→.0028948 (−77.36%). Direct-only coated
was slightly worse than matte. Nonfloor pixels bit-identical.
Independent visual QA found the local floor highlight and broader fill
more credible, but the geometry and furniture remain stylized and underlit.
Independent spherical-cap quadrature at four new roughness/view pairs,
65,536 Sobol samples each, max absolute error vs LUT 4.04e−5, white
furnace .9999596–.9999929. No runtime integration, no GPU performance claim.
