# Decorative double-bubble geometry

Standalone neutral asset study. No renderer/game APIs, production content, or external assets. No costs. The geometry is the equilibrium of two prescribed gas volumes with equal film tension, zero gravity, no coalescence dynamics, drainage, evaporation, or thickness-dependent mechanics. It is not a water/foam solver.

## Primary foundations and reference
- Hutchings, Morgan, Ritoré and Ros, *Proof of the Double Bubble Conjecture*, Annals of Mathematics 155 (2002), [DOI 10.2307/3062123](https://doi.org/10.2307/3062123): three spherical caps with one common circle, 120° junction and minimal area at fixed volumes.
- [MIT soap films demonstration](https://web.mit.edu/nnf/education/wettability/bubbles.html), observed equal/unequal radius photographs (not reproduced) and the Young–Laplace pressure relation Δp=4γ/R for a soap film with two interfaces. The photos are on a plate, not the exact freely suspended geometry; only the curved common wall, transparent film and softbox reflections inform our synthetic exhibit.

## Construction

Set the common seam to x=0, radius a. In the axial/radial plane, three unit tangents into the caps are `(-√3/2, 1/2), (√3/2, 1/2), (0,-1)` rotated by δ. They retain exact pairwise dot product -1/2. For each tangent `(tx,tr)`, choose cap direction `sign(tx)`, height `h=a|tx|/(1-tr)`, sphere radius `R=(a²+h²)/(2h)`, polar extent `θ=2 atan(h/a)`. The central cap degenerates to a disk when δ=0; equations handle that exactly. Radius is infinite for the disk. Cap area `π(a²+h²)`, volume `πh(3a²+h²)/6`. Left chamber volume is left cap plus signed central cap; right chamber subtracts it. Solve δ by monotone bisection for a requested ratio in [0.001,1000], then scale a by cube root of target volume. The pressure jump residual `1/R_left - 1/R_right - sign_middle/R_middle` must be zero. Interface curves toward the larger chamber. Normal/coordinate arithmetic avoids cancellation near a planar middle. No numerical optimization or arbitrary overlap of spheres.

Generate separate smooth cap meshes with the same exact azimuth ring positions at their junction (duplicated seam vertices across the three logical surfaces are intentional, preserving the normal discontinuity and avoiding invalid manifold assumptions). Pole is a single vertex. Analytic normals and consistent outward cap orientation; no shader or runtime changes. Fixed dense reference tessellation 192 azimuth segments × 128 meridional bands per cap. Adaptive sampling splits a 0.5 pixel world error budget at orthographic 900px/4.2 units between meridian and azimuth. For a chord in a circle radius R, sagitta is `2 R sin²(Δθ/4)`; choose a common azimuth count from the largest radial extent and independent meridian counts. This is a sampling rule, not a proof for arbitrary triangulation or camera. Independently verify actual triangles by computing the closest point of each planar triangle to its sphere center, converting radial error to orthographic pixels, checking winding and measuring signed tetrahedral volume. Explicit flat disk fan requires no sphere tolerance.

## Reproduce

```
rustc --edition=2021 -O --test model.rs -o /tmp/bubble-tests && /tmp/bubble-tests
rustc --edition=2021 -O main.rs -o /tmp/bubble-export
/tmp/bubble-export /tmp/bubble
python audit.py /tmp/bubble
for mode in fine compact separate; do
  blender -b --factory-startup -t 4 --python render.py -- --input /tmp/bubble --out /tmp/bubble/$mode.png --mode $mode --size 900 --samples 96
done
```

The Rust generator needs only stdlib; optional QA needs NumPy and Blender. Separate control is two disconnected spherical films with exact same prescribed chamber volumes, not intersecting or arbitrary spheres. All comparisons use the same camera and light setup. Cycles CPU thin-film material, unmeasured authored smooth vertical/noise thickness in nm, n=1.333, transparent base IOR 1.001 (approximate thin-interface transmission), analytic normals, neutral studio radiance card. No bubble-wall thickness simulation, physical calibrated photometry, global polarized transport or full thin-film spectral path integration claim. No game runtime speed claim.

## Numeric results

Chamber volumes 1 and 4 cubic units, area-minimizing configuration 16.2373866 vs separated spheres 17.0218714 square units (4.6087% less film surface area). Same analytic volume ratio; 120° triple junction, pressure residual −5.55e−17 inverse units. Rust 5 tests incl 9 volume ratios, exact equal flat disk, tangents, seam and normals, invalid inputs. The compact study uses 68 azimuth segments, 16/25/5 meridian counts; actual 6,052 triangles vs 146,880 (95.8796% fewer). Independent triangle radial error maximum 0.478912 pixel at stated orthographic scale, fine .038382px; measured chamber volumes compact .994884 and 3.986792 vs fine .999778 and 3.998960 (compact max chamber error 0.512%; not exact on polygonal mesh). Total mesh area compact16.206632 vs fine16.235359. Every face winding outward relative to its own carrier sphere; vertex sphere distance errors <9e−13. The raw OBJ files retain 12 digits. Single observed native geometry+OBJ output wall .0694→.00237s; disk serialization dominates that tiny benchmark, not frame time.

## Matched visual witness

Actual 900×648 Cycles CPU renders at 96 samples: dense reference 28.07s, compact 26.98s, separate spheres 29.82s (single samples, Blender render wall including saving, no runtime speed claim). Raw EXR and PNG preserved. Two earlier raw pilots were too dark/noisy; the selected neutral luminance card and controlled softboxes give more visible edges and an internal curved seam. The local pinned OIDN CPU CLI 2.5.1 was used on scene-linear RGB without guides, identically for all three images, then AgX conversion via `convert.py`. Example: `blender -b --factory-startup --python convert.py -- /tmp/bubble/fine.exr pfm`, `oidnDenoise -d cpu --hdr /tmp/bubble/fine.pfm --threads 2 --maxmem 512 -q high -o /tmp/bubble/fine-filtered.pfm`, `blender -b --factory-startup --python convert.py -- /tmp/bubble/fine-filtered.pfm png`. The optional filter is not included, installed, or required for mesh generation. First conversion attempt wrote an all-black image due to setting color space after pixels; corrected ordering and inspected the actual final renders. No image synthesis by an external service.

Fixed ROI [190:755,110:550], compact vs dense after same filter: MAE 0.621 display code /255, p95 2, max129 (localized reflection discontinuity). Whole-image MAE 0.265, p95 1. This is a visual similarity witness for geometry reduction, not a proof of actual optics or quality score. Reflections and silhouette inspected, slight localized highlights differ; OIDN may smooth very fine rainbow seams. Selected comparison is scientific illustration of the equilibrium geometry, not a photo match. Raw renders remain available to separate filter impact from geometry. No engine integration or GPU timings.
