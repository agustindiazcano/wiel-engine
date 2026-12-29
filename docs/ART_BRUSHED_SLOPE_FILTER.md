# Brushed decorative pendant: slope moment prefilter

Sources: Olano and Baker, [LEAN Mapping (I3D 2010)](https://userpages.cs.umbc.edu/olano/papers/lean/), and Kaplanyan et al., [Filtering Distributions of Normals for Shading Antialiasing (HPG 2016)](https://research.nvidia.com/publication/2016-06_filtering-distributions-normals-shading-antialiasing).

At fixed output resolution, brushing with subpixel grooves may produce
unstable specular brightness. Here the slopes are a deterministic sum of
cosines separately in x and y (an axis-aligned integrable height field).
For width w centered at x, the average of cos(k x + p) over the interval
is cos(k x+p) sinc(kw/2). Product-to-sum gives the exact second moment of
the Fourier sum, including cross terms; subtract the squared mean for
variance. The independent x/y box gives zero cross covariance. Convolving
a **Gaussian** base slope density with a Gaussian of this covariance adds
variances exactly. The actual Fourier slope distribution is not Gaussian,
so replacing it with that moment-matched distribution is an approximation.
It is not exact sinusoidal integration, GGX, or a complete microfacet BRDF.
The experiment omits angle-dependent Fresnel, masking, occlusion and
nonlinear normal-to-slope Jacobians; the normalized probability density
is expressed explicitly per squared slope, with shared artistic
illumination. It addresses only this isolated shading component.

Original decorative analytic convex enamel/silver pendant, same macro
geometry, lighting, colors, camera and resolution. Baseline point samples
micro-slopes; candidate computes exact box moments then broadens the
Gaussian slope density using these moments. The independent supersampled
midpoint reference shades each actual subpixel using unfiltered slopes,
including the macro geometry, for 12×12 samples. A sparse same-ROI
24×24 reference serves as convergence check, not proof of global error.
Temporal light sweep moves a shared half-vector across nine positions.
Measure the central brushed ring interior (away from silhouettes and most
art borders), on raw linear RGB before display mapping: MAE/RMSE against
supersampled reference, and MAE of successive frame differences after
subtracting the **reference** frame difference. This last metric detects
unstable motion error without treating physically moving highlights as
unwanted shimmer. Record timings for each variant and separate analytic
precompute; these are CPU measurements, not game or GPU frame times.

Both variants produce the same number of output pixels. The common
sRGB/Reinhard map is for viewing only; metrics precede this transform.
No production integration, no external resources, no game-side code.

```sh
rustc --edition=2021 --test src/art_slope_filter.rs -O -o /tmp/slope-tests
/tmp/slope-tests
rustc --edition=2021 -O examples/art_brushed_filter.rs -o /tmp/slope
/tmp/slope /tmp/pendant
```
The run writes 27 same-resolution PPM files and a metric CSV; no new
dependencies, assets or output outside the chosen prefix.

Verified 2026-12-24: two native focused tests. Independent midpoint
integration of each of 416 footprint functions using 32,768 samples
gave max mean error 7.03e-11 and max variance error 1.44e-11. In the
actual 416×300 nine-light-position specimen with 12,784 interior ROI
pixels, mean spatial linear-channel error vs the 144-sample reference
was 0.00812334 → 0.00192781 (76.27% reduction); mean temporal-increment
error was 0.01246351 → 0.00338374 (72.85% reduction). Sparse 576-sample
reference convergence maximum 0.00016878. CPU point sampling 0.02549 s,
filtered shading 0.01869 s plus 0.00094 s analytic precompute, reference
7.96968 s across nine frames; these are isolated native CPU timings, not
general rendering speed or real GPU measurements. Enlarged native
comparisons show reduced spurious striping while retaining moving highlight.
No production integrations; the approximate Gaussian closure remains distinct
from actual sinusoidal normal distribution.
