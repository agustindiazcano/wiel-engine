# Isolated rotation-minimizing decorative sweep (2026-12-24 ART)

Compare a Frenet frame and a rotation-minimizing frame on a neutral
open ribbon with three-dimensional curvature and an inflection. The
initial frame, centerline, widths, colors, topology and native scene
are identical; only frame transport differs. An intentionally twisted
ribbon can be attractive, so RMF is opt-in when twist is undesirable.

Primary source: Wang et al., [Computation of Rotation Minimizing
Frames, ACM TOG (2008)](https://doi.org/10.1145/1330511.1330513).
The double-reflection method approximates parallel-transport frame
with fourth-order accuracy under appropriate smoothness assumptions.
Frenet normal derives from projected second derivative and is undefined
where curvature vanishes; it can flip along an inflected spine.

Given unit tangent T and reference normal R at p_i, reflect each about
the plane perpendicular to chord v1=p_(i+1)−p_i:
R_L=R−2v1(v1·R)/(v1·v1), likewise T_L.
Second reflection across plane perpendicular to v2=T_(i+1)−T_L
produces R_(i+1), then project/normalize in next tangent plane and
construct B=T×R. Reject duplicated/degenerate chords, antiparallel
tangents, invalid input. For open smooth curve, continuous reference
solves R'=−(T'·R)T in arbitrary regular parameter. This implementation
uses independent analytic tangent samples; does not infer noisy
tangents, add desired twist, solve closed-loop holonomy, cap the
decorative ribbon ends, or certify global nonintersections.

- Rust straight-line control, reverse-order consistency, orthogonality,
  single flipped Frenet specimen vs continuous RMF, invalid input.
- Independent SciPy DOP853 continuous ODE reference, at 96 samples:
  maximum RMF vector error 1.8775e-6, Frenet max relative to RMF~2
  (not a Frenet computation error: different frame). RMF orthogonality
  1.32e-16, unit residual 4.45e-16. Centerline bit-exact, tangent
  normalization roundoff <1e-14, repeats exact. Independent NumPy
  double reflection parity <2e-13. Refining samples 24/48/96/192:
  max errors .00051568/.000030995/.0000018775/.000000115219,
  consistent fourth-order behavior for this particular curve.
- Residual twist after independent shortest tangent-alignment rotation:
  Frenet max 180°, total absolute664.12°, one normal flip; RMF max
  0.006997°, sum .33443°, zero normal flips. This is a discrete
  residual relative to another tangent-alignment approximation, not
  exact continuous twist error.
- Native same geometry: 768 vertices, 760 tris, actual scene arena
  15,840+9,264B, 9 draws/2 instances/1,544 tris in second frame incl
  passes for both. Two key/camera angles: actual gold underside alternates
  in Frenet, RMF smooth stable front, repeated pixels exact. Stylized
  decorative ribbon, not cloth mechanics/calibrated optical material.
- Negative: frame transport cannot prevent wide-offset folds. Sampled
  maximum curvature 3.326, actual width×curvature bound .654; at width
  .60 value ≈1.996, violating local sufficient condition. No global
  collision guarantee even for narrow width.
- Native SwiftShader software two views: Frenet2.454s RSS225960KiB,
  RMF2.216s/221692KiB and repeat2.475s/236144KiB. No measured speedup
  or physical GPU FPS/WASM claim. No production shader/renderer changes.
- Reproduce: `cargo test --offline --profile iter art_transport --lib`;
  `cargo build --offline --profile iter --example art_transport_ribbon`.
  Binary with mode frenet|transport and output prefix saves two native
  PNGs and frame CSV. Independent verify.py uses SciPy/NumPy/Pillow only
  for proof, no engine dependencies added.
