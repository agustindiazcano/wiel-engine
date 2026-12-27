# Adaptive parameter-space chord bounds for a fluted decorative profile

Neutral standalone geometry, meters/radians; not game runtime. A positive, shape-preserving cubic radial meridian R(z) and nonoverlapping rise/fall smoothstep bands A(z) describe a carved radius r(z,theta) = R(z) - A(z) F(theta), F = ((1+cos(n theta))/2)^p, 1 <= p <= 5. Equal angular ring connectivity closes the surface, with planar cap fans. This is not arbitrary parametric-surface remeshing.

For each physical-axis interval, linear chord error <= max ||X''|| Δ²/8. Cubic R'' is affine on each knot interval; smoothstep band's second derivative is affine on ramps and zero on plateau. Near-coincident breakpoints are removed from mesh samples but retained in derivative partitions. Angular derivatives are bounded exactly on each half-period interval using extrema of F' and F''. Set t=(1+cos(nθ))/2. Then |F'|=pn t^(p−1/2) sqrt(1−t), F''=pn² t^(p−1)[p−1/2−pt]. The surface angular second derivative has radial term r''−r and tangential 2r', bounded using maximum positive radius and active band amplitudes.

Bilinear approximation error is at most E_z+E_theta; triangulating each cell along a diagonal adds ||B||/4 with B the mixed difference of its four corner vectors. Therefore E_z+E_theta+||B||/4 is a parameter-wise positional bound for the piecewise-planar approximation. Float32 vertex narrowing and actual renderer shading remain separate. No unrestricted nearest-surface Hausdorff claim or all-pairs intersection test. Positivity and ordered common rings enforce connected topology; exact directed edges and Euler characteristic checked independently.

Selected 0.3 mm tolerance: dense 108,672 → 72,576 triangles (−33.22%), 54,338→36,290 vertices, certificate 0.25704mm, measured maximum 0.15067mm over 2,923,776 samples (dense uniform sampled max 0.22204mm). Volume −0.00854% vs dense mesh. Independent random 1,155,072 parameter samples max .147185mm, RMS .030683mm; exact analytic solid volume 0.007854255900781574 m³, candidate relative −0.03219% to analytic volume. Float32 narrowing maximum ~15.6nm. Closed connected mesh with Euler2 and no duplicate vertices/faces; nondegenerate triangle minimum 8.04e−7 m². More aggressive 0.5mm candidate reduces 47%, .75mm candidate 78%; not selected for close visual comparison. Tight 0.15mm bound costs more triangles than dense; no universal speed claim. Five tests include three distinct held-out profiles, overlapping bands, varied flute power/count, duplicate-break case. Actual native visual comparison is a separate check.

## Research context
- Unterguggenberger et al., 2026, *Real-Time Rendering Methods with Adaptive Levels of Detail for Fast Rendering of Parametric Objects on Modern GPUs*, https://www.cg.tuwien.ac.at/research/publications/2026/UNTERGUGGENBERGER-2026-ALOD/ (screen-space GPU patches; not implemented).
- 2021 curvature-aware reparameterization of Bézier surfaces https://vmv2021.inf.tu-dresden.de/paper-real-time-curvature-aware-re-parametrization-and-tessellation-of-bezier-surfaces/
- 2002 second derivative-bound methods and watertight error-bounded networks https://www.sciencedirect.com/science/article/abs/pii/S0097849302001267.
- 2026 EBOAT subdivision-surface error control https://doi.org/10.1111/cgf.70346 (different surface class; not implemented).

Python 3, NumPy. Reproduce tests and benchmark:
```
OPENBLAS_NUM_THREADS=1 python -m unittest -q test_adaptive_profile
OPENBLAS_NUM_THREADS=1 python benchmark.py > metrics.json
python export_grid.py grid-300um.npz --tolerance-um 300
```

### Actual native verification
Re-exported native Blender float32 vertices exactly match generated candidate positions; Blender triangulates quads, so actual face order and diagonals may differ from pure Python construction, but mixed-corner bound applies to either diagonal. Native mesh has all 72,576 distinct faces, all edges shared twice with opposite directions, volume .007851727931560108 m³, 15.58 nm maximum coordinate narrowing. Actual 800×1000 96 spp images with identical solid texture map and frozen mapping center, studio/camera/seed: overview decoded RGB RMSE .801 codes and macro1.265 codes; filtered warm foreground ROI RMSE .819/.902, approximate warm-color mask IoU .9959/.9975 (not exact silhouette). Render seconds 79.55 dense vs78.79 adaptive overview, 124.71 vs125.74 macro, single observations with concurrent work; no speedup claim. Overview visually equivalent within tested views; independent macro review flagged a new narrow recessed-band highlight, hence the automatic-normal close-up is not accepted as equivalent. See analytic-normal correction below. Original numeric sample count and certificate remain separate.

Reproduce after dense solid overview pilot and final overview/macro in main study directory:
```
python export_grid.py grid-300um.npz --tolerance-um 300
cd ..
mkdir -p adaptive-results
for v in overview macro; do
  blender -b -t 2 --factory-startup --disable-autoexec --python-exit-code 25 --python pedestal.py -- solid "$v" --final --mesh-grid geometry/grid-300um.npz --reference-report solid-overview-pilot.json --output adaptive-results
done
python geometry/native_audit.py adaptive-results/adaptive-geometry.npz
python geometry/compare_native.py . adaptive-results adaptive-results
```

### Analytic normal correction
Smooth automatically averaged vertex normals showed an unwanted density-dependent highlight in one close-up. For the same X(z,θ), compute exact differential outward normal proportional to X_θ × X_z = r e_r - r_θ e_θ - r r_z e_z; use custom loop normals on side faces and independent ±Z normals on planar caps. This applies to both dense and adaptive, so the comparison changes only geometry density under the same corrected normal model; it does not reproduce the old smooth-normal appearance exactly. An extra finite-difference test on 5,000 held-out locations passed. Actual Blender custom corner normals independently audited: dense max deviation .02806°, p99 .01240°; adaptive max .02337°, p99 .00460°. Exact native geometry hashes unchanged. Actual 800×1000 96spp matched analytic pair: raw RGB code RMSE .574 overview /1.006 macro; filtered warm ROI RMSE .383/.545 (previous automatic-average .819/.902), ROI exact pixels 68.82%/65.33%, approximate color mask IoU .99758/.99871. These are diagnostics, not beauty or exact silhouette and not identical images. The thin reflected band now appears in both density variants, removing the density-dependent discrepancy; old baseline reflection is not asserted identical. Actual render seconds 80.34/79.88 overview, 122.03/121.32 macro, single observations, no demonstrated render or runtime speedup.

Reproduce corrected normals using the same stationary geometry grids and source:
```
mkdir -p analytic-results
for v in overview macro; do
  blender -b -t 2 --factory-startup --disable-autoexec --python-exit-code 25 --python pedestal.py -- solid "$v" --final --analytic-normals --output analytic-results
  blender -b -t 2 --factory-startup --disable-autoexec --python-exit-code 25 --python pedestal.py -- solid "$v" --final --analytic-normals --mesh-grid geometry/grid-300um.npz --reference-report solid-overview-pilot.json --output analytic-results
done
python geometry/compare_native.py analytic-results analytic-results analytic-results analytic-
blender -b -t 2 --factory-startup --disable-autoexec --python-exit-code 25 --python pedestal.py -- solid overview --analytic-normals --normal-audit --output analytic-results
blender -b -t 2 --factory-startup --disable-autoexec --python-exit-code 25 --python pedestal.py -- solid overview --analytic-normals --normal-audit --mesh-grid geometry/grid-300um.npz --reference-report solid-overview-pilot.json --output analytic-results
```
