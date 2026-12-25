# Isolated linearized coating leveling (2026-12-24 ART)

A neutral decorative glaze tile tests the distinction between applying a
uniform thickness to a shallow patterned surface and letting a liquid
coating redistribute under gravity and capillarity. This is not a ceramic
firing model, chemical reaction, calibrated glaze, or production material.

Primary sources: McGraw et al.,
[Self-Similarity and Energy Dissipation in Stepped Polymer Films (2012)](https://doi.org/10.1103/PhysRevLett.109.128303);
Salez et al., [Capillary-driven flow induced by a stepped perturbation atop a
viscous film](https://arxiv.org/abs/1210.5905), and
[Numerical solutions of thin-film equations for polymer flows](https://doi.org/10.1140/epje/i2012-12114-x).
These studies address thin viscous films and experimental leveling; the
decorative tile below is our separate simplified model.

Assume shallow periodic stationary substrate b(x,y), Newtonian coating
height h, free surface s=b+h, no slip, constant gravity and surface
tension, small perturbation relative to mean H. Lubrication flux
J=−(h³/3μ)∇(ρgs−γΔs); linearize mobility at H³/3μ. Then
∂t s=Dg Δs−Dc Δ²s, where Dg=ρgH³/(3μ), Dc=γH³/(3μ). For each nonzero
integer Fourier wavevector k, amplitude of s is multiplied by
exp[−(Dg|k|²+Dc|k|⁴)t]. Zero mode preserved. For initialized uniform
coating h=H, s=b+H, so evolving surface is smoother, while h=s−b
varies, pooling in substrate depressions. We use finite analytic modes on
[0,2π]²; parameters are dimensionless illustrative art units. Guard
rejects amplitude sum >H/4 and slope bound >.25; it is not an exact
validity guarantee for nonlinear mobility.

- Native controls at t=0 uniform, t=.4 gravity alone, t=.4 gravity
  plus capillarity, same substrate, coating mean H=.12, same painted motif,
  same illustrative optical attenuation and light. Surface gradient is
  visually exaggerated 10× for a macro-relief shading diagnostic (not
  changing physical model / computed thickness). Not photographic glaze.
- Across 192² fields, mean thickness .12 each. Free surface RMS
  .005940749→.004750860 gravity→.004159716 gravity+capillary
  (−20.03%, −29.98% respectively). Final thickness range
  .1111513–.1286890; thickness is not uniform even as surface levels.
- Independent NumPy FFT from Fourier-sampled substrate: serialized
  h and s maximum deviations ≤7.451e−9. Independent semidiscrete
  central-difference spectral eigenvalue refinement 64²→128²→256²
  RMS 6.244e−6→1.554e−6→3.881e−7, approximately second-order.
- Native diagnostics agree within 1 display code vs independent
  bilinear transfer; three images exactly repeated, field bytes exact
  and both exterior backgrounds unchanged. With capillarity vs
  gravity colors shift 2.29 /2.05 mean codes depending key light.
  Initial visually bland swatch retained as negative art trial.
- Negative physical check: although shallow model is guarded, using
  the final h to compute nonlinear mobility h³/H³ ranges .795–1.233.
  Thus constant mobility differs up to ~23% and full nonlinear film
  dynamics remain unverified. Numerical solution of linear equation
  does not establish real glaze flow or thickness after firing.
- Native SwiftShader software process 3 images .162/.176 s, RSS
  26,752/26,860 KiB, no hardware GPU FPS/WASM claim. No added
  dependencies, no default renderer/asset or remote changes.

Reproduction: `cargo test --offline --profile iter art_glaze --lib`;
`cargo build --offline --profile iter --example art_capillary_glaze`.
Native example with prefix saves three PNGs plus CSV/field
(3×192×192×4 float32: thickness, gradient x/y, free surface).
Proof verify.py independently verifies spectral/FD and rendered diagnostic
checks and produces comparison chart with thickness maps.
