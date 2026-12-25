# Sequential ceramic crackle network — isolated neutral art witness

Primary references: Bohn, Pauchard & Couder (2005), *Hierarchical crack
pattern as formed by successive domain divisions I*, Phys. Rev. E 71,
046214, DOI 10.1103/PhysRevE.71.046214; Goehring (2013), *Evolving fracture
patterns: columnar joints, mud cracks and polygonal terrain*,
DOI 10.1098/rsta.2012.0353. In a first sequential contraction history,
later cracks often meet earlier ones close to perpendicular; repeated
drying/healing can evolve toward more symmetric Y-like junctions.
This is a **geometric illustration**, not a coupled drying/fracture
simulation, and neither layout is universally "better" physically.

A seeded simultaneous nearest-site Voronoi partition is the comparator.
The candidate divides the largest convex domain repeatedly: choose a
long-edge-weighted line normal, orient approximately at right angles
to that edge with bounded stochastic deviation, split inside the
polygon and stop at boundaries. Unique new segment per division.
No existing renderer, shader, material, texture, default scene or game
feature changed. Count bounded to 4–128 domains, sparse depth bake
512² uses a Gaussian crack profile with finite four-sigma support.
Third treatment uses earlier/wider cracks and a boundary-fixed smooth
coordinate warp. For the chosen sine envelope each displacement's
partial derivative row sum is bounded by <0.64, so the continuous
warp is injective (id plus a contraction). Resampling is bilinear;
this is artistic texture deformation, not a stress or propagation solve.
The unwarped segment topology is the numerical test target.

## Reproduction/results

`cargo run --offline --profile iter --example art_crackle -- /tmp/crackle`
creates three maps and two native 960×360 art images with identical ceramic
shading/camera within each view: front and grazing macro. A nearest-site
baseline, B sequential same crack profile, C sequential age modulation +
warp. First heavy tile-like crack width and clipped grazing layout rejected,
retained; final uses finer width, lower relief, subtler darkness and fixed
framing. Still stylized ceramic, not measured/photoreal.

Each partition has 49 domains and area 1.0 within 2.3e-16. Voronoi has 120
deduplicated segments; sequential has 48 full segments (T endpoints not
split in its representation). Total length 11.8904 and 13.2584 units;
no claim that fewer stored segments means lower physical crack length.
Independent NumPy junction reconstruction: Voronoi 72 interior 3-way
vertices, 66.20% of sectors in 100–140°, zero straight >179° sectors.
Sequential 68 interior endpoints, all 68 meet preceding segment interiors
(T junctions with straight parent sector), 83.82% of non-straight sectors
in 70–110°. 512×512 independent warp Jacobian sample min determinant
0.77308, max1.35364; no observed folds, bound above for continuous warp.
Same width maps half-depth coverage 4.04% A, 4.49% B; C width-age/warp
5.44%, so darker coverage isn't a performance benefit nor held equal
in C. The three maps share storage resolution.

Actual native front and grazing captures repeat decoded-pixel exact.
Sparse bake agrees with independent exhaustive distance evaluation on
64² fixture within 1e-7; 60 seed/count combinations checked for area
conservation, deterministic output and absence of interior crossings.
61 tests (57 lib +4 integration), Linux offline all-target check,
git diff --check. Native SwiftShader software process wall 0.153–0.265s
including bake, two copies/PNG writes and setup; three maps including warp
~33.4ms. No physical GPU/FPS/WASM or empirical fracture/material claim.
