# Fixed-domain leaf venation: attraction-grown graph vs uniform template

Source: Runions, Fuhrer, Lane, Federl, Rolland-Lagan and Prusinkiewicz,
[Modeling and visualization of leaf venation patterns (SIGGRAPH 2005)](https://algorithmicbotany.org/papers/venation.sig2005.html).
The primary paper combines growth toward hormone sources, source placement
as affected by proximity, and growth of the leaf domain, and includes open
and closed vein graphs. This is a narrower **fixed-domain open-tree**
geometric experiment. It is not a model of auxin concentration, molecular
transport, measured tissue or actual species growth.

Both variants start with the identical smooth leaf outline, midrib and
regular curved pinnate primary scaffold. The uniform baseline places
secondary and tertiary branches by evenly spaced parent parameters and
predetermined offsets, independent of sampled attractors. The candidate
samples deterministic area-distributed sources with minimum spacing
(rejection), removes sources within a kill distance of existing nodes,
assigns each remaining source to its nearest node within an influence
radius, and grows each assigned node one fixed step along the normalized
sum of source directions. It rejects nodes outside the leaf domain,
near duplicates and strict centerline crossings (not a robust geometric
intersection certificate for collinear/contact cases). No source
insertion or domain expansion, no loops or topology rewiring. Truncate
both graph prefixes to their smaller total centerline length, adjusting
the last edge as needed. Parent indices precede children: rooted tree
connected by construction, edges=nodes−1. Segment lengths can differ
for the truncated edge; report actual edge counts as a geometry cost
witness rather than asserting identical triangle count. Radii use the
same normalized descendant-tip weighting rule, a visual heuristic
rather than a vascular mechanics law. The held-out evaluation points
are independent uniform area samples, not the training attractors.
Report sampled nearest-centerline mean, 95th percentile, fraction within
0.035 normalized length, and proximity to attraction samples within
0.03 (not the actual node-based removal record). Tips and bifurcations
are graph structure measurements, not biology validation.

Rendering: original synthetic curved lamina, shared procedural
chlorophyll-inspired translucent material and same camera/light rig,
actual exported graph centerlines and same radius rule. Color and
surface texture are illustrative rather than calibrated leaf
spectrophotometry. Native tube mesh uses seven sides per segment; no
continuous vein junction solver. Fixed composition and area lighting,
no per-image adjustments. Neither high detail nor a valid geometry
tree certifies a biological leaf. No external inputs or engine wiring.

```sh
rustc --edition=2021 --test src/art_leaf_growth.rs -O -o /tmp/leaf-tests
/tmp/leaf-tests
rustc --edition=2021 -O examples/art_leaf_growth.rs -o /tmp/leaf
/tmp/leaf /tmp/leaf-study
blender -b -t 2 --python examples/art_leaf_growth_render.py -- /tmp/leaf-study
```
All artifacts write to the supplied prefix, not the engine. The study
is deliberately standalone.

Verified 2026-12-24: two focused native Rust tests passed. Both networks
matched total centerline length 13.360901 normalized units (independent
exported-coordinate difference 4.11e-9). Uniform 682 nodes/681 segments
vs attracted 652/651, tips 76→154. Held-out 4,096 independent area samples:
mean nearest-centerline distance .026754→.019893 (25.65% lower), p95
.074589→.042723 (42.72% lower), coverage within .035: 71.70%→85.38%.
Attractor segment proximity within .03: 63.42%→97.63%. Independent
NumPy calculation matched measures within 1e-9; parent indices and
analytic outline membership verified. Native CPU total 0.123s, 2.19ms
uniform metric pass and 5.20ms attracted metric pass (not GPU benchmark).
Synthetic Curved leaf renders share light, camera and material, no
biological growth or measured tissue claim.
