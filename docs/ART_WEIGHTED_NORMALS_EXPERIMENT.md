# Weighted smooth normals for irregular neutral art geometry

Primary sources:
- Nelson Max (1999), *Weights for Computing Vertex Normals from Facet
  Normals*, JGT 4(2), DOI 10.1080/10867651.1999.10487501,
  https://escholarship.org/uc/item/7657d8h3.
- Thürmer and Wüthrich (1998), *Computing Vertex Normals from Polygonal
  Facets*, DOI 10.1080/10867651.1998.10487487.

On a smooth curved surface sampled with irregular triangles, a common
uniform or area-weighted facet average may introduce shading bands.
Four methods are an equal unit face normal, area-weighted face normal,
incident-corner-angle weight, and Max's sin(angle)/(edge lengths) weight.
The latter has per-corner vector contribution (a×b)/(|a|² |b|²).
All normalize the accumulated vector. Max's theoretical spherical property
does not imply all noisy or irregular surfaces favor that weighting.

Independent offline opt-in module mesh/normals.rs, f64 calculations, explicit
finite/range and relative-degenerate validation, reject orphan/cancelled
normals. It does not automatically repair winding, infer smooth groups or
detect hard edges: caller must supply consistently wound triangles and
explicit split vertices where discontinuity is desired. Repack updates
only xyz signed normal bytes, preserving the fourth normal byte, color,
position, indices and caller's data. No extra default storage, shader,
texture, scene or game integration.

## Native witness

`cargo run --offline --profile iter --example art_weighted_normals -- max /tmp/max`
also uniform, area, angle, analytic. Same irregular sphere and ellipsoid,
each 314 vertices and 624 triangles, same camera, geometry, material and
pedestal in all modes. Analytic normals from sphere/ellipsoid gradient are
reference, packed into the same 8-bit engine normal representation.
Native full geometry allocations identical 13,040 + 15,120 bytes and
frame statistics (2520 triangles including passes, 11 draws, 3 instances
on second frame). No geometry saving is claimed; shading accuracy only.
Two views with different light/camera positions, fixed across methods.

| raw angular mean error (deg) | uniform | area | angle | Max |
|---|---:|---:|---:|---:|
| sphere | 2.06784 | 3.96826 | 1.92010 | 0.0000128 |
| ellipsoid | 2.36641 | 4.46101 | 2.14343 | 0.61855 |

Packed sphere Max normals exactly equal analytic packed normals, mean
angular error .17008° due quantization; ellipsoid Max mean .63092°,
analytic packed .17741°. Ellipsoid Max raw P95 1.543°, max2.053°.
Independent NumPy reconstructs fixture topology and compares 8 normal
arrays: component differences <=7.04e-7 (positions exported as finite
string precision). Actual native 960×540 screen left half containing
sphere is pixel-exact Max vs analytic in both views; entire render
display-code MAE area .47254→Max .03618 in front and .79541→.03859
grazing. Versus uniform .24042 and .41389. Sphere smoothness improves
without changing polygon silhouettes, which remain intentionally coarse.
Max and reference repeats exactly. Actual comparison chart includes
amplified absolute display error, not a new synthetic visual.

## Negative robustness test

Independent seeded radial position perturbation (std in illustrative
world units) relative to the original smooth reference, **not** claiming
ideal normals are true surface normals of a rough mesh. With .005
perturbation sphere uniform3.78°, Max5.59°; ellipsoid uniform4.35°, Max6.75°.
With .015 sphere area6.23°, Max12.24°; ellipsoid area6.89°, Max13.94°.
Inverse-edge weighting can amplify noise; keep opt-in, do not auto-promote
or use indiscriminately on photogrammetry/scan meshes. For actual rough
surfaces this means geometry model and intended normals must be chosen
deliberately. Positive and negative results preserved.

65 tests (61 lib+4 integration) passed, Linux offline all-target check and
git diff --check. Native software SwiftShader process wall 1.72–2.05s
per two-view invocation including initialization, no production FPS or
physical GPU/WASM claim. No remote/game changes.
