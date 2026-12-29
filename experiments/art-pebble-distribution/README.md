# Variable-radius decorative stone placement

Source-only independent art experiment for a shallow inlaid stone tray.
No runtime or game integration; no changes to existing engine systems.
All geometry and colors procedural, with no copied images or private data.

## Method

A stone is contained in an authored conservative horizontal disk of radius
r. For two circles at centers p and q, require
|p-q|² >= (r_p+r_q+gap)². Their positions are drawn uniformly within
radius-inset rectangular bounds. This bounded dart-throwing variant places
a fixed ordered list of radii; on finite proposal-budget exhaustion it
fails without silently changing radii, deleting stones or relaxing gap.

To accelerate the exact same sequence, use cell width 2 max(r)+gap.
If two centers are closer than their exclusion distance, their cells
differ by at most one in either coordinate, so a search of the 3x3
neighborhood cannot miss a forbidden pair. Compare against all previously
accepted centers using the same predicate and candidate PRNG. This is a
uniform-proposal variant, not Bridson's active-list algorithm, a maximal
packing, or a claimed blue-noise spectrum. Worst-case complexity is not
linear under extreme density, clustered constraints or many failed darts.

Primary: [Bridson, SIGGRAPH 2007](https://www.cs.ubc.ca/~rbridson/docs/bridson-siggraph07-poissondisk.pdf).
Recent direction: [Single pass Poisson disk sampling via circle packing
(2026)](https://www.sciencedirect.com/science/article/abs/pii/S0097849326000191);
its maximal-coverage construction is different and not implemented here.

## Controlled comparison

96 unequal-radius pebbles, 1.18 × .82 m tray, 6 mm minimum bounding-disk
gap. Comparison IID proposals without overlap constraints versus accepted
minimum-separation layout. Same count, radii in same order, same individual
procedural stone mesh, material, rotation, illumination, camera and seed;
only positions change. In the render each XY vertex is inside its
assigned disk; the gap is therefore a conservative guarantee against
horizontal interpenetration, not a physical granular simulation.

IID has 69 overlapping **bounding-disk pairs**, not necessarily 69
actual mesh intersections. The packed layout has zero such pairs,
minimum disk clearance 6.671 mm. Nearest-center distance coefficient
of variation 0.588→0.108; 95th percentile uncovered distance to a disk
edge 56.84→33.58 mm (41% lower). Both use 96 stones; no extra geometry.
Initial dense 115-stone attempt exceeded finite dart budget and was
rejected; final scene uses 96 stones explicitly, same in both cases.

At 1,250 held-out disks, seven paired CPU runs of the same candidate
sequence, 6,716 proposals and identical accepted positions:
2,802,390 vs 18,967 exact distance predicates, median wall time
0.56983→0.01683 s (33.87× for placement only). No claim of whole scene
rendering or real GPU FPS. Four independent tests cover 12 seeds,
variable radii, exact baseline equality, boundary/clearance, fail-closed
invalid and exhausted inputs, and sparse efficiency.

## Reproduce
```sh
python -m unittest -v
python experiment.py
blender -b --factory-startup --disable-autoexec -t 3 -P render.py -- /tmp/wiel-pebble-distribution-proof iid 1000 750 96
blender -b --factory-startup --disable-autoexec -t 3 -P render.py -- /tmp/wiel-pebble-distribution-proof packed 1000 750 96
```
Python standard library for packing, NumPy for evidence, optional Pillow
and Blender for visual witness. No calibrated material/photo or target
GPU benchmark. Initial high-exposure render rejected; both final images
use same revised lighting/exposure and stone geometry.

Actual matched final native renders: 1000×750, 96 samples in Blender
Cycles CPU; each layout 96 stones × 1,224 triangles = 117,504 stone
triangles, plus identical tray. Direct inspection showed clustered,
visually intersecting pieces in the random arrangement and distributed
pieces with grout gaps in the constrained layout. The decorative stone
material is illustrative, not a calibrated photograph. Visual evidence
gate EVIDENCE_REVIEWED for stylized static art only.
