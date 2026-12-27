# Original glazed ceramic planter — static decorative art
No game or shared renderer code, no external media in renders, no measured-material or simulation claim.
Original 0.298 m sculpted hollow pot, rolled rim, 18 mm drainage hole, metric Bezier meridian and subtle nonaxisymmetric shape perturbation, closed genus-one mesh. Adaptive subdivision in meridian based on midpoint/quarter-point chord distance, independent heldout VTK sample checks. The actual geometry archives contain original generated vertices/faces, not a downloaded asset.
The pigment and microtexture are illustrative procedural materials, not real sample calibration. The matte and glaze arms contain identical geometry, base pigment, clay roughness and base bump; the transparent dielectric coat uses Blender Principled coat IOR1.52 and spatial coverage mask (upper wall) with smooth coat normal, same studio camera, light, exposure. Clay bottom remains uncoated in both arms. The optimized glazed arm contains 6608 triangles, dense glaze 13440, coarse geometry control 1488. Both mesh and shader generation are reproducible from source.
Sources for material reasoning:
- Blender 4.3 Principled BSDF https://docs.blender.org/manual/en/4.3/render/shader_nodes/shader/principled.html
- Ceramic glazes physical variation https://doi.org/10.1007/s41779-024-01058-y (microstructure and gloss; does not establish the selected IOR or a conversion from gloss to roughness)
- Rough/glossy specimen microstructure https://pmc.ncbi.nlm.nih.gov/articles/PMC9758761/
- Optional ceramic visual inspiration, no downloaded asset used: Poly Haven Planter Pot Clay https://polyhaven.com/a/planter_pot_clay (CC0 asset).
Commands (Blender 4.3.2 CPU, 2 threads):
`blender -b -t 2 --factory-startup --python planter.py -- matte glazed optimized overview macro`
`PYTHONDONTWRITEBYTECODE=1 OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1 python validate_geometry.py`
Rejected first pilot preserved (crop and excessive mottling). Current pilot corrected framing/deeper hue and subtle circumferential tool marks, final 96spp actual matched renders. No denoising in this Blender build.

## V3 material refinement (separate visual trial)
The V3 source uses the same original mesh but restrained jade pigment, sparse procedural mineral inclusions, low-amplitude rotational throw marks, and a spatial nominal 85–225 µm coat thickness near the rolled lip. A two-pass Beer–Lambert channel tint proxy (e^{-2k d}) with illustrative coefficients modifies the Principled coat tint; it is not directional physical slab transport or a measured ceramic specimen. New darker stage/light rig is shared across V3 controls, so V2→V3 is a combined art revision (not a controlled optical experiment). The V3 exact matched geometry arms are `matte-opt` and `optimized`; their vertex, triangle and profile arrays are bit-identical, 6608 triangles each. The V3a pilot remains as rejected/intermediate evidence.
Actual museum visual references are Public Domain Met Open Access, objects 51050 and 42432; local photo/metadata under reference, not reproduced surface textures or copied geometry. Metadata is sufficient for provenance; raw photos not needed in code distributions.
To reproduce exact V3 pair:
`blender -b -t 2 --factory-startup --python planter_v3.py -- matte-opt optimized overview macro`
To save native Blender file without rendering:
`blender -b -t 2 --factory-startup --python planter_v3.py -- geometry saveblend`
The original geometry is procedural; native Blender shader is not claimed to export completely to GLB.

## Observed validation

See ADAPTIVE.md for held-out equal-budget controls, and render-evidence.json
for 900×675, 96-sample render hashes/timings. Both geometry generation passes,
the VTK distance metrics and adaptive-bound JSON reproduced exactly in a
separate output directory. Four unit tests passed. V3 matte-opt and optimized
geometry arrays are bit-identical. Independent visual review confirmed coherent
glossy highlights and no gross cracks/facets at overview or macro; the
specimen remains too pristine and grainy to call photograph-quality.
No evidence of a Cycles speedup from lower triangles, no game or GPU test.
The Blender source builds original assets from scratch; no external texture or
museum photo is required. VTK is only an optional independent evaluation
dependency, not an engine runtime dependency.
