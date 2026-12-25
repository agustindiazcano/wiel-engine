# Isolated pinned-drop pigment transport (2026-12-24 ART)

A reusable opt-in analytic radial transport profile for neutral decorative
ink/paint deposits. Primary source: Deegan et al.,
[Capillary flow as the cause of ring stains from dried liquid drops, Nature
389 (1997)](https://doi.org/10.1038/39827).
Recent context: [Making a deposit: the role of substrate adsorption in
coffee-ring formation in sessile evaporating droplets, JFM](https://www.cambridge.org/core/journals/journal-of-fluid-mechanics/article/making-a-deposit-the-role-of-substrate-adsorption-in-coffeering-formation-in-sessile-evaporating-droplets/9BBB65C0CC09DABDC56A62C8B6036EE9)
shows adsorption and diffusion can matter. Neither is solved here; we
deliberately isolate pinned, thin, dilute, zero-diffusion radial advection.

Use dimensionless R=1, initial height h0=1, normalized dry time t<1:
h(r,t)=(1-t)(1-r²). Diffusion-limited evaporation J(r)=1/[4 sqrt(1-r²)]
has total evaporation π/2, exactly balancing integrated cap height change.
Integrating cylindrical mass continuity,
q(r)=h u=(sqrt(a)-a²)/(4r), a=1-r².
Let b=a^(3/2). Then db/dt=−3(1−b)/[4(1−t)] and
b(t)=1−(1−b0)(1−t)^(-3/4). First arrival b=0 means absorbing pinned
contact line. Inverse b0=1−(1−b)(1−t)^(3/4). Initial dilute tracer
mass inside radius r is 1−(1−r²)²=1−b^(4/3); hence captured fraction
[1−(1−t)^(3/4)]^(4/3). No flow comparator retains initial radial
mass distribution, same total material. This is a kinematic capillary idealization, not a coupled droplet/chemistry solver.

Exact annular mobile mass from inverse CDF differences. The captured
contact-line delta is regularized for art as a finite inner-annulus linear
density, integrated exactly over numerical cells and normalized by radius
area. Width .055 is illustrative, not derived by solving diffusion,
adsorption, gelation, moving contact line or grain physics. Surface paper
grain and Beer–Lambert attenuation in the native example are artistic,
not calibrated optical constants; visible rendered RGB not a mass measure.

- Checks across six times, three discretizations, flow/no-flow, round-trip
  trajectory/CDF: total pigment 1 to <2e−13.
- Independent RK4 512 and 1024 time-steps using 32,768 equal-mass
  Lagrangian midpoint tracers in transformed b, not analytic CDF.
  Maximum sampled mobile CDF discrepancy 1.525e−5, captured fraction in
  one cohort of reference; final time RK4 refinement b max 1.52e−6.
- At normalized times .55/.86/.98: captured 34.54/70.71/92.97%, all
  three numerical total masses exactly 1. Same optics/no-flow control
  does not develop a ring. Native radial lookup diagnostic exactly
  matches independently interpolated encoded 8-bit reference, all images
  and CSV repeat exact, exterior background exact.
- Negative: even at identical total mass/captured fraction, arbitrary
  depiction width .025/.055/.11 gives boundary density 37.50/17.22/8.77
  times the normalized average. No claim of real ring width or measured
  stain intensity. Singular endpoint t=1 excluded; no production default.
- Native SwiftShader software process 0.107/0.097s for two images, RSS
  25,628/25,756 KiB on this VM; no physical GPU, FPS or WASM validation.
  No default renderer changes, new dependencies or external services.
- Reproduce with `cargo test --offline --profile iter art_drop --lib`;
  `cargo build --offline --profile iter --example art_pinned_drop`.
  Binary with prefix outputs three-time CSV and two native PNGs. Evidence
  verify.py runs independent numerical cohorts, diagnostic and proof chart.
