# Directional dielectric sheen — isolated art experiment

Question: can a material show direction-dependent reflection by changing
microsurface slope distribution, not by painting a fake stripe on the object?

Primary source: Walter, Marschner, Li & Torrance (2007), *Microfacet Models
for Refraction through Rough Surfaces*,
https://www.cs.cornell.edu/~srm/publications/EGSR07-btdf.html.
Production context: Burley (2012), *Physically Based Shading at Disney*,
https://www.disneyanimation.com/publications/physically-based-shading-at-disney/.
This is an illustrative dielectric BRDF, not a measured ceramic or metal.
No production renderer/shader, scene lighting, material table, asset, or
default has been changed.

The tangent frame is (+X,+Y,+Z normal). Elliptical GGX NDF uses
D = 1 / (π αx αy [(hx/αx)^2 + (hy/αy)^2 + hz^2]^2).
Smith correlated visibility G = 1/(1+Λ(v)+Λ(l)),
Λ(v) = (sqrt(1+[(αx vx)^2+(αy vy)^2]/vz^2)-1)/2.
Exact unpolarized dielectric Fresnel uses Snell's law at IOR 1.5.
Specular = D G F(v·h)/(4 vz lz). The illustrative diffuse substrate is
ρ(1-F(vz))(1-F(lz))/π, not a full layered transport or compensation for
multiple scattering. Valid CPU input parameters are bounded. WGSL is
exposed only as an opt-in art module; callers must provide normalized local
vectors and valid optical constants.

## Witness

`cargo run --offline --profile iter --example art_anisotropic -- /tmp/optics`
uses the actual WGSL through native wgpu software Vulkan (SwiftShader).
Sphere and tilted toroidal surface have identical shape, diffuse pigment
and three lighting situations across treatments; the torus uses an analytic
SDF march and local circumferential tangent. The square light is a 3×3
direction sample approximation, not a calibrated area luminaire. There
are no image textures. The isotropic α=sqrt(.08*.54) shares geometric mean
slope with anisotropic (.08,.54) and its 90° rotation (.54,.08).
Display transform, light and shape are shared. No production engine
performance inference.

The first audit failed the strict 0.1% relative target: independent trig
vectors differed in software GPU from CPU. A second audit used the actual
GPU directions (normalized in f64), and still failed that target. Both
failures are retained; actual discrepancy was 0.2748% relative using
denominator max(expected,0.01), 0.00070814 maximum absolute BRDF error
across 3,072 channels and 0.00034497 max normalized direction component
error. The illustrative art tolerance is 0.5% relative/0.0015 absolute;
the strict calibration target remains unmet. No claim of exact numerical
GPU parity.

Unit tests verify physical normal/grazing Fresnel limits, reciprocity,
axis rotation, invalid input rejection and sampled hemisphere energy
bounds. Independent NumPy finer quadrature (384×768, 16 tested view/roughness
conditions, constant rho=.8) gave directional hemispherical reflectance
0.55854–0.74003; this does not prove global energy conservation. 51 tests
passed and Linux offline all-target check. WASM/real GPU not evaluated.

All six actual native images repeat bit-exact. Sphere display-luma
highlight's weighted covariance axis ratio (pixels inside radius125 with
weight above panel's 98th-percentile luma) 1.03–1.04 isotropic,
7.04–7.30 anisotropic A and 7.38–7.57 anisotropic B. Dominant A orientation
89.49–90.54° and B 178.21–2.06° modulo 180°, about a 90° rotation.
Peak luma 149–150 display codes across all treatments; this is a display
proxy for highlight shape, not measured physical intensity. Torus makes
the direction-dependent wrap apparent. Results remain stylized.

Software native wall time ~0.21–0.23s for six images plus audit; this
compute-only optical fixture does not measure the default engine, FPS, or
performance on hardware. It is suitable for a future independent art
material adapter, not connected to default scenes.
