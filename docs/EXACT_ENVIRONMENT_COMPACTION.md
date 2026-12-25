# Exact post-LOD vertex compaction for rigid environment assets

## Hypothesis and acceptance
Procedural builders emit independent quad vertices. Some prepared static props
therefore retain bit-identical packed vertices even after ordinary LOD and
fetch-order processing. A final exact reindexing can shrink the geometry
buffers without changing any rendered triangle, attribute, metadata or
ordering. Already indexed geometry should remain unchanged.

Primary reference: Arseny Kapoulkine, *meshoptimizer*, index generation and
binary-equivalent remapping, official repository
https://github.com/zeux/meshoptimizer/blob/master/README.md.
The technique is established; this implementation adapts it to the existing
20-byte packed vertex and shared u16 index stream. No quantization change.

## Implementation
`mesh::compact::compact_exact_static_vertices(&mut OptimizedMesh)` is
**explicitly opt-in** for generic rigid environment props. It runs after
`optimize()`: LOD simplification and shadow topology have already finished.
It is not called automatically by the renderer or any existing scene.

A hash key contains all five u32 words of the padding-free 20-byte packed
vertex: three f32 position bit patterns, four normal bytes (including the
fourth attribute), and four color/material bytes. Iterate original vertices
in first-use order; preserve the first identical vertex and remap all index
entries using a u16 table. Signed-zero and other distinct bit patterns are
not merged. Distinct normals, colors, material IDs and attribute bytes remain
distinct. No epsilon or geometric position weld. Keep unreferenced originals
unless they are exact duplicates, preserving bounds. If no duplicate exists,
do not replace original vertex allocation. The index stream length and every
LOD/shadow/chunk range/error stay unchanged. Invalid index, excessive vertex
count, water or non-static inputs reject before mutation. The hash/lookup and
remap are transient O(V) memory; expected O(V + I) time. All new code uses
existing std/bytemuck; no external dependencies or shader changes.

Also exposes read-only `Renderer::geometry_buffer_sizes()` (the actual
`wgpu::Buffer::size()` for the shared geometry buffers). This does not
represent total VRAM or driver allocation overhead.

## Native evidence
Reproduce with `cargo run --offline --profile iter --example environment_compaction -- base PREFIX SHADER_DIR`
and repeat with `compact`. This fixture has a stone tiled courtyard, stone
wall, wooden platform, planters, and trunks, built with ordinary existing
procedural builders. It is deliberately rich in coplanar quads; it is not
a representative sample of all scenes. Already indexed curved controls
(planter and trunk) have no exact duplicate reduction. The test checks the
fully expanded packed byte stream after compaction against before, plus
metadata. Standalone generic environment only; no game models.

| Mesh | Original vertices | Compacted vertices | All indexed references |
|---|---:|---:|---:|
| Ground | 4 | 4 | 12 |
| Paving | 12,288 | 3,888 | 51,303 |
| Wall | 3,936 | 1,377 | 14,694 |
| Platform | 2,040 | 776 | 7,191 |
| Planter | 194 | 194 | 1,368 |
| Trunk | 228 | 228 | 1,620 |
| Total | 18,690 | 6,467 | 76,188 |

Actual shared wgpu vertex buffer **373,800 → 129,340 bytes (−65.4%)**.
Index buffer 152,376 bytes unchanged. Aggregate **526,176 → 281,716 bytes
(−46.46%)**, saving 244,460 bytes in this specific fixture. No change in
triangle/LOD counts. Actual A/B/B/A over four fixed native views (two
PHOTOREAL close/side views, PHOTOREAL overview, TOASTER) gives zero changed
decoded pixels in 2,073,600 compared pixels per run; repeated images exact,
all eight frame render stats equal (draw calls, instances, culled instances,
triangles). Same lighting, procedural materials, and shader override for
all runs. Software Vulkan SwiftShader only; no physical GPU FPS,
thermal or total VRAM claim.

18 independent baseline / compact CPU fixture preparations, alternating
A/B/B/A/A/B ×3, median opt-only 75.64/75.97 ms, added compaction median
0.5981 ms, complete CPU process wall 82.27/82.30 ms, median peak RSS 23,168
KiB for both. Native four-view processes elapsed 4.687/4.015/3.969/4.382 s
including startup and screenshot capture; peak RSS 251372/255904/254800/
257484 KiB. These are software whole-process observations, not FPS and not a
physical GPU performance or total memory gain claim.

## Validation and decision
Three unit tests cover exact attributes/material bits, signed zero, preserved
bounds and metadata, repeated no-op, capacity at 65,536 unique vertices,
invalid index/no mutation, water rejection, empty and above-capacity inputs.
44 total tests (40 library + 4 integration), Linux all-target check passed.
WASM target unavailable, untested. Keep optional local utility: select when
a procedural prop has duplicated packed vertices and bytes saved justify
build cost. Do not enable on all content merely on strength of this
quad-heavy fixture. Next step: measure a larger *non-game* environment corpus
and target hardware; compare against native meshoptimizer remap timing and
WASM before default use. No remote changes.
