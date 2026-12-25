# Decorative origami surface

Standalone paper sculpture, no engine runtime, game, fabrication, structural loading, or hardware design. Original procedural printed ink and textured paper material rendered offline.

For one-period piecewise planar parallelograms, define edges U_i=(u,0,(-1)^i h) and V_j=((-1)^j s,v,0), with a,b edge lengths and acute rest angle gamma. At fold theta<gamma, let u=a cos(theta), h=a sin(theta), s=b cos(gamma)/cos(theta), v=sqrt(b^2−s^2). Thus |U|=a, |V|=b, and U·V=(-1)^j a b cos(gamma). Vertices are (i*u+(j mod 2)*s,j*v,(i mod 2)*h). The implicit checkerboard creases preserve all six pair distances and area on every parallelogram. A naive height-only control leaves original projected x,y unchanged while raising alternating rows; it stretches the paper. We compare equal material UV and facet count. This is a thin ideal geometric illustration, not contact or elastic fold mechanics; the small solidify modifier in Blender is for visual edge depth only.

Sources: Schenk and Guest, [Geometry of Miura-folded metamaterials](https://doi.org/10.1073/pnas.1217998110), 2013; [Geometric Mechanics of Periodic Pleated Origami](https://doi.org/10.1103/PhysRevLett.110.215501), 2013; [Modeling and Simulating Origami Structures using Bilinear Solid-Shell Element](https://doi.org/10.1145/3757376.3771398), SIGGRAPH Asia 2025, distinguishes full nonlinear simulation from this exact kinematic art surface. No external visuals reproduced.

```sh
python3 -m unittest -v
python3 origami.py
mkdir -p /tmp/paper-study
for mode in flat height-only rigid; do blender -b --factory-startup --disable-autoexec -t 3 -P render_blender.py -- /tmp/paper-study "$mode"; done
```

12×10 faces, 143 shared vertices. In the height-only model, max pair-distance distortion 18.877%, area +24.535%. Exact fold max pair strain 1.78e−15; area deviation 2.89e−15. Four unit tests cover multiple crease and fold angles and topology. Separate 19,200-face CPU Python allocation witness, identical face corners, 19,481 shared vs 76,800 realized positions; tracemalloc peak and wall time are local CPU metrics, not GPU memory/FPS.

The first concentric-ring print was rejected as too graphic; selected flowing pigment pattern is attached to rest UV, with physical paper-like roughness and subtle fibers. Both folded variants keep the same rest print and thickness cue, camera, studio, seed and facet count; the smaller exact footprint results from the metric-preserving fold. No measured paper BRDF, thickness collision, force, mechanical deployment or game benchmark. CPU-only. The 19,200-face indexed result is 74.6% fewer stored coordinate tuples, 28.7% lower tracemalloc peak and 5.0× faster in the isolated Python allocation benchmark (8.742 vs43.822ms median; includes different returned representation storage, not rendering).

Matched 940×820 / 64 spp final renders, 41.70/46.29/44.01 s wall for flat/height-only/rigid in simultaneous 3-core CPU jobs. The first ring-pattern render was discarded; final visual comparison preserves actual print continuity, with exact fold contracting the sheet instead of stretching it. Evidence gate EVIDENCE_REVIEWED for stylized static art, not photographic classification. No hosted CI or dependency install.
