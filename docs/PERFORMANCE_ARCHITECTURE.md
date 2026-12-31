# Performance architecture

Phase 4 of the optimization work. Phases 1 to 3 are in `OPTIMIZATION_PLAN.md`.

## P0 upload accounting (2026-12-31)

Build with `upload-meter`. Call `wiel_engine::uploads::take()` on the rendering thread immediately before the workload to discard setup, then after each render. Sum bytes and calls separately for staging, direct buffer and direct texture writes. The read resets the counters. The default build has no counter state.

These are logical CPU payloads. Mapped initialization, GPU copies, readbacks, driver padding and actual DRAM traffic are outside the measurement. GPU time comes from timestamp queries and can lag submission by several frames. Warm up after scene changes before comparing averages.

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
   matrix moves in 4 m steps. Each frame starts from the cache and draws only the moving casters. A fullscreen
   draw restores it (`shadow_restore.wgsl`): a texture copy took 0.4 to 0.5 ms on a UHD 620.
7. **Caster culling.** A moving caster is skipped when its shadow volume cannot reach the view frustum.
8. **`Depth16Unorm`** shadow map: half the bandwidth, about 2 mm of depth resolution.

### Shading
9. **Work moved to the vertex stage.** Material constants, fog, tint and shadow coordinates are computed
   per vertex, and unused interpolants are gone.
10. **Bilinear PCF kernels** (Castaño, The Witness): 4 taps instead of 4 to 9 in TOASTER, 9 instead of 8 to 25
    in PHOTOREAL.
11. **Fewer passes and less bandwidth.** The HUD is drawn in the last color pass, main depth is discarded,
    HDR targets use `Rg11b10Ufloat` when the adapter can render to it, and bloom runs at quarter resolution
    with a 3-fetch blur per axis.

### CPU
12. **Compact instances.** 80 to 56 bytes: a 3x4 matrix and a half-float color.
13. **Direct uploads.** Instances go straight into a `StagingBelt`, which reuses its mapped chunks.
14. **One spatial grid build per tick** instead of two, and no trigonometry in the flat center of the terrain.

## Result

Same fixed camera and frozen scene, TOASTER, no hostiles. Counted, not timed. FPS on a real GPU is still unmeasured.

| Map | Triangles before | Triangles after | Static shadow casters per frame |
|---|---|---|---|
| EARTH | 335k | 148k (-56%) | 0 while the shadow box stays in its 4 m cell |
| LV-426 | 437k | 222k (-49%) | 0 while the shadow box stays in its 4 m cell |

A frame that crosses into a new cell redraws the static casters once.

## Tuning

| Constant | File | Effect |
|---|---|---|
| `LOD_ERROR_PX` (TOASTER 1.5, PHOTOREAL 0.8) | `renderer.rs` | Higher values pick coarser levels |
| `CREATURE_LOD_DIST` | `renderer.rs` | Switch from the detailed creature mesh |
| Normal and color weights | `mesh/optimize.rs` | Lower values simplify more and lose painted detail or baked occlusion |
| `grass_dist` | `world.rs` | Grass radius |

## Frame pacing (2026-12-22)

Measured on an Intel UHD 620 at 1920x1009: EARTH at night, 18 allies firing, 60 to 120 hostiles.

- **The game is GPU bound.** Update plus submit take under 2 ms. The main pass takes 8 ms in TOASTER and about
  17 ms in PHOTOREAL, which does not fit the 16.7 ms of a 60 Hz refresh. Terrain pixels are about 60% of it.
- **The clock moves more than any shader change.** The same frame costs 8 or 13 ms depending on the power state,
  so timings of separate runs are not comparable. Use `abshaders`, which alternates variants inside one process,
  and compare the p10 values.
- **Steady simulation step** (`frame_clock.rs`). The driver releases queued frames in bursts, so the raw frame time
  jumps between 1 and 40 ms while the display is even. The simulation now steps by the recent average and pays
  drift back slowly. Mean change between neighboring steps: 4.8 to 0.45 ms (TOASTER), 15.8 to 0.8 ms (PHOTOREAL).
- **One BRDF evaluation for flashlight and muzzle flash**, and the GGX terms simplified algebraically. Captures
  differ by at most 2/255. PHOTOREAL main pass: 0.3 to 1.3 ms less.
- **Isolated 200 ms GPU stalls** showed up in bursts in some runs, in every mode and even with nothing moving, and
  were absent from 100 s of later runs. They do not follow scene content. The cause was not identified.

- **One frame ahead of the GPU** (`Renderer::acquire`). The driver used to queue frames, block the loop and release
  several at once. The loop now waits for the previous submission and takes the next image right after presenting, so
  input that arrives during the wait reaches the next frame. PHOTOREAL when GPU bound, alternated in one run: p99
  40-42 to 24-26 ms, frame jitter 16-20 to 1.7 ms, same FPS.
- **Fewer interruptions.** Changing the window title blocked the loop for 2 ms, four times per second; now once. The
  loop thread has a higher priority (`os.rs`).
- **PHOTOREAL starts at 60 FPS and drops within seconds** on a frozen scene, as the GPU clock falls (main pass 10 to
  17 ms). Most likely the sustained power limit of the laptop.

Tried without a measurable gain, so not kept: cheaper normals and a material table in the vertex stage, early exits for
full fog, shadow filtering and shadowed sun light, a separate submission for the offscreen passes, DX12 instead of Vulkan, a present queue of 1, and shader modules
without wgpu's runtime checks.

## Depth prepass in PHOTOREAL (2026-12-23)

With the same geometry and a flat color, the main pass of EARTH drops from about 26 to 5 ms: PHOTOREAL is limited by pixel
shading, not by vertices. The instanced meshes now write their depth first, so hidden pixels are not shaded. The
terrain stays out because it is drawn last. Console `omit prepass` turns it off.

UHD 620, 1920x1009, frozen scene, on and off alternated in one run (54 blocks, each against its two neighbors). Change in
main pass time, prepass included:

| Scene | Median | 95% interval |
|---|---|---|
| OPEN SEA | -12.0% | -16.8 to -9.9 |
| LOST VALLEY | -3.0% | -6.1 to -0.6 |
| NEON SQUARE | -2.8% | -8.0 to -1.6 |
| LV-2 | -2.3% | -4.9 to -0.2 |
| EARTH | -1.9% | -8.5 to +2.5 (not conclusive) |

Between 4 and 59 pixels per capture change, where two surfaces share the same depth. The other modes and backends were not timed.

## Grounds that lie over others go first (2026-12-29)

Meshes with terrain chunks are drawn from the last one of the content to the first. A game that lays fine ground over a coarse
one (craters) registers it later, so the coarse one used to be shaded whole and then covered. Console `omit order` goes back.

SNOW TOWN of Wiel RTS with forty craters, LOW, 1280x720, UHD 620, both orders in turns (A B B A) in one process, main pass:

| View | What the craters cost, before | Now |
|---|---|---|
| From above, craters all over the screen (6 blocks) | 19.1 ms (17.8 to 21.6) | 4.8 ms (3.4 to 5.2) |
| From afar (8 blocks) | not conclusive: about 0.8 ms less, with a noise of 2 | |

Without craters nothing changes. In TOASTER and the plain PHOTOREAL, 12 pixels at most change, by 1 or 2 levels of 255.

## Compared with Three.js

Measured on one frame of the real map (UHD 620, 1920x1009, TOASTER, `bench/realmap`): engine 64 FPS, Three.js with
the engine's own shaders, LOD and culling 58 FPS, a typical Three.js scene 39 FPS. The worst frames are longer in the
engine (p99 43 ms against 24 ms). In this static frame most of the gain comes from LOD, culling, cached shadows and
shaders, not from the language. The table explains where the costs differ.

**What that test leaves out.** The frame has the real map and its textures, but no units, physics, AI or animation, so
it is limited by the GPU and hides most of the CPU cost of a game.

- Measured: with 18 allies in a firefight the engine spends 0.14 ms on simulation and 0.84 ms on submission per frame
  (TOASTER, release). The typical Three.js scene already spends 1.9 ms on submission alone, with nothing moving.
- Project author's experience, not measured here: finished Three.js games become much heavier than the Rust engine once
  they have physics, textures and units.
- Expected reason: per-object scene graph work, animation mixers and garbage collection grow with the number of units.
- Still to do: the same firefight in both, with 50, 200 and 500 animated units, physics and AI, comparing CPU time,
  FPS and p99. Until then the size of the gap in a full game is unknown.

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
- **Hi-Z occlusion culling, by default.** The tactical camera looks down on an open arena, so little is occluded.
  In a city there is a lot hidden, and it still does not pay on a UHD 620: see "Occlusion culling on the GPU".
- **Depth prepass in TOASTER.** Not measured. Its pixels are much cheaper, so there is less to save (PHOTOREAL has one, see below).
- **Per-tile light lists.** A 64 px mask of the 12 point lights gave the same image and no gain (+1%, within noise).
- **Clustered or deferred lighting.** There is one sun and two local lights.
- **Threaded simulation.** Useful above roughly 2000 entities; thread wake-ups cost more than the work below that.

## Sources

- Insomniac, [CSM Scrolling](https://advances.realtimerendering.com/s2012/insomniac/Acton-CSM_Scrolling(Siggraph2012).pdf), SIGGRAPH 2012: cached static shadow maps.
- Ignacio Castaño, [Shadow Mapping Summary](https://www.ludicon.com/castano/blog/?p=901): bilinear PCF kernels.
- [`meshopt`](https://docs.rs/crate/meshopt/latest): Rust bindings of meshoptimizer.
- wgpu, [`StagingBelt`](https://docs.rs/crate/wgpu/23.0.1/source/src/util/belt.rs).
- Three.js forum, [WebGPURenderer on many-mesh scenes](https://discourse.threejs.org/t/webgpurenderer-2x-slower-cpu-and-5-10x-slower-first-frame-than-webglrenderer-on-many-mesh-scenes-r183-same-on-both-backends/91904).

## Occlusion culling on the GPU (2026-12-27)

`hiz.rs`, behind `Renderer::set_gpu_culling`, **off by default**. Two passes against a pyramid of depths, with one
multi-draw indirect per group of batches. It needs compute, 6 storage buffers, `MULTI_DRAW_INDIRECT` and
`INDIRECT_FIRST_INSTANCE`; the UHD 620 has them natively on Vulkan. GL and browsers never see it.

- **Nothing goes missing.** Quick sweeps after a cut, nine frames on each of four maps, on against off: TOASTER and
  PHOTOREAL were identical in 72 of 72. With the advanced renderer (MEDIUM), 31 of 36: one frame of BIG CITY changed 10
  pixels at the edge, which TAA then faded. Drawing everything that the second test leaves out changes the same pixels, so
  no object is lost: where two surfaces share a depth, the last one drawn wins, and drawing in halves changes the order.
- **A lot is hidden**: of the instances of BIG CITY, 80 to 98 % from its streets and 63 % from the air; of those of
  TOWN, 60 to 72 % and 14 %. In triangles it is 48 to 61 % in most cameras, since what is seen is near and detailed.
- **It gives back what it costs.** "Ideal" draws only what a test of every pixel finds visible, for free.

GPU time on a UHD 620 at 1280x720, `iter`, BIG CITY frozen, median of 4 turns of 0.6 s in one run, in ms:

| Camera | Mode | Off | Ideal | Hi-Z |
|---|---|---|---|---|
| Street 1 | TOASTER | 6.49 | 5.48 | 6.49 |
| Street 1 | PHOTOREAL | 9.95 | 8.11 | 9.25 |
| Street 2 | TOASTER | 6.35 | 5.42 | 6.42 |
| Street 2 | PHOTOREAL | 8.90 | 7.54 | 8.73 |
| Street 3 | TOASTER | 5.69 | 4.33 | 5.01 |
| Street 3 | PHOTOREAL | 8.35 | 6.66 | 8.46 |
| From the air | TOASTER | 4.87 | 4.33 | 5.04 |
| From the air | PHOTOREAL | 7.37 | 6.80 | 7.67 |

The pyramid, the tests and the split pass cost 0.4 to 1.4 ms, against 0.5 to 1.8 ms that a perfect test would save. It is
worth measuring on a dedicated GPU and with denser scenes. These times leave out the first
test: the whole frame grows 0.1 to 0.2 ms more than they do.

## Advanced renderer (2026-12-25)

`Quality` adds to PHOTOREAL: light from an image of the sky, ambient occlusion with contact shadows, a second static shadow
map, soft shadows, screen-space reflections, height haze, cloud shadows, light shafts, TAA with upscaling, motion blur,
bloom and three tone curves. Plain TOASTER and PHOTOREAL keep their shaders: the new code is behind pipeline constants.

- **Two shaders by distance.** Instances, creatures, characters and terrain blocks beyond `detail_distance` use `FAR`:
  no relief, reflections nor soft shadows. The distance grows with the zoom.
- **Pixels first.** The scene is drawn at `render_scale` and TAA rebuilds the size of the screen. `Governor` lowers the
  resolution to hold `target_fps`, without making new images.
- **TAA**: five color and five depth reads instead of nine and five, and a sharp history only from a scale of 0.85 on. Its
  first version read 9.5 ms, though in a run without frame pacing; now 4.6 ms on a UHD 620 at 1920x1009.
- **Light shafts** at a quarter of the side instead of half: 6.7 to 2.3 ms with 12 steps, 17 to 7 ms with 24.
- Cost by preset: `docs/GRAPHICS.md` of the game.

Ideas from: Jimenez (bloom, bicubic history, multibounce occlusion), McGuire et al. (Scalable Ambient Obscurance),
Narkowicz (ACES), Sobotka and Wrensch (AgX), Khronos (PBR Neutral) and AMD (CAS).
