# Isolated error-bounded Bézier patch tessellation (2026-12-24 ART)

Goal: select geometry resolution from a conservative positional error budget
rather than a uniformly high tessellation density. Neutral floral sculpture
fixture and opt-in CPU module; no production changes.

Primary context:
[Surface algorithms using bounds on derivatives (1986)](https://www.sciencedirect.com/science/article/pii/0167839686900051);
[Parametric-surface adaptive tessellation based on degree reduction
(2002)](https://www.sciencedirect.com/science/article/abs/pii/S0097849302001267);
[Real-Time Curvature-aware Re-Parametrization and Tessellation of Bézier
Surfaces (2021)](https://doi.org/10.2312/vmv.20211370).
Our simple offline stitched quadtree is not their GPU tessellator.

For bicubic S(u,v), derivative control nets of degree 1/3,2/2,3/1
are finite control differences scaled by 6,9,6; by Bernstein convexity,
max control-vector magnitudes bound |Suu|, |Suv|, |Svv|. Use de
Casteljau subdivision to represent the local patch on [0,1]^2. For
any triangle in this rectangle, barycentric interpolation Taylor
remainder from parameter-matched point has weighted coordinate
variances at most 1/4 each, and weighted |du dv| ≤1/4 by Cauchy.
Thus |S−interpolant| ≤(Buu+2Buv+Bvv)/8. Recursively split until the
bound fits tolerance, or reject if max dyadic depth 7 cannot certify.
Collect every leaf corner on shared horizontal and vertical dyadic
edges; simple quads use 2 triangles, an edge with additional points
uses a fan from exact patch midpoint. Each internal edge segment
has incidence 2, outside boundary incidence 1; no T-junction within
this independently tessellated patch. No guarantee across separate
Bézier patches, no geometric topology/self-intersection, screen-space
or normal-angle certification. Analytic normals at sampled vertices.

- Same 0.014 positional tolerance, uniform depth 4 vs adaptive:
  289→213 vertices, 512→366 tris/petal (−28.52%); 256→157 leaves.
  Conservative achieved bounds 0.0057093 vs 0.0138204. A more finely
  sampled reference 0.0015 uses 1089 vertices, 2048 tris/petal.
- Independent NumPy Bernstein evaluation and 496 barycentric locations
  per triangle: 253,952 uniform & 181,536 adaptive, max position error
  0.0045935 / 0.0068294, both below tolerance; reference max .0012302.
  Exact parametric area1, no incorrect edge incidence, coordinate
  parity ≤4.45e−16. Negative: depth-3 uniform 128 tris has measured
  max .0160048, so fails the .014 target despite low mean.
- Same decorative 6-petal sculpture and lighting, fixed native front
  and oblique captures, identical analytic vertex normal field. Actual
  engine allocated total geometry buffers 49,160+47,768→40,040+37,256
  bytes (−20.25%, includes fixed decorative center/backdrop and LODs).
  Actual second-frame stats 11 draws/3 instances unchanged; tris incl
  passes 8504→6752 (−20.6%). Dense reference same scene.
- Color-threshold flower footprint vs dense reference IoU uniform
  99.57/99.60%, adaptive 99.18/99.20%; mask-union mean code difference
  adaptive .995/1.151 vs uniform .562/.610. Adaptive repeats exactly.
  Visual modest fidelity loss, similar appearance at lower capacity,
  not a photoreal bloom. Early floating specimen with problematic center
  and overlapping petals retained as rejected visual.
- SwiftShader software process two captures: uniform 2.310s /247800 KiB,
  adaptive2.389s/236252 KiB; repeat adaptive2.271s/236240 KiB. No measured
  speedup, physical GPU FPS or WASM claim. No new dependencies.

Reproduce offline: `cargo test --offline --profile iter art_patch --lib`;
`cargo build --offline --profile iter --example art_bounded_petal`.
Run example with uniform|adaptive|reference and prefix; saves actual
native PNGs two views and vertex/index CSV. Evidence verify.py
independently checks topology, geometry error and real rendered metrics.
