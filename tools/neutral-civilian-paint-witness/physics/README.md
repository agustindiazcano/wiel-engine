# Neutral automotive finish: numerical witnesses

These two independent, offline scientific studies inform a civilian showroom artwork. They are not a calibrated automotive BRDF, GPU benchmark or game integration. Numerical checks concern the models below; the Blender artwork uses its own rough metallic and dielectric-coat material parameters.

## Smooth coating
Assume a smooth, noncoherent dielectric slab over a fully depolarizing Lambertian substrate with reflectance rho. Exterior direction cosine mu maps by Snell to ct=sqrt(mu²+(n−1)(n+1))/n. Fresnel power reflectance F and Beer attenuation q=exp(−tau/ct) give entry S=(1−F)q. Hemispheric internal transport yields escape E, return C (including total internal reflection), and absorption A=1−E−C. Summing successive diffuse returns gives denominator 1−rho*C. Reflected, emitted and absorbed fractions in the code sum to one. Reciprocity is tested separately; the critical-angle integral is verified against independent adaptive quadrature.

For 12 illustrative index/absorption pairs, 65,536 incidence/albedo values each, measured energy closure <=6.67e−16 and comparison with finite explicit bounce sums <=9.16e−14. CPU-stage median speedups 3.13–16.21×, not render speedups.

## Spatial footprint filtering
Equal-radius stationary randomly marked Poisson discs, radius 12.5 µm (illustrative), cover 18% of the plane; independent active mark probability 0.1 is illustrative. This measures **active projected coverage**, not glitter radiance. The covariance at displacement d is exp(−2*rho_active*pi*r²)*expm1(rho_active*overlap(d)); it vanishes beyond diameter. For square footprint side s>=2r, radial integration reduces exact covariance convolution to a polynomial in inverse powers of s. At narrower footprints, use the direct integral instead. Twenty-four seeded periodic samples verify predicted sampling variance; no arbitrary millimetre-size bright dots are warranted at ordinary viewing distance. The held-out broad-footprint benchmark is roughly 278× faster than cached direct two-dimensional quadrature, with maximum relative variance error 7.5e−8. This is not a measured paint appearance or runtime performance claim.

## Reproduce
Python 3, NumPy, SciPy. Run locally:
```
python -m unittest -v test_clearcoat test_flakes
python clearcoat.py coat-metrics.json
python flake_witness.py > flake-metrics.json
```
Timing varies by host.

## Primary references
- Pharr et al., *Physically Based Rendering*, 4th ed., layered scattering: https://pbr-book.org/4ed/Light_Transport_II_Volume_Rendering/Scattering_from_Layered_Materials
- Kneiphof & Klein (2022), https://doi.org/10.1016/j.cag.2022.04.009
- High Performance Graphics (2023), distributed binomial glint rendering, https://doi.org/10.1111/cgf.14866
- Computer Graphics Forum (2025), glint rendering under environment illumination, https://doi.org/10.1111/cgf.70175
- Kirchner & Houweling (2009), metallic flake orientation, https://doi.org/10.1016/j.porgcoat.2008.08.023
- Coating OCT measurements, https://pubmed.ncbi.nlm.nih.gov/29041059/

The modern glint papers motivate footprint-dependent statistics; their algorithms and datasets are not implemented or redistributed here. All numerical fixtures are synthetic and independently parameterized.
- Tachi (2021), physical formation of millimetre-scale topcoat irregularities: https://www.jstage.jst.go.jp/article/shikizai/94/5/94_124/_article/-char/en
- Recent reflected-source waviness measurement: https://doi.org/10.1007/s11998-023-00775-6
