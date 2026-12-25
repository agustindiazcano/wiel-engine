# Decorative glaze: filtering the distribution of unresolved slopes

An isolated offline Rust experiment; no renderer, scene, gameplay, asset-registration or existing material changes. A normalized Gaussian slope-space density is a **radiance proxy**, not a full Beckmann BRDF: the Jacobian, Fresnel and correlated masking are not evaluated. No real ceramic measurement or GPU frame-time claim is made.

## Research and design (2026-12-24)

* Olano & Baker, LEAN Mapping, I3D 2010: https://userpages.cs.umbc.edu/olano/papers/lean/ — moments in a common tangent space make distribution filtering amenable to level-of-detail averaging.
* Kaplanyan et al., HPG 2016: https://research.nvidia.com/publication/2016-06_filtering-distributions-normals-shading-antialiasing — filtering the slope distribution rather than just the mean normal.
* Pharr et al. 2024: https://research.nvidia.com/publication/2024-05_filtering-after-shading-stochastic-texture-filtering — treating nonlinear shading before texture filtering can improve accuracy.
* Wronski et al. 2025: https://research.nvidia.com/labs/rtr/publication/wronski2025quadcomm/ and Akenine-Möller et al. 2025: https://research.nvidia.com/labs/rtr/publication/akeninemoller2025collaborative/ — stochastic sample reuse / cooperative lane sampling. Not implemented; their hardware requirements and magnification use case are distinct.

For a Gaussian base roughness with variance sigma², the moment approximation uses the estimated slope mean and covariance plus sigma² I. Stable block merges preserve population covariance. Precomputed inverse covariance and determinant remove per-query inversions and allocations. A separate, deliberately simpler two-lobe estimate fits a hard partition along the principal axis, then selects it only when 2× the regularized log-likelihood gain exceeds 6 log(n). This is a BIC-inspired heuristic, not an exact model selection theorem or a full EM fit. Filter selection and fitting run offline. The finite empirical mixture of 256 equally weighted slopes is the numerical reference.

## Run

```sh
cd experiments/art-slope-filter
rustc --edition=2021 --test model.rs -O -o /tmp/slope-test
/tmp/slope-test
rustc --edition=2021 main.rs -O -o /tmp/slope-study
/tmp/slope-study /tmp/slope-output
```

The four rows use synthetic anisotropic Gaussian and bimodal groove slope populations, each with two seed values. The reference uses the same finite populations as the model, not unseen measured material. All image conditions share camera, geometric sphere, base color and two lights. Compare mean-only, single Gaussian covariance, selected single/dual covariance, and all 256 lobes. Each 384×320 PPM has 59,500 sphere pixels. Errors are linear RGB RMSE over the sphere, before display mapping.

| Population | Mean only | Single moments | Selected | Selection |
|---|---:|---:|---:|---|
| Glaze 101 | 0.0623086 | 0.0033061 | 0.0033061 | 1 |
| Glaze 202 | 0.0558790 | 0.0053520 | 0.0053520 | 1 |
| Grooves 303 | 0.1154976 | 0.0444386 | 0.0005332 | 2 |
| Grooves 404 | 0.1140933 | 0.0436355 | 0.0004843 | 2 |

The single covariance loses the two distinct highlight peaks in the bimodal case. The selected fit retains them. The CPU-only density microbenchmark evaluates 65,536 queries, with precomputed lobes including the reference. A single measured run took ~0.3–0.8 ms selected versus ~92–97 ms reference; sub-millisecond timings are noisy and not transferable to real GPUs. Mean-only is cheaper; the improvement is accuracy, not a speedup over that baseline.

Eight unit tests passed (stable merge, known covariance, flat surface, density normalization, anisotropy, split selection, tiny sample fallback, precomputed versus direct density). Two complete invocations produced byte-identical 16 PPM files on this machine. No integration or actual mipmaps, temporal rendering, compressed textures, GPU/WASM measurements or full scene realism were tested. Next step only if useful in a neutral material showcase: validate against actual licensed microscope or macro material data, compare mipmap error over camera movement, then test general art pipelines independently.
