# Feature-aware closed Catmull–Clark subdivision

Neutral decorative ceramic seedpod shape. Primary sources: Catmull and
Clark, [Recursively generated B-spline surfaces on arbitrary topological
meshes (1978)](https://doi.org/10.1016/0010-4485(78)90110-0); DeRose, Kass
and Truong, [Subdivision Surfaces in Character Animation (1998)](https://www.cs.rpi.edu/~cutler/classes/advancedgraphics/S09/papers/derose_kass_truong_98.pdf).
See Pixar [OpenSubdiv crease documentation](https://opensubdiv.com/docs/subdivision_surfaces.html)
for semi-sharp feature weight behavior.

Closed orientable manifold cage. The general Catmull–Clark smooth face
point is the face vertex mean; interior edge point=(endpoint A+endpoint B+
adjacent face points)/4; vertex update=(mean incident face point+
2 mean incident edge midpoint+(n−3)P)/n. The integer semi-sharp variant
marks selected connected ridge edges with sharpness s=2. While s>0, use
sharp edge midpoint; a vertex with exactly two sharp incident edges uses
3/4 P + 1/8 (neighbor1+neighbor2); three or more sharp edges use a fixed
corner; isolated sharp edge endpoint uses the smooth dart mask. Split
edges propagate s−1, then revert to smooth. This simplified uniform
**integer** feature scheme deliberately excludes fractional sharpness,
Chaikin weights, explicit vertex sharpness, boundary masks, nonmanifold
handling, UV interpolation and complete OpenSubdiv feature parity.

Original deterministic lobed rotational cage has 12 rings of 16 vertices
and capped n-gons, smoothly twisting ornamental ridges through the
middle body. Both variants share the exact cage, three subdivision
passes, face/vertex indices, and final quad topology. The smooth control
clears sharpness; selected ridge lineage persists as a separate set in
both variants even after sharpness has decayed to zero. Both use
identical uniform smooth normals when rendered, not a sharp-normal
shortcut. Compare actual shape, not merely declared feature flags.

Measurements: final descendant ridge-edge midpoints to nearest original
ridge-cage segment (sampled centerline drift, not closest-surface or
limit-surface certification); adjacent polygon normal angle on these
edges (discrete dihedral), and separately on all other edges. The latter
includes nearby transition faces and is not a proof of mathematical C1
or C2 continuity. Three refinement passes are finite tessellation, not
evaluation of the exact limit surface; a higher feature dihedral here
indicates a more pronounced decorative ridge. Report minimum polygon
area, max radial bound, exact edge incidence and index parity, not
global self-intersection certification. Native tests verify cube mask
and manifold counts, crease propagation and topology parity, affine
translation.

Render: actual exported geometry, shared satin ice-blue ceramic and fixed
gallery lighting/camera. No specimen modifiers, normal splits, shading
tricks or per-image crop; optional close view identical across outputs.
Not a calibrated ceramic material or manufacturing model. A ridge
preserved at the expense of a smooth transition is a design tradeoff,
not a generally superior subdivision surface.

```sh
rustc --edition=2021 --test experiments/art-crease-subdivision/model.rs -O -o /tmp/crease-tests
/tmp/crease-tests
rustc --edition=2021 -O experiments/art-crease-subdivision/main.rs -o /tmp/crease
/tmp/crease /tmp/seedpod
blender -b -t 2 --python experiments/art-crease-subdivision/render.py -- /tmp/seedpod
# optional close view
blender -b -t 2 --python experiments/art-crease-subdivision/render.py -- /tmp/seedpod close
```
No external services, application/game access, dependencies or integration.
