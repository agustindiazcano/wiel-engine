# Decorative elliptical sweep: Frenet versus rotation-minimizing frames

Neutral standalone sculpture. Primary source: Wang, Jüttler, Zheng and
Liu, [Computation of Rotation Minimizing Frames (ACM TOG, 2008)](https://doi.org/10.1145/1330511.1330513)
and [author PDF](https://www.ag.jku.at/pubs/2007wjzl.pdf); Bishop, [There Is
More Than One Way to Frame a Curve (1975)](https://doi.org/10.1080/00029890.1975.11993807).

Analytic common regular open centerline r(t)=(.76sin t, .22sin(2t),
1.54+.51t) for t∈[−2.8,2.8]. r' never vanishes due to the constant
vertical derivative. At t=0, all components of r'' are zero, making
the Frenet normal undefined. An even count of 160 rings intentionally
samples both sides rather than the singular point. Frenet N=T'/||T'||
and B=T×N; for this spatial curve these define legitimate Frenet
torsion away from singularities. Their discontinuity near the inflection
is a problem for carrying a consistently indexed noncircular profile
and longitudinal inlay; it does not make Frenet inappropriate in all uses.

Double reflection: reflect previous reference vector N and tangent T
through the plane normal to the position chord; reflect those results
through plane normal to next tangent minus reflected T. Reproject for
floating point orthogonality, then B=T×N. Same initial orientation as
Frenet. Independent continuous Bishop ODE reference N'=−(T'·N)T
integrated using explicit RK4 at 96 substeps per ring interval, with
192-substep convergence witness. Residual twist between adjacent frames
is signed angle between next N and previous N carried via the minimal
tangent-alignment Rodrigues rotation; absolute sums/peak characterize
axial rotation relative to that design target, not a physical material
torsion or flaw in every possible frame choice.

Common open spine, identical analytic position/tangent samples,
24-vertex ellipse with semi-axes .14 and .043, 160 profile rings,
3842 vertices including end centers and 7680 triangles including
end caps. Material angular indexing identical. Corresponding
noncircular profile vertices compared against reference RMF, not closest
surface distance; signed orientation discontinuities are intentionally
represented by indexed faces. Report maximum longitudinal edge length,
side triangle area/aspect diagnostic and frame/section residual. No full
mesh self-intersection or industrial CAD manufacture certification.
Section and centerline constraints remain exact within arithmetic;
correspondence error measures deviation from chosen minimum-twist objective.

Render uses actual exported OBJ triangles, no remesh or subdivision,
same floor, plinth, two-color longitudinal inlay, camera, light and
surface shader. The optional close view is matched across variants.
A Frenet pinch or inlay jump reflects the defined direct profile
correspondence; sign-unwrapped Frenet or other frame constructions
could address different objectives. This is a curve-specific comparison.

```sh
rustc --edition=2021 --test experiments/art-rotation-minimizing-frame/model.rs -O -o /tmp/rmf-tests
/tmp/rmf-tests
rustc --edition=2021 -O experiments/art-rotation-minimizing-frame/main.rs -o /tmp/rmf
/tmp/rmf /tmp/sculpture
blender -b -t 2 --python experiments/art-rotation-minimizing-frame/render.py -- /tmp/sculpture
# optional matched close view:
blender -b -t 2 --python experiments/art-rotation-minimizing-frame/render.py -- /tmp/sculpture close
```
No game/application access, integration, external services or dependency
changes. All artifacts go only to the supplied prefix.

Observed on this exact fixture: max tangent residual 180° → 0.0004657°;
maximum longitudinal edge .282279866 → .035822809 (87.3% lower),
side-triangle aspect maximum 25.33 → 3.30 (fan cap triangles excluded).
Independent OBJ checks confirmed matched indices/material order and ring
centroids within 2.13e-11 of the analytic curve. RMF RMS correspondence
error 1.375e-9 against Bishop RK4, whose doubled-step reference differed by
4.42e-15. Three native tests passed. Initial CSV format compilation error
fixed before running the witness. Matched 740x1000 Cycles CPU 40-sample
renders visually show the central pinch in the Frenet case and continuous
bronze edge in the transported case; not physical GPU timing.
