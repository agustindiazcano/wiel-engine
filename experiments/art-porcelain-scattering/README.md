# Decorative porcelain shade: transmission and thickness

Standalone neutral art experiment, separate from the engine and game. No runtime integration, asset dependencies or gameplay use.

## Model and rationale

The finite slab two-flux approximation solves dI+/dx=-(K+S)I+ + S I-, dI-/dx=(K+S)I- - S I+, assuming isotropic diffuse flux in a homogeneous medium with no boundary reflection, illumination on the front and no incident light on the back. With gamma=sqrt(K(K+2S)), reflected and transmitted energy fractions are S sinh(gamma d)/(gamma cosh(gamma d)+(K+S)sinh(gamma d)) and gamma/(same denominator). The implementation avoids overflow using exp(-gamma d) and expm1(-2 gamma d); zero absorption/scattering use their analytic limits. Inputs are zero or within [1e-12,1e12] to bound numerical range. R+T≤1; the remainder is absorbed. This two-flux model is not a path-traced BRDF, not a calibrated porcelain optical fit, and does not include Fresnel entry/exit, angular distribution, or microstructure.

Sources: Christensen and Burley, *Approximate Reflectance Profiles for Efficient Subsurface Scattering* (2015), https://www.seanet.com/~myandper/abstract/memo1504.htm; Vicini et al., SIGGRAPH 2025, https://dvicini.github.io/practical-inverse-rendering/ (importance of path-traced translucent appearance); 2024 measurements of 1-mm feldspar porcelain and polymer-infiltrated ceramics, https://repositorio.unesp.br/entities/publication/0eb0842e-98c0-4b50-a137-70c29a502636 (measurement context only, not input values). No paper images or coefficients copied; K and S here are synthetic ranges.

## Reproduction
```sh
python3 -m unittest -v
mkdir -p /tmp/porcelain
python3 experiment.py >/tmp/porcelain/metrics.json
blender -b --factory-startup --disable-autoexec -t 3 -P render.py -- /tmp/porcelain surface 840 80
blender -b --factory-startup --disable-autoexec -t 3 -P render.py -- /tmp/porcelain scattering 840 80
```
The actual closed-wall decorative shade has continuous wall thickness nominal 1.8–8 mm, smooth outer flutes and carved inner pattern. Both images use the same geometry (mathematically same mesh), material base, roughness,coat, internal warm source, lights and seed; only subsurface weight changes. Cycles random-walk SSS uses an illustrative 6-mm scale and RGB radii, independent from the two-flux slab. They cannot be quantitatively equated. The initial render overexposed the warm source; corrected energy, top/bottom rim orientation, thickness relief, and used optional native external OIDN 2.5.1 CPU on linear EXRs identically, without guide buffers. Blender build lacked built-in OIDN. Convert each EXR with `blender -b --factory-startup -P linear_convert.py -- FILE.exr pfm`, then `oidnDenoise -d cpu --hdr FILE.pfm --threads 2 --maxmem 512 -q high -o FILE-filtered.pfm`, and convert filtered PFM with `blender -b --factory-startup -P linear_convert.py -- FILE-filtered.pfm png`. Optional external filter is not installed by this experiment. Raw EXR retained separately; filtered images compared visually. Neither geometry nor optical parameters are measured from an actual object. No GPU/real-time or calibrated photorealism claim.

## Measured results
Four unit tests passed, including 500 random layer-addition controls and conservation/monotonicity. On 8192 separately seeded cases, closed form versus 1024-layer adding–doubling absolute maximum difference 1.973e-13, median CPU 9.033 ms versus 24.424 ms (2.70× isolated computation, not render throughput). The matched 840² Cycles 80-sample CPU stills took 48.29 s surface and 111.65 s subsurface: the visually better candidate costs more, not a performance win. Fixed 96,000-pixel central ROI has median display RGB 172/171/166 vs 226/187/170. The medium visibly transmits the internal warm source and reveals thickness variation; this is not a quality score. Visual evidence gate EVIDENCE_REVIEWED for stylized art only.
