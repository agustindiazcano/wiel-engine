# Ceramic relief pattern: directional reaction–diffusion

Neutral decorative art study. Primary sources: Pearson, [Complex Patterns
in a Simple System (Science 1993)](https://doi.org/10.1126/science.261.5118.189)
or [author preprint](https://arxiv.org/abs/patt-sol/9304003), and McGraw,
[Generalized reaction–diffusion textures](https://web.ics.purdue.edu/~tmcgraw/papers/mcgraw_rd_2008.pdf).
The latter extends reaction–diffusion texture synthesis with symmetric
positive definite diffusion tensors and examines directional textures.

We solve dimensionless Gray–Scott (not a model of real ceramic glaze):

    du/dt = div(Du grad u) − u v² + F(1−u)
    dv/dt = div(Dv grad v) + u v² − (F+k)v

Periodic 152² unit-spacing grid with 36 finite-amplitude disk perturbations.
Same F=.032, k=.056, domain, initial seed and final time 4200.
Isotropic coefficients Du=.16 I, Dv=.08 I; directional cases apply the
same SPD tensor diag(2,.5) or diag(.5,2) to both species. Determinants of
each species' diffusion tensor are unchanged, so geometric-mean diffusion
scale is fixed; trace is not fixed. This is an axis-aligned constant
tensor, not a general rotated or spatially varying tensor solver.
Continuous coordinate rescaling suggests elongation in the fast-diffusion
direction; a periodic lattice, finite perturbations, reaction parameters,
and finite simulation time can complicate that outcome.

Centered conservative 5-point operator and SSPRK2, no clipping. The pure
diffusion forward-Euler convex-weight bound is dt ≤ 1/(2 max(Dx+Dy)); our
chosen dt close to .65 satisfies it. This is not a nonlinear reaction
stability theorem; every completed timestep checks finite nonnegative
concentrations. Native tests independently verify a discrete Fourier
eigenvalue/mass sum and equilibrium, plus axis transposition of actual
reaction-diffusion state. A half-timestep witness reports actual field
RMSE and orientation; nonlinear pattern evolution need not converge
pointwise at this long time. A second seed tests repeatability in a
limited case, not a broad parameter sweep.

Orientation measurement: central-difference gradient structure tensor
J over the entire periodic scalar field, Jxx=Σ(gx²), Jyy=Σ(gy²),
Jxy=Σ(gx gy). Order=(λmax−λmin)/(λmax+λmin), 0 isotropic, 1 strongly
single-axis. Dominant tangent angle is the major gradient-axis angle
+90° modulo 180° (mathematical coordinates with y increasing down in
the output image). Jyy/Jxx quantifies directional gradient energy,
and mean/std and fraction v≥.20 track signal/pattern presence. The
field includes all grid samples; no selection of attractive patches.
A flat field has no meaningful angle. Anisotropy order is descriptive
of this finite sampled field, not a universal pattern theorem.

Actual decorative render: 4×4 ceramic tiles on dark support, same
continuous mapped scalar field, same fixed ivory/teal/cobalt glaze
transfer, same grout gaps, shallow bevel and artificial studio lighting.
The field is bilinearly interpolated, the edge normals derive from
height gradients, and diffuse+specular terms are a simple visual
approximation, not a calibrated ceramic BRDF, firing simulation,
real pigment chemistry, actual physical texture or measurement.
No per-image normalization, no content from other projects.

Reproduce without the engine:

    rustc --edition=2021 --test experiments/art-ceramic-pattern/model.rs -O -o /tmp/ceramic-tests
    /tmp/ceramic-tests
    rustc --edition=2021 -O experiments/art-ceramic-pattern/main.rs -o /tmp/ceramic-rd
    /tmp/ceramic-rd /tmp/ceramic-witness

Three raw field CSVs, three 800² PPM proofs and all six experiment
metrics are exported to the chosen prefix. No external resources,
dependencies, game access or production integration.

Observed: seed 8271 orientation order .094303 isotropic, .561209 x,
.577466 y; tangent x 1.669 degrees and y 89.483 degrees. Second seed
.043504 to .570135 with x .712 degrees. Half-step RMSE .0000375;
orientation .561225. Independent NumPy eigenanalysis on saved CSVs
agreed within 4e-12. First palette was rejected as pale/blurred;
second fixed palette increases cobalt contrast. Raw field CSVs were
byte-identical across palette reruns. These are artist-selected optical
colors and not material-calibrated. No geometry/GPU/game claim.
