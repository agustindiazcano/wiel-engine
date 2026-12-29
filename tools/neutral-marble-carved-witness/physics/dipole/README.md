# Independent marble diffusion witness

This is an ideal **radial multiple-scattering profile** for a homogeneous semi-infinite medium. It is not a full bidirectional surface scattering reflectance model, finite sculpted object transport, spatially heterogeneous veined stone, a measurement of the artwork, or applied to the Blender material. Units: mm, mm^-1, mm^-2. The following is a reusable numerical study.

## Formulation
Jensen et al. (SIGGRAPH 2001) report fitted reduced scattering and absorption coefficients for white marble; the RGB bands in their Fig. 5(b) are used as a published example, not parameters for the separately sourced beige stone. Empirical relative refractive index 1.5. Set sigma_t' = sigma_s' + sigma_a, D = 1/(3 sigma_t'), alpha' = sigma_s'/sigma_t', kappa = sqrt(3 sigma_a sigma_t'). With z_r = 1/sigma_t', z_v = z_r + 4 A D, A = (1 + Fdr)/(1 - Fdr); the internal cosine-weighted diffuse Fresnel fraction Fdr is calculated via a smooth external-cosine integral rather than the original fit polynomial. The diffusion reflection per unit surface area is
```
Rd(r)=alpha'/(4*pi) sum(z*(1+kappa*d)*exp(-kappa*d)/d^3)
d = hypot(r,z), z in {z_r,z_v}
```
The radial area integral has a closed-form antiderivative because d[exp(-kappa*d)/d]/dd = -(1+kappa*d)*exp(-kappa*d)/d² and r dr = d dd. For an annulus [a,b], the exact model mass is
```
M[a,b]=alpha'/2 sum(z*(exp(-kappa*d_a)/d_a - exp(-kappa*d_b)/d_b))
```
Use expm1/log1p and a stable difference of distances, including near-zero width and infinite outer radius. Positive-source mixture weights are proportional to exp(-kappa*z). For inverse sampling of each normalized radial component, draw U uniform, solve q+(kappa*z)*expm1(q)=-log(U) where q=log(d/z), then r=z*sqrt(expm1(2*q)); choose a uniform azimuth in a locally planar domain. The sampler accepts survival u>=1e-12, so the extreme unrepresentable tail is excluded. It checks residual explicitly and does not pretend the normalized profile represents all radiative power. Thin geometries or heterogeneous stone need full participating-media transport or an improved method.

## Evidence
Seven unit tests: independent adaptive integration, positive and energy-bounded model profile, partition, near-degenerate annuli, inverse residual, empirical CDF, invalid domains. In 4,096 held-out green-band intervals, compare 128-node cached vectorized Gauss-Legendre reference and closed form; 256-node refinement and 48 randomized materials independently integrated. Max absolute difference <=2.82e-14, held-out material error <=3.11e-15. 1,000,000 sampled radii: inverse survival max error <=2.78e-16, empirical CDF max error 0.000546. Example predicted 90% normalized diffusion power radii 7.44, 5.56, 4.38 mm (R/G/B). Benchmark numbers in metrics.json are isolated CPU annulus computation, not GPU or end-to-end render speed; quadrature grid one operand alone 4 MiB, actual RSS not measured.

## Why this model
Use the simple dipole as an interpretable radial test kernel, not the best current solution for arbitrary translucent stone. Photon beam diffusion integrates distributed sources and single scattering, path-traced random walks remove planar/half-space restrictions, and learned approaches may approximate heterogeneous volumes after training. This CPU-only study validates one reusable exact integration/sampling primitive; the renderer can choose its own model rather than adopting this blindly.

Primary literature:
- Jensen et al., *A Practical Model for Subsurface Light Transport*, 2001: https://www-graphics.stanford.edu/~henrik/papers/bssrdf/ ; Fig. 5(b), 6 https://www.cs.cornell.edu/courses/cs667/2005sp/readings/jensen01.pdf
- Habel et al., *Photon Beam Diffusion*, 2013, https://graphics.pixar.com/library/PhotonBeamDiffusion/paper.pdf
- *Neural SSS*, EGSR 2024, DOI https://doi.org/10.1111/cgf.15158
- *Subsurface Scattering via hybrid ReSTIR path tracing and diffusion*, SIGGRAPH Advances 2025: https://advances.realtimerendering.com/s2025/content/Advances_s2025_Tatarchuk_partI.pdf
- *Filtering After Shading With Stochastic Texture Filtering*, 2024: https://research.nvidia.com/publication/2024-05_filtering-after-shading-stochastic-texture-filtering (context for filtering vs nonlinear shading; not implemented).
Run: `python -m unittest -q test_dipole`; `OPENBLAS_NUM_THREADS=1 python benchmark.py > metrics.json`. Python 3, NumPy, SciPy.
