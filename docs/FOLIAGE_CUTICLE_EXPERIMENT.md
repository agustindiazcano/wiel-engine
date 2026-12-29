# Foliage cuticle texture and inexpensive TOASTER path

Local reversible experiment. Base of this patch 86f39ad (local shadowed
transmission candidate, upstream a565b33 v0.1.3); same game test branch
82e80b2 (palm 336 triangle experiment) used for all images. No remote
changes; no hardware FPS claim.

## Problem and hypothesis

The existing texture painted overlapping needle/cluster strokes over
actual leaf geometry; large high frequency variation in height caused
an effectively coarse relief and a dusty/gravel appearance. Leaf
surface optics have distinct shallow specular reflection and pigment
scattering. Bousquet et al. measured directional/spectral BRDF of real
leaves and identified the impact of cuticle roughness (2005,
https://doi.org/10.1016/j.rse.2005.07.005). Wang et al. 2005 separated
surface BRDF and subsurface transmission
(https://graphics.cs.yale.edu/publications/real-time-rendering-plant-leaves).
The experiment is an artist-calibrated cuticle texture, NOT a calibrated
species or anatomically aligned vein network. The engine's projected
UVs cannot infer leaf-local veins; avoid pretending. Existing tile
extent and leaf geometry color are preserved.

A: very flat cuticle with little pigment variation. B: more microdetail
and bright highlight, but testing found an actual banding bug: a base
period 5 in a bitmask-wrapped noise that explicitly requires powers of
two. C: higher roughness and a TOASTER-only floor, still fails edge
periodicity. D: correct power-of-two base period 4, subtle wax relief and
mottled pigment, medium specular roughness, TOASTER floor .78 so
gloss≤.0484 (below existing highlight/sky-reflection branch). No shader
change to any other material and no additional GPU texture, draw,
vertices, shader texture lookup or simulation. One procedural 512²
layer, same two RGBA arrays and mip count. This reduces gratuitous
surface roughness without replacing actual leaf geometry.

## Verified results

Actual exported texture at base mip, same byte budget 2,097,152:
| Metric | Original | D |
|---|---:|---:|
| Mean linear RGB encoded |.428/.450/.363|.448/.472/.382|
| Mean roughness |.7743|.5835|
| Mean squared tangent XY normal magnitude |.45586|.01340|
| Mean baked cavity AO |.82364|.98217|
| Same-camera native fixture highpass RMS (fixed interior crops, code-value luma, sigma=2 px) |.022262|.006609|

Roughness and brightness are not calibrated measurements; the final mean
modulation is ~5% brighter. Fixture 424,800 control pixels outside
both leaf bounds were identical; highpass RMS ≈70% lower, spatial grain
metric not temporal flicker or objective realism. Actual texture audit
single run generation .0643→.0361s CPU (not universal speedup).
Same 960×540 frozen scene day, canopy, sunset, night and TOASTER had
unchanged triangle/draw/instance counts. D PHOTOREAL 176080/124504
triangles and 36/25 draws, TOASTER 60766 triangles/17 draws. Same-camera
renders show quieter, coherent material and smoother broad reflections;
silhouettes remain low-poly. No anatomical veins added. Native
SwiftShader software, not a real hardware test.

Isolated alternating synchronized five-PNG launches A/D/A/D:
16.829/15.861/14.628/14.629 s wall incl startup, screenshot I/O;
peak child RSS 586548/596800/595480/596800 KiB. No reliable hardware
speedup or regression inference. D avoids foliage's expensive specular
branch in TOASTER by construction, not a measured GPU time saving.

Engine 31 tests passed including texture bounds/periodicity and shaders;
all-targets cargo check passed. Native fixture/game captures are evidence.
Preserve other variants as negative experiments. Need real GPU A/B and
user art selection before promotion to a game release.
