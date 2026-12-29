# Equal-area botanical decorative sculpture

A stand-alone mathematical geometry and offline Blender study. No engine runtime or game files are changed.

## Foundations
Vogel (1979), [A better way to construct the sunflower head](https://doi.org/10.1016/0025-5564(79)90080-4), develops a mathematical approximation of the seed pattern. The newer mathematical treatment [Emergence of the Golden Angle in Flower Heads](https://doi.org/10.1080/00029890.2025.2600904) and the experimental [Phyllotactic patterning of gerbera flower heads](https://pmc.ncbi.nlm.nih.gov/articles/PMC8020676/) document that real growth is more complex than constant-angle placement. We use only the geometric approximation for a cast decorative object, not a growth model.

For cap radius R and half angle theta, differential surface area is 2*pi*R dz. Set z/R=1-(1-cos(theta))*(i+0.5)/N; azimuth advances by pi*(3-sqrt(5)). This distributes exactly equal surface-area quantiles and creates spiral organization. A projected radius sqrt(q) instead samples equal area in the image plane and overpopulates the pole relative to the rim. The random comparator uses the same spherical cap area measure and count with independently distributed points.

An exact strict-distance pair query uses spatial hashing with cell size equal to the cutoff, checking the 27 neighboring cells. Any pair within the cutoff must occur in those cells. Brute force is used as independent reference; the hash improves measured CPU time and is not an approximate distance filter.

## Reproduction
```sh
python3 -m unittest -v
python3 phyllotaxis.py
mkdir -p /tmp/seed-review
blender -b --factory-startup --disable-autoexec -t 3 -P render_blender.py -- /tmp/seed-review random
blender -b --factory-startup --disable-autoexec -t 3 -P render_blender.py -- /tmp/seed-review spiral
```

The 900 seed placements link one mesh, with matched per-index scale, object material, camera, studio lighting, renderer, and random seed. In the comparison only placement varies. The 64 mm threshold is a controlled point proximity diagnostic for this 1.5 m-radius illustrative object, not collision detection of tapered meshes. No physical specimen, measured BRDF, botanical growth dynamics, animation, runtime integration, actual GPU throughput or game FPS claim. Geometry memory reduction counts shared vertex storage, not full process memory. All materials and geometry are original procedural assets. No external images or paid services.

## Actual local CPU evidence
900 centers, 64 mm threshold: random 821 pairs (763 affected centers); projected golden angle 1 pair; equal-area golden angle 0 pairs. Equal-area band populations random [203,225,250,222], projected [271,240,210,179], equal-area [225,225,225,225]. Three repetitions: measured exact hash median 5.115 ms vs pair enumeration 219.495 ms for the equal-area pattern (42.9x for this small standalone CPU proximity query, not rendering performance). Four unit tests, including 36 independently seeded/mode/cutoff comparisons and strict cell boundary checks, pass.

Three actual 900 × 840 Cycles CPU stills at 64 samples completed in 61.69, 62.54 and 62.59 s respectively (three concurrent 3-core jobs; not a GPU benchmark). Corrected mesh pole topology after preliminary output. The scene reports 900 linked instances of one 242-vertex, 256-face mesh (217,800 vertices if independently stored; transform and object overhead not included). Actual review shows irregular clumps and holes in the random model, visible spiral arrangements in both angular models, and more even surface area density in the corrected version; noise and stylization remain. Local evidence gate: EVIDENCE_REVIEWED for stylized static comparison, not photographic validation.
