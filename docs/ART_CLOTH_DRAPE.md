# Gathered gallery textile: XPBD compliance versus PBD

Original neutral decorative cloth study; isolated Rust simulation and
Blender rendering only. Sources: Macklin, Müller and Chentanez,
[XPBD: Position-Based Simulation of Compliant Constrained Dynamics (2016)](https://mmacklin.com/xpbd.pdf)
and Müller et al., [Position Based Dynamics (2007)](https://doi.org/10.1016/j.jvcir.2007.01.005).

For edge constraint C=||x_a−x_b||−l and inverse masses w_a,w_b, XPBD
accumulates multiplier within each step:
Δλ=(−C−α̃λ)/(w_a+w_b+α̃), α̃=α/Δt². The updates are signed along the
constraint gradient and weighted by inverse mass. Reset λ for the next
step. Compliance α represents inverse spring stiffness (m/N).
A fair scalar PBD calibration uses per-projection k=1−[α/(α+(w_a+w_b)Δt₀²)]^(1/N₀)
with nominal Δt₀=1/60, N₀=8. At those settings the simple scalar loaded
spring has exactly the same effective static compliance. Holding k fixed
under timestep/iteration changes is the negative control. This does not
guarantee the same compliance in a multi-constraint nonlinear system.

A 0.1 kg hanging mass and α=.02 m/N spring has closed-form static
extension mgα=0.01962 m; independent analytic test spans three timesteps
and three iteration settings, nominal PBD witness and rigid limit.
Cloth has 31×37 nodes, 1.4×1.55 m undeformed rectangle, synthetic area
density 0.22 kg/m² (uniform particle approximation), gathered upper edge
at seven pinned nodes, gravity, exponential damping, in-plane stretch
and diagonal shear with two-hop soft chord constraints as a bending
proxy. No self-contact, friction, nonlinear constitutive fit,
anisotropic weave stiffness, true dihedral bending, adaptive mass
lumping or material calibration. Initial shape is the same in every
run; its gathered shape is intentionally non-equilibrium. No claims
about commercial fabric. The distance-spring potential is meaningful
for XPBD but only a common diagnostic for PBD.

Run both solvers with 30 Hz/3, 60 Hz/8 and 120 Hz/16 iterations;
simulate six seconds. Compare finite strains, maximum downward
deflection, depth range, residual kinetic measure, running time and
node correspondence RMS distance to an independently higher-budget
XPBD discretization (240 Hz, 32 iterations). The latter is a numerical
reference, not proof of convergence or ground truth. An analytic
scalar witness provides separate exact validation. Compare timing only
within this single-thread CPU study. Alternating GS sweep order and
damping are identical across methods.

Gallery visual evidence: actual OBJ node positions and identical
native triangulation and material UVs. Blender fixed camera, geometry
support, cloth material and light rig; only solver positions differ.
No subdivision or per-image reframing. Tiny display thickness and
decorative hangers are visual only, not physical simulation geometry.
Procedural surface bump is aesthetic linen approximation. Inspect
folds and hem correspondence, not a claim of physically calibrated
translucency or collision realism.

```sh
rustc --edition=2021 --test src/art_cloth_drape.rs -O -o /tmp/drape-tests
/tmp/drape-tests
rustc --edition=2021 -O examples/art_cloth_drape.rs -o /tmp/drape
/tmp/drape /tmp/gallery-drape
blender -b -t 2 --python examples/art_cloth_drape_render.py -- /tmp/gallery-drape
```
Renderer optional final argument `1` produces the low pair only using the
same fixed framing as full five-image evidence. No engine wiring,
new dependency, remote service or game integration.

Verified 2026-12-24 on CPU: two focused Rust tests passed. All seven pinned
positions byte-identical across all seven OBJ exports; independently recomputed
structural strain and RMS agreement within 3e-11. Scalar spring analytic
extension 0.01962 m: XPBD matched at all nine step/iteration budgets to
roundoff, PBD nominal matched, coarse 30Hz/2 iterations stretched to
0.329827 m and fine 120Hz/16 to 0.002293 m. Cloth nominal 60Hz/8:
PBD RMS distance to fine 240Hz reference 0.202088m, XPBD 0.077716m
(61.5% lower); high 120Hz/16: 0.019550m vs 0.011159m (42.9% lower).
Both coarse 30Hz/3 underconverge; PBD hem -4.312819m vs XPBD -2.209137m
and fine -1.581631m. High-budget PBD p95 strain 0.03564 slightly beats
XPBD 0.03764; no universal superiority claim. Coarse PBD collapses fold
depth at middle row to 0.03864m vs XPBD 0.13762 and fine 0.14421.
Native simulation total 10.504s; actual Blender CPU 640x760 28-sample
renders inspected. Same fixed gallery camera/light within each comparison,
nominal/fine tighter framing separately via final arg 'nominal'. No calibrated
textile, no self-collision or game integration.
