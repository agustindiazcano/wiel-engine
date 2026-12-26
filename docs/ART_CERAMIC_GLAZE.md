# Optional neutral dielectric ceramic glaze (ID 23)

Glazed sanitary ceramic is a dielectric, unlike the opt-in dark anodized
metal layer that has been used on some decorative props. This addition is
a **new optional material** for opaque neutral architectural ceramics.
Intended for static decorative meshes only, not skinned/rigged objects.
No existing material ID or default asset is changed; no game is updated
to require this ID in this PR.

Physical motivation: air/glaze index of refraction approximately 1.50
gives normal incidence Fresnel reflectance
`F0 = ((1.50 - 1)/(1.50 + 1))^2 = 0.04`.
A uniform perceptual roughness of 0.20 (GGX alpha approximately 0.04)
is an illustrative polished opaque glaze, not a measured Ra or gloss-unit
conversion. No metallic term, extra surface texture, geometry, displacement,
or new array slice. Vertex linear albedo remains unchanged (uniform ar.rgb
= 0.5, existing shade multiplies by 2). Normal is the actual geometry
normal; existing lighting/shadow/contact behavior applies unchanged.

References:
- Industrial sanitary ceramic glaze microstructure and gloss studies:
  [Bernasconi et al., 2012](https://doi.org/10.1016/j.ceramint.2012.04.037);
  [Sanitary glaze optical properties (2018)](https://www.sciencedirect.com/science/article/pii/S0272884218314238).
- [Khronos glTF 2.0 metallic-roughness conventions](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html).

This is an opaque effective dielectric, not a layered clear-coat/bulk
scattering model. PHOTOREAL uses the existing GGX/Schlick shading, TOASTER
the existing approximate simpler lighting rather than an exact measured
BRDF. No unsupported claims of exact Fresnel at every angle or real-world
roughness. Opt-in material constants are fixed; there are no new texture
resources or changed texture count. The shader comparison adds an ID
branch; no hardware performance measurement.

## Compatibility and proof

ID 23 is reserved explicitly. Existing IDs 0–21, invalid 22 and 24–255
retain the old unpack behavior; shader-only MAT_ROOM remains 22 and is
not made into a vertex material. The lazy texture loader already ignores
IDs >= the array count; the new fragment path returns before material
texture sampling in both modes and before the PHOTOREAL far-material
sampling branch. Keep the common and both fragment shader files together
when using shader overrides; mixed-version partial overrides cannot
be used with the new ID. The native GLB material name table is unchanged.

Actual generic neutral witness: standalone bathroom basin under pinned
engine 0.1.9. Same geometry and vertex RGB compared using current
anodized material, plain matte, and ID23 glaze. Four fixed software Vulkan
views including TOASTER; independent visual review preferred the small
dielectric highlight over broad metallic shine or gritty matte. All 12
legacy neutral control stills (three old material/geometry variants at four
views, embedded shaders vs full three-file override) were pixel-identical.
No claim of photographic fidelity, gameplay verification, or physical GPU
speed. Only neutral decorative geometry was used.

The generic GPU arithmetic audit uses the actual old and revised WGSL
functions extracted from their files and executed in a compute dispatch
on SwiftShader. All 256 encoded material bytes were checked; only the
new reserved byte differs, and the new parameter vector is
`(1.0, 0.0, 0.0, 0.04)`. Reproduce locally (desktop Vulkan only):

```sh
git show 8fb4a5221e8a3617f8946df0b02b649183e190cb:src/shaders/common.wgsl > /tmp/old-ceramic-common.wgsl
cargo run --example ceramic_material_audit -- /tmp/old-ceramic-common.wgsl src/shaders/common.wgsl
```

Desktop example `cargo check --offline` passed in an isolated checkout of
current engine main with the unrelated web workspace member excluded locally
(the web-only console_error_panic_hook package was not installed). Full
workspace/WebAssembly validation was not performed. Native shader bundle
was actually executed under both graphics modes.

Do not assign to a game asset before updating that project's engine pin
to a version that includes the material. No existing shader parameters
or texture layer assignments otherwise change.
