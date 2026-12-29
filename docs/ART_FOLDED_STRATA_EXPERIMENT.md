# Isolated passive folded mineral strata (2026-12-24 ART)

Goal: preserve continuous material layers and their area while producing
decorative mineral cross-sections instead of introducing local inversions with
simultaneous unstructured warp. Context: [Llorens et al., Single layer folding
in simple shear (2013)](https://www.sciencedirect.com/science/article/pii/S0191814112001009)
studies finite-strain folding and rheology; [Mathematical model for folding of
layering near rigid objects in shear deformation (1989)](https://doi.org/10.1016/0191-8141(89)90065-5)
shows passive markers can be deformed by prescribed flow. This is an
illustrative kinematic map, not those finite-element/Stokes calculations,
mineral chemistry, calibrated optical data, crack growth or realistic
geological stress/strain evolution.

In a periodic plane of period 2π, take X=x+u(y), Y=y+v(X), with
u(t)=A[sin(kt+φ)+0.18sin(2(kt+φ)+0.7)], k positive integer. Each
shear has determinant 1, and their composition is exactly invertible:
y=Y−v(X), x=X−u(y). Two pairs with independent phases generate deterministic
variants; reverse pair order to invert. The deliberate rejected warp subtracts
both offsets simultaneously, giving det=1−u'(Y)v'(X) per pair, which can
become negative. Composed sequential shears preserve orientation and area;
this does not constrain local singular values or ensure constant layer normal
thickness, and it is not a 3D geology simulation.

- Tests: three deterministic seeds, 12,288 sample points, round trip,
  central difference determinant, periodic geometry and fail-invalid inputs.
- Independent NumPy coordinates/determinants agree exactly at all 2,048 Rust
  CSV samples; inverse map det max error 1.70e-8 vs independent central finite
  differences. Simultaneous negative area fraction 13.56% / 13.50% across
  two 1024² grids; det ranges −3.58 to 5.53 and −3.36 to 5.08.
- Five synthetic marker-material bin fractions over the whole periodic chart
  (not cropped swatch): total variation from unwarped area distribution
  .016345→.00033474 (97.95% reduction), .021680→.00028610 (98.68%).
  The small remaining sampled discrepancy is raster quadrature, since
  determinant 1 exactly in the continuum. Both maps can look attractive;
  physical improvement is topology/area rather than subjective preference.
- Native software Vulkan: 2 variants × 3 cards, same orthographic frame,
  pigment and studio reflection. Material-space multi-scale grain advects
  with geometry. No extra textures/dependencies; four subpixel shader taps.
  2 diagnostic images, periodic coordinates+det encoded in RGB, maximum 1
  8-bit code vs independent reference; 4 images repeated exactly, exterior
  backgrounds and unwarped seed comparison exact. Not photographic rock,
  no measured geological mineral spectrum. Fine grain is not claimed to
  be a seamless wrapped tile. No production renderer/game changes.
- Negative: sampled inverse stretch reaches 7.83× / 13.0×; strong compression
  still aliases. Independent scalar seam footprint quadrature (24×24
  reference, not full image/perceptual error): four taps MAE .002242/.002377,
  max .2609/.1777; 64 taps MAE .0000869/.0000881, max .00409/.00272.
  A real renderer needs adaptive derivative-aware antialias before close
  or distant production use; fixed heavy sampling is not default.
- Software SwiftShader native process 0.326/0.340 s for four images,
  RSS 23,144/23,088 KiB. No physical GPU FPS or WASM claim.

Reproduce: `cargo test --offline --profile iter art_strata --lib`;
`cargo build --offline --profile iter --example art_folded_strata`.
Run native binary with output prefix. Evidence verify.py independently checks
coordinate/Jacobian and material conservation plus diagnostics, antialias.py
quantifies narrow-band sample alias error; proof ZIP includes source CSVs,
all repeated captures and scripts.
