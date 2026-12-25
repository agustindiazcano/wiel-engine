# Radius-weighted sampling of coiled shells

Goal: reduce a reusable natural-environment asset's geometry budget without
removing internal geometry, changing materials, or inventing detail with a new
shader. Primary reference: D. M. Raup (1962), *Computer as Aid in Describing
Form in Gastropod Shells*, Science 138, DOI 10.1126/science.138.3537.150.
The geometric coiling idea is used here, not a reproduction of Raup's model
or a biologically calibrated species.

The centerline is \(r(t)=r_0 e^{bt}\), \(b=\ln(W)/(2\pi)\), with
axial lift proportional to radius growth and an elliptical cross-section in
the local tangent frame. Ribbing and pigment are illustrative functions.
There is a separate inner surface (11% smaller cross-section), consistently
oriented indexed triangles and annular connections at both boundaries. The
mesh is topologically closed; self-intersection of arbitrary parameters is
not assessed, nor does the geometry reproduce actual internal septa.
No scene defaults, materials, shaders or renderer implementations change.

Uniform longitudinal spacing is \(2\pi/(7n)\) for rib frequency n.
Adaptive increases this by \(\sqrt{r_0/r(t)}\), capped at 2.4×,
motivated by chord error scaling like radius times angular step squared.
This is a heuristic, not a certified global error bound. Reference uses
half the uniform longitudinal spacing and 40 instead of 24 azimuth samples.
Inputs are bounded and generation rejects meshes exceeding u16 indices.
Finite-difference normals follow the continuous surface. The reference
fixture uses the same world transform, grounded to reference min_y.

## Native witness

Run `cargo run --offline --profile iter --example coiled_shell -- adaptive /tmp/shell`
(also uniform and reference). Three matched views at 960×540,
software Vulkan SwiftShader. A first tan/oversculpted variant on visibly
cracked pedestal was rejected; B reduces rib amplitude, varies pigment
and aperture rim, and grounds the shell on a plain neutral pedestal.
Still stylized, not a photoreal or taxonomically identified fossil.

| | Uniform | Adaptive | Reference |
|---|---:|---:|---:|
| longitudinal rings | 291 | 183 | 581 |
| sides per ring |24|24|40|
| raw vertices |13968|8784|46480|
| raw triangles |27936|17568|92960|
| raw bytes |446976|281088|1487360|
| actual geometry buffers including common pedestal |615216|387120|2045744|
| sampled max longitudinal chord deviation (m) |0.002478|0.002509|0.000882|
| sampled RMS deviation (m) |0.000379|0.000713|0.000142|

Adaptive vs uniform reduces geometry count 37.11% and combined actual
buffer bytes 37.08%. The sampled max deviation changes by 0.031 mm;
RMS deviation increases by 0.333 mm. This samples 32 meridians and
three intermediate locations per interval, not global Hausdorff error or
a guarantee that pigment detail is perfectly reconstructed.

Actual adaptive/uniform silhouette IoU (warm display-pixel mask, not ground
truth) 0.9915/0.9751/0.9866, union-colour MAE 1.57/1.89/1.61 out of 255.
Adaptive/reference IoU 0.9824/0.9568/0.9823, while uniform/reference
0.9848/0.9640/0.9837. Both repeat exactly at all three cameras.
No claim of an actual FPS improvement; wall times 2.20–2.92s per
three-view invocation include initialization and unrelated concurrent load.
Physical GPU, WASM and motion not validated. 49 tests passed, Linux offline
all-target check and git diff --check. No remote services, no game tests.
