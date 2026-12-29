# Equal-budget geometry study: closed decorative ceramic vessels

Comparison uses exactly 6,608 triangles per candidate, 59 meridian rings and 56
azimuthal samples. All four candidates preserve the original 16 cubic-span
junctions and the same 0.45 mm peak-scale asymmetric perturbation. The reference
is the independent 13,440-triangle dense Blender export, not a true analytic
surface. VTK nearest-triangle search evaluates 30,000 area-weighted samples in
each direction with fixed withheld seeds 691 and 692; sampled distances do not
certify global Hausdorff error.

| allocation | sampled RMS (mm) | directional p95 (mm) |
|---|---:|---:|
| equal parameter divisions per span | 0.4390 | 0.915 / 0.923 |
| arc-length allocated per span | 0.2199 | 0.516 / 0.497 |
| adaptive sample-error (selected) | 0.1382 | 0.275 / 0.275 |
| conservative control-hull priority | 0.1539 | 0.314 / 0.317 |

Equal-budget adaptive improves RMS 37.2% versus the arc-length control even
when the latter is protected at every original span junction. The more
conservative priority allocator uses de Casteljau midpoint subdivision and a
max-heap, taking the interval with the highest upper bound, with deterministic
span/time ordering. For cubic control points b_i, convexity of distance to the
closed chord segment implies d(B(t), chord) <= max_i d(b_i, chord).
With 59 intervals the computed meridian-only upper bound is 0.5813 mm; the
independent 401-point samples per interval measured 0.4075 mm maximum.
The full revolved mesh or its floating-point computations are not certified by
this theoretical inequality. The conservative candidate has worse sampled RMS
than the existing heuristic, so it was not substituted just for novelty.

Four unit tests exercise 1,000 random curves and their subdivisions, degenerate
straight and collapsed spans, exact ring count and invalid inputs. All passed.
No frame-rate claim: mesh reduction alone is not a renderer benchmark.

Sources: Gravesen, Adaptive subdivision and the length and energy of Bézier
curves (1997), University record
https://orbit.dtu.dk/en/publications/adaptive-subdivision-and-the-length-and-energy-of-b%C3%A9zier-curves/ ;
Topologically reliable approximation of composite Bézier curves (1996),
https://www.sciencedirect.com/science/article/pii/0167839695000429 ;
Real-Time Curvature-aware Re-Parametrization and Tessellation of Bézier Surfaces
(VMV 2021), https://doi.org/10.2312/vmv.20211370 ;
Micro-Mesh Construction (SIGGRAPH 2023),
https://research.nvidia.com/publication/2023-08_micro-mesh-construction .
The latter needs hardware-specific micromesh support for its reported speedups,
not present in this CPU Blender experiment; no port or GPU benchmark claimed.
