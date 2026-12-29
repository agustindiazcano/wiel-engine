# Independent neutral ornament geometry QA
Run from the parent study after exporting the native geometry NPZ files:

`OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1 python -B independent-qa/ornament_qa.py results > independent-qa/metrics.json`

Requires NumPy, SciPy Sobol sampler, VTK static cell locator. Exact nearest triangle per sampled point, area-weighted two-way scrambled Sobol samples, primary seed871/32,768 per direction and heldout seed2741/65,536 on each balanced arm. Weld by quantized 1e-9m position key (not all-pairs proximity clustering), checking incidence and winding, two connected components, area, AABB and positive signed volume. Not a self-intersection certificate or exact Hausdorff bound. Normals are interpolated/normalized source corner normals; texture UV error is raw displacement in texels at 2K, which can exhibit large seam-ambiguity outliers; not actual image/BRDF error. The native render and independent visual review are separate. Original sculpture CC0 Tina, Poly Haven (https://polyhaven.com/a/lion_head).
