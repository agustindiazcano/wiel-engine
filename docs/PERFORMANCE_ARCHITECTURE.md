# Performance architecture

Phase 4 of the optimization work. Phases 1 to 3 are in `OPTIMIZATION_PLAN.md`.

## Where the cost was

Triangles submitted per frame after the remodel (TOASTER, tactical view, 62 hostiles, counted, not timed):

| Map | Total | Shadow pass (props and soldiers) | Largest single items |
|---|---|---|---|
| EARTH | 286k | 106k | 24 far sandbags at 2292 triangles each, 27 sandbag casters, house walls, crates |
| LV-426 | 352k | 118k | 82 spire casters (87k), 25 far spires (51k), tendrils (29k) |

Two structural causes: static props were rasterized again into the shadow map every frame, and vertex
clustering produced weak LODs that were chosen by distance instead of by visible error.

## Design

### Geometry
1. **One geometry arena.** All meshes share one vertex buffer and one `u16` index buffer, addressed with
   `base_vertex`. Buffers are bound once per pass.
2. **Error-driven LOD chain.** Quadric simplification (`meshopt`) with normals and colors as attributes.
   Every level stores its object-space error, and the renderer picks the coarsest level whose error projects
   below a pixel threshold, which depends on the graphics mode.
3. **Terrain LOD per chunk.** Same simplifier with locked chunk borders, so neighbors at different levels
   never crack.
4. **Index and vertex order.** Vertex cache, overdraw and vertex fetch optimization on every level.
5. **Draw order.** Finest LOD first, which is front to back at no sorting cost; terrain and sky last.

### Shadows
6. **Cached static shadow map.** Static casters are drawn only when the light matrix changes. The light
   matrix moves in 4 m steps. Each frame copies the cache and draws only the moving casters.
7. **Caster culling.** A moving caster is skipped when its shadow volume cannot reach the view frustum.
8. **`Depth16Unorm`** shadow map: half the bandwidth, about 2 mm of depth resolution.

### Shading
9. **Work moved to the vertex stage.** Material constants, fog, tint and shadow coordinates are computed
   per vertex, and unused interpolants are gone.
10. **Bilinear PCF kernels** (Castaño, The Witness): 4 taps instead of 4 to 9 in TOASTER, 9 instead of 8 to 25
    in PHOTOREAL.
11. **Fewer passes and less bandwidth.** The HUD is drawn in the last color pass, main depth is discarded,
    HDR targets use `Rg11b10Ufloat` when the adapter can render to it, and bloom runs at quarter resolution.

### CPU
12. **Compact instances.** 80 to 56 bytes: a 3x4 matrix and a half-float color.
13. **Direct uploads.** Instances are written straight into staging memory, without an intermediate packed copy.
14. **One spatial grid build per tick** instead of two, and no trigonometry in the flat center of the terrain.

## Compared with Three.js

This is an argument from architecture. Nothing here was benchmarked against Three.js.

| Cost | Three.js | This engine |
|---|---|---|
| Per-object CPU work | Scene graph traversal, matrix updates, culling and sorting in JavaScript | Flat arrays of precomputed instances, compiled to native code |
| Draw submission | One draw per mesh unless the app uses `InstancedMesh` or `BatchedMesh`; every call crosses the browser's WebGL or WebGPU validation | Always instanced, one arena, native API |
| LOD | Manual `LOD` objects chosen by distance | Automatic chain chosen by projected error |
| Shadows | All casters redrawn each update (`autoUpdate`), or nothing updated | Static casters cached, moving casters drawn on top |
| Memory | Garbage collected | No per-frame heap allocation in the engine's own frame path |

Three.js can match individual rows if the application writes that code by hand. When a scene is limited by
fragment shading, both run on the same GPU and the gap depends on the shaders alone.

## Considered and rejected

- **GPU-driven culling and multi-draw indirect.** The scenes have a few hundred visible instances and about
  50 draws, so CPU culling is not the bottleneck. It also needs storage buffers and optional features that the
  target hardware may lack.
- **Hi-Z occlusion culling.** The tactical camera looks down on an open arena, so little is occluded.
- **Depth prepass.** It doubles vertex work, which is the scarce resource here.
- **Clustered or deferred lighting.** There is one sun and two local lights.
- **Threaded simulation.** Useful above roughly 2000 entities; thread wake-ups cost more than the work below that.
