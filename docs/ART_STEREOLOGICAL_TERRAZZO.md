# Isolated stereological decorative terrazzo (2026-12-24 ART)

A neutral material art fixture distinguishes drawing every visible grain
as a complete/central stone chip from cutting a true 3D population.
Primary context: Wicksell, [The Corpuscle Problem (1925)](https://doi.org/10.1093/biomet/17.1-2.84);
[Practical stereological methods for morphometric cytology (1966)](https://pmc.ncbi.nlm.nih.gov/articles/PMC2106982/);
[Microstructure characterization via stereological relations (2015)](https://www.sciencedirect.com/science/article/pii/S1044580315001291).
Different sized 3D grains are sampled with different probabilities; their
intersected profiles do not directly report 3D size. Cavalieri/Delesse
relates average planar area fraction to 3D volume fraction.
Our material is a synthetic volumetric witness, not real crushed-stone
fracture/nucleation or cement chemistry.

Generate deterministic 3D random sequential packing of disjoint spheres
inside unit cube, each enclosing a randomly oriented rectangular chip
with half extents normalized to its radius. No overlap of bounding
spheres guarantees chips do not overlap; no claim optimal packing or
real aggregate particle size distribution. Oriented 8 corners/12 edges:
intersect each edge with selected z plane, remove repeated intersections,
order convex polygon around centroid, exact shoelace area. The rejected
central-section shortcut uses the actual same intersected IDs but cuts
each through its own center, not the common cross-section. This can
invent area and overlap. Material label determined by 3D identity.

- Rust deterministic packing and analytic aligned cuboid tests, unit
  bounds and no sphere overlap, 256 planar sections integrate volume.
- Actual 958 chips, aggregate volume fraction 0.09826457; minimum
  bounding-sphere gap 7.015e-5. At z=.46, exactly 57 intersected IDs.
  True polygon sum .09742414 vs forced central .16880622 (+73.27%),
  median .00083077 vs .00163974, 12 small cuts (<.00015) vs 0.
- Independent NumPy/SciPy geometry reconstructs polygon vertices by
  intersection of rotated 2D halfspaces, max coordinate error1.292e-15.
  Independent generalized Irwin-Hall PDF: z of uniform point within
  rotated box is sum of three independent uniform projected axes with
  widths 2|R_zi|h_i. Convolved density times chip volume equals section
  area; maximum polygon discrepancy1.683e-16.
- 64/256/1024 midpoint-slice averages .09821163/.09826419/.09826438
  vs actual 3D .09826457; last absolute error1.850e-7. Negative:
  single plane area varies significantly (std .02672 over 1024);
  cannot infer exact 3D composition from one chosen face.
- Native compute test same 57 polygons per card and same allocation
  layout (8 vec4/polygon, 14,592B total across both cards). Same two
  grazing key directions, palette, noise, analytic edge shade. Diagnostic
  native mask matches independent pixel-center polygon coverage with
  zero mismatches; central fallback 46 overlapping raster pixels vs
  0 actual section, true raster coverage .0974696 vs shortcut .1686892.
  All 3 images and CSV repeated exactly. The square/triangular grains
  are synthetic angular chips, not judged photoreal or calibrated.
  Edges receive deliberately illustrative bevel shading, not raytraced
  polish. No additional geometry, textures or production renderer change.
- SwiftShader software 3 images .933/.870s incl packing, RSS
  24,240/24,052 KiB; no physical GPU FPS or WASM claim.
- Reproduce: `cargo test --offline --profile iter art_terrazzo --lib`;
  `cargo build --offline --profile iter --example art_terrazzo_section`.
  Run standalone example with prefix: two actual light views, mask
  diagnostic, grain/population and polygon CSV. Proof verify.py
  performs independent stereology, area/overlap and native parity.
