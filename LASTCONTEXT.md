# LASTCONTEXT.md — Latest Context (Wiel Engine)

> **Last updated**: 2027-01-02

## Atmosphere, temporal volumetric clouds, indoor portal culling, glossy floors & footprint decals (2027-01-02)

Completed two atomic local commits on `main` (pending author approval before push/tag):
- **`b7613db` (Atmosphere, Fog, Clouds, Impostors & Indoor Portal Culling)**:
  - Added `AtmosphereFx` + `Renderer::set_atmosphere_fx` (zero breaking changes to `SceneLook` for `v0.1.33`), 1 m HL2-style dual-zone fog + animated 3D world-space fBm mist in `froxel.wgsl`/`common.wgsl`, temporal volumetric cloud amortization/reprojection with 5 vertical profiles (`Cumulus`, `Stratus`, `Anvil`, `Cirrus`, `ValleyMist`), internal `cloud_flash` single-scattering glow, and `Sky::Space` procedural nebula + aurora/ion-storm ribbons.
  - Raised `MAX_IMPOSTOR_MESHES` to `64` and `MAX_IMPOSTOR_INSTANCES` to `16384`, and wired `RoomPortal` / `PortalCuller` into `Renderer::set_indoor_portals`.
  - Verified: `cargo check --all-targets` (0 warnings), `occlusion` (9/9 passed), `scene_shaders_validate` (passed).
- **`0ead1f9` (Glossy Interior Floors & `<35 m` Normal-Mapped Footprints/Tire Tracks)**:
  - Added `MAT_POLISHED_FLOOR` (`29`, `POLISHED_FLOOR_LAYER = 24`, roughness `0.08..0.18`) and `MAT_WOOD_FINE` (`30`, `WOOD_FINE_LAYER = 25`, roughness `0.18..0.28`), preserving `MAT_COUNT = 19` and lowering the `fs_photoreal.wgsl` roughness clamp to `0.08`.
  - Raised `MAX_DECALS` to `1024` with ring-buffer wrap, added `DecalKind::FootprintLeft` / `FootprintRight` (early distance-culled `> 35 m` with `28..35 m` fade and analytic recessed boot-tread normals) and upgraded `TireTrack`.
  - Verified: `cargo check --all-targets` (0 warnings), `scene_shaders_validate` + `decals::tests` (passed); note pre-existing PSNR check on `ASPHALT_LAYER` (layer 23, `22.5 dB` vs `24.0 dB`) in `textures::tests::compressed_layers_stay_close`.

## Preset-scaled POM steps, display gamma & live PresentMode (2027-01-02)

Added `Quality::pom_steps` (`0/8/12/16/24` wired to `parallax_occlusion_uv` in `fs_photoreal.wgsl`), `Quality::gamma` (`0.75..=1.35` wired through `post.rs`/`post.wgsl`), and `Renderer::set_present_mode` / `set_vsync_mode` with graceful adapter fallback (`Immediate` -> `Mailbox` -> `Fifo`). Verified via `cargo check --all-targets` and `quality::tests` + `scene_shaders_validate` (3/3 passed).

## Visual audit wins, full-spectrum water & POM/BC5 textures (2027-01-02)

Implemented the low-cost visual audit wins and next-phase water/material updates while preserving all local water optics/shoreline/contact work:
- **Post-processing & quality (`src/shaders/post.wgsl`, `src/post.rs`, `src/renderer.rs`, `src/quality.rs`)**: moved CAS sharpen after tonemap in perceptual space, replaced 1-texel auto-exposure with a 4-quadrant average, added 3-way lift/gamma/gain in `apply_grade`, bound `far_shadow_map` (`@binding(9)`) + `far_light_view_proj` in `fs_shafts` up to 130 m, and enabled `Tonemap::Agx` by default in `Quality::low()` (inherited by `LOW+`; classic modes remain `Aces`).
- **Shadows & clouds (`src/shaders/fs_photoreal.wgsl`, `common.wgsl`, `sky.wgsl`)**: upgraded `far_shadow_map` in `sunlight()` to 2×2 PCF and shared `cloud_vol_density()` in `common.wgsl` so `cloud_shade()` matches visible 3D Nubis3 clouds.
- **Water & PBR materials (`src/ocean.rs`, `src/types.rs`, `src/textures.rs`)**: added `WaterPalette::AMAZON`, `DARK_RIVER`, `LIGHT_CLAY`, `ABYSSAL`, and `with_rgb_tint()`; added `MAT_SAND` (`27`, `SAND_LAYER`) and `MAT_ASPHALT` (`28`, `ASPHALT_LAYER`) with POM heightfields and self-shadowing (preserving `MAT_COUNT = 19` and partial `WTX` pack overrides); and enabled native `Bc5RgUnorm` upload for `WTX_FLAG_BC7_BC5` without CPU decode/BC7 re-encode.
- **Verification**: `cargo check --all-targets` and 7/7 focused tests (`scene_shaders_validate`, `quality::tests`, `textures::tests` including native BC5 upload roundtrip) passed, plus Wiel RTS Vulkan High/Toaster tours on Intel UHD Graphics 620. Changes remain local pending author approval.

## Live water controls & shoreline breakup (2027-01-02)

Added `WaterPalette::reflection` and `WaterPalette::with_controls(clarity, reflection, refraction)` (packing reflection in `optics.foam.w` with zero uniform layout growth) plus `Renderer::submit_water_body_styled` for per-body ripple/wave scaling (`shore.z`). Softened the shoreline contact edge in `water_refraction.wgsl` (fading shallow ground intersections cleanly instead of drawing an unfeathered reflection rim), broke up shoreline foam into sparse world-space patches across `common.wgsl`, `water_refraction.wgsl`, and `water_fft.wgsl`, and extended noise-modulated `shore_wetness` to both bounded lakes and the global sea. Verified via `cargo check --all-targets` and Wiel RTS High/Toaster Vulkan tours.

## Shoreline and water authoring requirements (2027-01-02)

Recorded renderer requirements for softer shoreline coverage and broken-up foam, independently adjustable reflection and transmission, live wave and optics updates, and reusable support for large swell and mixed ice and liquid surfaces. Game-side editor workflows, habitat presets and aquatic species are tracked in the game plan. This was a documentation update.

## Falling water contacts and drying shorelines (2027-01-01)

Bounded water bodies can submit a coast with a retained high-water level and decaying wetness. The shared surface mask applies within the body footprint and modulates the terrain material in High and Toaster. A focused Rust test passed for rising water, the hold interval, decay and full drying. The fixed-camera lake tour captured the effect in High and Toaster on Vulkan. Directional hull contacts share the ring buffer and bend the existing water normal along two arms trailing the hull course. The game High capture and four aligned contacts verified the prototype on OPEN SEA. The engine workspace all-targets check, focused shore test, game all-targets check and iter build passed locally. Ocean wave run-up, lens droplets, persistent foam and underwater exit rays are separate follow-ups.

## Water contact preview (2027-01-01)

The shared water shader adds procedural rain ring normals and consumes up to 16 expanding contacts per frame. Contacts resolve to the submitted body by elevation and footprint. The refracted foam band uses depth normal to the water surface. The game supplies rain intensity and contact positions using the local Cargo patch. The game all-targets check and iter build passed, and the two-lake game tour captured both High and Toaster on Intel UHD 620 with Vulkan. Other backends, GPU timing, persistent wakes, wet banks, lens droplets and underwater exit rays remain open.

## Water optics and refraction (2027-01-01)

`OceanConfig::palette` sets global ocean optics independently of the wave spectrum. `Renderer::submit_water_body` assigns a circular surface its own elevation, footprint and palette, including on the analytic path. Legacy optics remain the default. High and Ultra can sample a current-frame HDR snapshot and read-only opaque depth for opt-in palettes. OpenGL and the classic modes use the premultiplied blend path.

The all-targets check and WGSL layout validation passed. A Vulkan headless smoke test covered analytic refraction, FFT refraction, the blend fallback, and resizing the color and depth inputs. The tag remains unchanged.

## Shared-memory profiling (2026-12-31)

PR #81 adds thread-local upload counters. The reset and accounting test passed with `upload-meter`. No renderer policy, engine tag or game dependency changed. The workspace lockfile recorded 0.1.29 at HEAD and now matches 0.1.33.

## Standalone `wiel_physics` workspace crate (`crates/wiel_physics/`)
- Added `crates/wiel_physics` to the Cargo workspace of `wiel-engine` (`members = ["web", "crates/wiel_physics"]`), housing the C17 SIMD kernels (`csrc/`, compiled for `Scalar`, `SSE2`, and `AVX2` on x86_64 native targets and skipped automatically on `wasm32`), safe FFI wrapper (`ffi.rs`), 8-wide SoA ragdoll batch layout (`ragdoll.rs`), and structural support graph (`struts.rs`, including zero-alloc `hold_into` + pure-Rust fallback).
- `wiel_physics` depends only on `glam` (and optional `cc` for `c-kernels`), with zero dependency on `wgpu`/`winit`.
- `wiel_engine` optionally re-exports it as `wiel_engine::physics` behind `features = ["physics"]` and `features = ["physics-c-kernels"]`, with compile-time assertions guaranteeing `MAX_WAVES` and `MAX_WHIRLPOOLS` match `sea.rs`.

## Impostors only when they look small (`v0.1.28`, branch `fix/impostor-size`)
- The distance of `register_impostor` was the only rule, so a tree 130 pixels tall was drawn with a picture of 32. `try_submit` now also asks its size on the screen: the picture is stretched 1.25 times at most (`MOST_STRETCH`), and until then the mesh is drawn. It counts the resolution and the zoom.
- The tint of the instance reaches the picture: it was always white. The empty texels around the mesh no longer darken its borders.
- Seen on the pines of SNOW TOWN in HIGH: the same as without impostors. Not measured: what drawing more meshes costs on maps with many trees.

## Grounds that lie over others go first (`v0.1.25`, branch `perf/ground-order`)
- Meshes with terrain chunks are drawn from the last to the first (`Renderer::render`), so what a fine ground covers is not shaded. `omit order` turns it off. Register what lies over a ground after it. Numbers in `docs/PERFORMANCE_ARCHITECTURE.md`.

## The shine of the soil no longer draws its tiles (`v0.1.24`, branch `fix/ground-shine`)
- What still repeated on the grass was not its color: the polished patches in its roughness reflected the sun. `calm` (TOASTER) and `surface` (PHOTOREAL) fade them into matte, only for `MAT_TERRAIN`. Ice, rock and concrete keep their shine.
- Main pass p50 on EARTH OUTPOST (UHD 620, 1280x720), `v0.1.23` / a copy of it / this: PHOTOREAL 14.4 / 15.8 / 14.4 ms, TOASTER 7.8 / 7.8 / 7.6. HIGH was not measured well: another program was using the PC.

## Grounds that mix, textures that do not repeat, frames apart (`v0.1.23`, branch `feat/ground-blend`)
- `Vertex::ground` makes the vertices of a ground of up to five materials (`GROUND_MATERIALS`): ids from 32 on are pairs, and the part id, under 0, is the share of the second. `ground_mix` in `common.wgsl` picks two materials per pixel with a border that wanders, so triangles no longer show. Each border reads one more texture (two in PHOTOREAL); the rest reads the same as before.
- A part id under 0 also means a window with a room: `vs_main` tells them apart by the material.
- `copies` and `texels_apart` in `fs_photoreal.wgsl`: with hex-tiling on in the preset, soil and rock use two copies of the texture moved at random along bands, for color and relief. The plain PHOTOREAL reads one: two cost 2.9 ms there. `quiet` (PHOTOREAL) and `calm` (TOASTER) fade the tiles with the distance in every mode, without another read.
- Cost, old, a copy of old, and new shaders in turns on EARTH OUTPOST (UHD 620, 1280x720, quiet PC), main pass p50: PHOTOREAL 15.6 / 14.1 / 14.4 ms, TOASTER 7.6 / 7.7 / 7.8, HIGH 15.9 / 16.0 / 16.3. The borders of a painted map have not been measured alone on a quiet PC.
- `Renderer::draw_apart`: frames that go to an image of their own while the window keeps its picture.

## Ground that changes while playing (`v0.1.22`, branch `feat/live-ground`)
- `Renderer::write_vertices` writes vertices over those of a mesh already on the GPU, without sending the whole list again. Indices, levels of detail and cached occluders stay, so it is for grounds and pools of triangles, not for props.
- `Renderer::shape_chunk` gives a terrain chunk its new box and can draw it at full detail from any distance, since the simpler levels skip vertices.
- `set_meshes` brings the original back. The box of the whole mesh only grows until then.

## Smoke seen from above (`v0.1.21`, branch `feat/smoke-above`)
- A sheet can hold pictures taken from above: the third number of the second `vec4` of a frame is 1. Those always face the camera, move toward it so that they do not sink into the ground, and are not cut at the foot. The game chooses which ones to submit.
- `FRAMES` is 192 and `MAX_PLUMES` 160.

## Longer smoke sheets (`v0.1.20`, branch `feat/smoke-kinds`)
- `SmokeSheet` reads `WSM2`: the header also says the rows of 8 frames, up to 16 (128 frames), so a sheet can hold several kinds of explosion. `WSM1` is no longer read. `SMOKE_ROWS` tells the shader how tall the sheet is.
- Without BC7 the pictures are decoded square by square; that path has not been run with a tall sheet.

## Snow and ice (`v0.1.19`, branch `feat/snow-ice`)
- `MAT_SNOW` (25) and `MAT_ICE` (26), with two texture layers made by code (`SNOW_LAYER`, `ICE_LAYER`), and `Quality::snow_ice`, on from `low()` up. TOASTER and the plain PHOTOREAL draw both as `MAT_PLAIN`.
- `cold_surface` in `fs_photoreal.wgsl`: one relief texture read at 37, 5.9 and 1.3 m, each skipped once the pixel is too large for it; light past the edge of the shade, glints whose cells grow with the pixel, and ice read at the surface and at two depths. `Renderer::set_snow_cover` puts snow on `MAT_ROCK`.
- `shade` is now called once in `fs_main`. The first compilation by the driver of the UHD 620 went from 39 to 31 s (it was 60 s with more calls).
- The measurements are in `LASTCONTEXT.md` of `wiel-rts`.

## Smoke sheets (`v0.1.18`, branch `feat/smoke-sheets`)
- `src/smoke.rs` and `src/shaders/smoke.wgsl`: explosions and fires simulated beforehand, one quad per plume, lit from six sides, with motion between frames. `Renderer::set_smoke_sheet`, `draws_plumes` and `submit_plume`; `Quality::smoke_sheets`, on from `low()` up. Plumes are sorted among the soft sprites.
- Without BC7 the pictures are opened on the CPU at half the size.
- The sheet is made by `tools/smoke-lab` of `wiel-rts`, which also has the measurements. Only tried on the UHD 620.

## SOTA Graphics Phase 3B (`v0.1.17`, branch `feat/graphics-phase3b`)
- **World-space GI without RT cores, Rough SSR, and Local Environment Probes (`src/gi.rs`, `src/shaders/gi_world.wgsl`, `src/post.rs`, `src/shaders/post.wgsl`, `src/lights.rs`, `src/shaders/fs_photoreal.wgsl`, `src/quality.rs`)**:
  - **World GI (`Quality::world_gi`)**: 16,384-cell 2-cascade spatial-hash radiance cache (`cs_gi_inject`) + quarter-res 2-ray×4-step SDF sphere tracer (`cs_gi_trace`) against up to 32 `GiOccluder` boxes (auto-populated from large static props + `Renderer::push_gi_occluder`), bilaterally upsampled and merged into `screen_gi` (`@binding(13)` in `occlusion_blur`, zero extra bindings in `scene_bgl`). Outdoor-gated (`sun_color == 0`) so dark underground interiors stay leak-free and unwashed.
  - **Rough SSR (`Quality::rough_ssr`)**: 5-mip `history` pyramid (`fs_history_down`) sampled by roughness cone angle up to roughness `0.78` with virtual reflection motion vectors for specular hit stability.
  - **Staggered local environment probes (`Quality::local_probes`, `Renderer::push_env_probe`)**: up to 8 `EnvProbe`s packed into expanded `light_data` row 2 (texels `0..31`, `256×3` `Rgba32Float`), refreshing one probe per frame as a smooth fallback when SSR misses off-screen.
- **SOTA Ocean: JONSWAP/TMA FFT + Jacobian/Shoreline Foam + RGB Caustics (`src/ocean.rs`, `src/shaders/ocean_fft.wgsl`, `src/shaders/water_fft.wgsl`, `src/shaders/common.wgsl`)**:
  - 3-cascade `64×64` radix-2 workgroup shared-memory GPU IFFT (`PATCH_SIZES = [140, 34, 9]` m, 8 real fields in 4 complex channels) driven by JONSWAP deep-water and TMA finite-depth shoaling spectra (`OceanConfig::open_sea()`, `coastal_shoaling()`, `calm_beach()`), `Renderer::set_ocean_config`.
  - Jacobian folding whitecaps (`det(J) < 0`) with temporal persistence, 2×2-smoothed depth-buffer shoreline foam (free of `half_depth` min/max checkerboard artifacts), and Snell-dispersed chromatic RGB underwater caustics (`caustics_rgb` in `common.wgsl::submerge`).
  - Preserves `TOASTER`, `PHOTOREAL (CLASSIC)`, `ULTRA (CLASSIC)`, and `WATER LAB` (`Optics::Golden` / `Sapito`) 100%.
- **Materials, Foliage, Impostors, Decals, GPU Particles & `WTX2` 1K–2K (`src/impostors.rs`, `src/decals.rs`, `src/particles.rs`, `src/textures.rs`, `src/shaders/vs_static.wgsl`, `src/shaders/fs_photoreal.wgsl`, `src/shaders/common.wgsl`)**:
  - **POM self-shadowing (`Quality::pom_self_shadow`)** and **translucent smoke shadows (`Quality::smoke_shadows`)** packing up to 16 dense smoke sprites into `light_data` row 2 (texels `32..63`).
  - **Grass actor collision + wind in `vs_shadow` (`Quality::grass_collision`)**: unrolled 4-at-a-time over `scene.capsules[0..16]`.
  - **RAM-cached Octahedral Impostors (`Quality::octahedral_impostors`, `Renderer::register_impostor`)**: pure-Rust 8×8 hemi-octahedral CPU atlas baker cached in RAM with instanced billboard drawing (zero extra `scene_bgl` textures; dedicated `@group(1)`).
  - **Projected Screen-Space Decals (`Quality::decals`, `Renderer::push_decal`)**: `DecalKind::{BulletHole, Scorch, Crater, Blood, Acid}` with arena vertex/index rebind immediately after draw so subsequent water passes stay bound cleanly.
  - **Compute GPU Particles (`Quality::gpu_particles`, `Renderer::push_particle_burst`)**: 4,096-particle ring buffer with compute simulation and screen-space depth collision bounce.
  - **`WTX2` BC7/BC5 1K–2K (`src/textures.rs`)**: added `WTX_FLAG_BC7_BC5 = 4`, `decode_bc5`, `TexturePack::pack_wtx2`, and roundtrip unit test.
  - **Compute capability limits (`src/lights.rs`)**: `compute_capable` & `merge_limits` request `max_storage_textures_per_shader_stage >= 2`, `max_storage_buffers_per_shader_stage >= 2`, `max_compute_workgroup_storage_size >= 4096`, `max_compute_workgroup_size_x/y >= 64`, and sampled textures up to adapter limits while keeping WebGL2 `@group(0)` <= 16 sampled textures.
- **Verified**: `cargo check --all-targets` (0 warnings), 90/90 unit tests (including naga WGSL validation of every Phase 3B shader), `cargo check -p wiel3d --target wasm32-unknown-unknown` (empty `RUSTFLAGS`), and 7-map headless Vulkan captures + `--gpu-timing` on Intel UHD Graphics 620.

## SOTA Graphics Phase 3A (`v0.1.16`, branch `feat/graphics-phase3a`)
- **Per-object velocity vectors (`src/post.rs`, `src/characters.rs`, `src/renderer.rs`, `src/shaders/velocity_*.wgsl`)**:
  - Added `Quality::object_velocity` (off in `TOASTER`, `PHOTOREAL (CLASSIC)`, and `ULTRA (CLASSIC)`; on in `LOW`..`OVERDRIVE`) and pooled `Rg16Float` screen-space velocity target writing per-object delta UV (`obj_old_uv - cam_old_uv`) with `@invariant` depth match (`LessEqual`, no depth write) so static pixels remain `(0, 0)` and `InstanceRaw` stays 56 B.
  - Added `Renderer::submit_moving`, `Renderer::submit_character_moving`, and `Renderer::submit_creature_moving`, plus `Rig::velocity_module` validated in `Rig::validate`.
  - Wired 5-tap nearest-depth dilated velocity lookup and moving-edge variance tightening into SGSR2-TAA (`fs_resolve`) and per-object motion blur (`fs_composite`).
- **Scalable local lighting (`src/lights.rs`, `src/shaders/lights_tile.wgsl`, `src/shaders/froxel.wgsl`, `src/shaders/common.wgsl`, `src/shaders/fs_photoreal.wgsl`)**:
  - **16×16 Stochastic Tile-Based Lighting (SRS)**: computes per-tile bitmasks for up to 128 point lights, 24 LTC area lights, and 16 spotlights; exact GGX evaluation up to `Quality::srs_lights` budget and stratified 4-reservoir scalar-register SRS above budget (O(1) cost per pixel). Classic 12-light path preserved for `TOASTER`, `PHOTOREAL (CLASSIC)`, `ULTRA (CLASSIC)`, `FAR`, and WebGL2.
  - **64×64 LTC Area Lights (`Renderer::push_area_light`)**: lazily generated 64×64×2 `Rgba16Float` GGX LTC LUT with branchless C1-continuous horizon-clamped sphere-proxy form factor (zero local arrays / polygon-clip branches for high iGPU SIMD occupancy).
  - **Froxel Volumetric Fog & Spotlights (`Renderer::push_spotlight`, `FroxelMode::Off|Low|High`)**: exponential-depth 3D grid (`80×45×32` on `HIGH`, `160×90×64` on `ULTRA`/`OVERDRIVE`) with tile-culled light injection, 6-neighbor variance-clipped temporal reprojection, analytical Beer-Lambert integration, and near-plane guard preventing solid surface/interior washout.
  - **iGPU L1 data texture optimization**: moved packed light payloads out of a 6.7 KB dynamic-indexed uniform buffer into a 64 B header uniform + `256×2` `Rgba32Float` L1-cached data texture (`@binding(18)`), delivering a 3.0×–7.8× speedup on Intel UHD Graphics 620 Vulkan (`GRAPHICS LAB` 64+ lights: `483.8 -> 82.7 ms` `HIGH`, `752.1 -> 96.8 ms` `ULTRA`; `NEON SQUARE`: `292.9 -> 83.0 ms` `HIGH`, `15.6 ms` classic parity).
- **Verified**: `cargo check --all-targets` (0 warnings), 81/81 unit tests (including WGSL validation of all shaders and LTC LUT bounds), and `cargo check -p wiel3d --target wasm32-unknown-unknown` (empty `RUSTFLAGS`).

## Pase 2D nuevo (2026-12-26, versión `v0.1.9`)
- `src/hud.rs`: rectángulos redondeados, bordes, degradados, brillos y 18 íconos, además del `submit_hud_rect` de siempre. Todo sigue saliendo en 1 draw call.
- `src/font.rs` usa Rajdhani (licencia OFL, en `assets/font/OFL.txt`) desde un atlas de distancias, `assets/font/hud.sdf` (182 KB). Se genera con `tools/font/bake.py`, que también escribe `src/hud/glyphs.rs`: no editarlo a mano.
- Las letras ya no miden todas lo mismo: medir con `measure_width` y cortar con `fit`. Ninguno de los 967 textos medidos del juego quedó más ancho que antes.
- `HudVertex` pasó de 12 a 16 bytes.

## Renderer avanzado (2026-12-25, versión `v0.1.8`)
- `Renderer::set_quality(Quality)`: con `advanced: false` (por defecto) TOASTER y PHOTOREAL siguen su camino de siempre. Con `true`, PHOTOREAL usa pipelines con las constantes `FX` y `FAR` de `common.wgsl`, que se compilan la primera vez.
- Orden del cuadro: imagen del cielo, sombras cercanas y lejanas, profundidad, oclusión y contacto, escena, rayos de luz, TAA, bloom y composición.
- `Lighting::photographic` cambia la luz del mapa: más sol, menos relleno y aire más limpio. Sin eso la imagen salía lavada.
- El grupo de recursos simple no lee `post.sky`: se usa mientras se dibuja esa imagen.
- Sin ventana, `render` espera al cuadro anterior: antes los cuadros se acumulaban y `gpu_ms` mezclaba pruebas seguidas.
- `Renderer::finish` antes de salir: el driver Vulkan de Intel falla a veces al destruir los recursos.
- 45 tests pasan y wiel3d compila para wasm32. No se probó en el navegador ni con GL.

## Cuartos detrás de las ventanas (2026-12-24, rama `feat/window-rooms`, sin publicar)
- `room_color` y `room_light` en `common.wgsl` dibujan paredes, puerta, muebles y lámpara siguiendo la mirada dentro de una caja. No usan texturas ni geometría.
- `vs_static.wgsl` reconoce los vidrios por el número de parte negativo (`Vertex::room_part` en `types.rs`). El vértice no creció. Las mallas que no lo usan se ven igual.
- Costo sobre una escena urbana en una UHD 620, comparado con `abshaders` en TOASTER: 7,42 contra 7,46 ms y 7,67 contra 7,46 ms. No hay diferencia medible.
- 38 tests nativos pasan. No se probó en el navegador ni con el backend GL.

## Engine v0.1.6

- Rooms behind marked window panes (pull request #17).
- PHOTOREAL only: leaves with their own texture layer (`CUTICLE_LAYER`) and light through them (#20, corrected), and clouds with lit edges by day and at sunset (#22). TOASTER draws both as before.
- The leaves and the sky were timed only on a software rasterizer, within the noise. Measure them on the UHD 620 with `sandbox/bench_art_shaders.txt` of the game.

## Engine v0.1.5

Call `use_static_occluders(true)` before `begin_frame` to feed the CPU visibility grid from subsequent visible static draws. The grid tests later submissions only. Up to eight large triangles per mesh LOD are cached at upload and up to 256 triangles are processed per active view. Water, wind deformation, terrain chunks and back faces are excluded. Applications with manually curated panels can leave automatic surfaces off. Native checks and 37 tests passed.

## Engine v0.1.4

CPU visibility testing is opt-in. The renderer defaults to disabled. The web package keeps its existing API and version.

## Moving camera occlusion (2026-12-24, commit `bf09dd6`)

- Planar occluders now use four distinct corners and edges. Solid boxes still use eight corners. The nearest covered depth and one center cell reject visible candidates before computing their screen rectangle. Full rectangle coverage is still required to hide anything.
- A regression test compares the planar and box grids exactly for 25 camera positions on each axis. All 36 native tests passed.
- Local release microbenchmark against `c4982fd` alternated evaluation order for 1,600 moving views per case with 2,000 spheres each. All 6.4 million results agreed. Median grid construction and queries went from 129.7 to 87.7 microseconds with 8 panels and from 277.6 to 256.3 with 160 panels. These synthetic samples measure CPU work only.

## CPU visibility tests (2026-12-24, local branch `feat/cpu-assist`)

- Call `Renderer::set_cpu_assist(Some(true), ms)` before `begin_frame` to enable, `Some(false)` to disable (default), or `None` for adaptive mode using the previous real frame duration in milliseconds.
- Call `occluder(min, max)` after `begin_frame` and before the affected submissions. Supply only guaranteed opaque geometry in the current view. A rectangle may have one zero extent. The grid assumes standard forward depth. Keep bounding spheres conservative. Shadow caster selection is independent.
- Read `cpu_assist_active()` and `occluded_instances()` after rendering. The grid uses 96 by 54 cells and is cleared between active views. AUTO compares median elapsed time over two 21-sample windows, excluding five startup frames each.
- Native all-target check and 35 tests passed. The shared renderer also checked for wasm32 via wiel3d. No browser API change or package publication.

## Forma del mar (2026-12-23, versión `v0.1.3`, rama `feat/sea-shape`)
- `src/sea.rs`: `Sea` tiene hasta 8 olas y 2 remolinos. `Sea::surface` da altura y pendiente con la misma fórmula que `waves` en `common.wgsl`: si cambia una, cambia la otra.
- `Sea::hooke` y `silk` cambian la forma de la ola (`profile` y `crests`), y `Sea::optics` la óptica: `golden_surface` y `light_brake` en `common.wgsl`, portadas de la demo del autor. En `Standard` el shader sigue el camino de siempre.
- `SceneLook::sea` reemplaza a `waves`. Con `sea: None`, `waves` se convierte en las cuatro olas de siempre (`Sea::swell`).
- Espuma nueva en olas empinadas y en los brazos de los remolinos.
- Con el mar plano, los nueve mapas de wiel-rts dan capturas idénticas a las de `v0.1.2`. No se miraron las demos de `web/` en un navegador.

## Depth prepass en PHOTOREAL (2026-12-23, versión `v0.1.2`)
- Las mallas instanciadas escriben primero su profundidad (`Stage::DepthPrepass` en `renderer.rs`). TOASTER no cambia. `omit prepass` lo apaga para medir.
- Mejora de 2 a 12 % en el pase principal; en EARTH no es concluyente. Probado solo en Vulkan.
- Para medir en la UHD 620: alternar en una misma corrida y comparar cada bloque con sus vecinos. Un control idéntico a la base llegó a diferir 6 %.

## Motor y juego en repositorios separados (2026-12-23)
- Este repo quedó solo con la librería `wiel_engine`. El juego vive en https://github.com/agustindiazcano/wiel-rts y usa la etiqueta `v0.1.1`, la primera con licencia (MIT).
- El motor se llamaba Toaster Engine (`toaster_engine`). `TOASTER` sigue siendo el modo gráfico rápido.
- El historial del juego anterior a la separación está en este repo: `git log -- game src/game`.
- `bench/realmap`, que mide el juego contra Three.js, se mudó al juego.

## wiel3d, el motor para la web (2026-12-23)
- `web/` compila el motor a WASM con una API corta en JavaScript. Dos núcleos: WebGPU y WebGL2; cada navegador baja solo el suyo.
- Probado instalado en un proyecto vacío con Vite 7 y TypeScript, y en Chrome 159 sobre una UHD 620. No se probó en Firefox, Safari ni celulares.
- Cambios en el motor: `Renderer::with_surface`, `Renderer::set_meshes`, `Options::lazy`, vista sRGB para los canvas y `mesh/simplify_web.rs` en lugar de `meshopt`.

## El mismo mar en Wiel y en Three.js (2026-12-23, rama `feat/sea-compare`)
- `web/compare`: una física y una escena, dos motores y un botón. Three.js 0.188 con WebGPU, instancias compactas, descarte, niveles de detalle, orden de cerca a lejos y las mismas fórmulas de luz en TSL.
- `mesh/simplify_web.rs` simplifica las mallas en la web con errores casi iguales a los de `meshopt`. Con 3.000 objetos, Wiel pasó de 1.637.000 a 367.000 triángulos.
- Three.js recibió la misma tolerancia de error (1,5 píxeles), un nivel más de pelotas y un cubo para las cajas lejanas: 329.000 triángulos.
- Con eso (UHD 620, 1280 × 720, tres corridas) el cuadro de Wiel tarda 12 a 17% más con 300 objetos, 24 a 38% con 1.000 y 3 a 23% con 3.000. Wiel usa menos CPU.
- Motor: `SceneLook::waves` mueve la superficie del mar, las luces puntuales se reflejan en ella y sus bucles leen posiciones fijas del uniforme. wiel3d dibuja de cerca a lejos.

## Últimos cambios del motor (2026-12-22)
- `Content` registra mallas, rigs, criaturas y personajes; `SceneLook` trae luz, cielo y vista; `Options` reemplaza la lectura de argumentos.
- `submit_sprite`: humo, fuego y halos suaves. `View`: vista térmica y visión nocturna.
- `CharacterFiles::recolored` cambia los colores de una textura BC1 sin decodificarla.
- Presentación pareja: la CPU va como máximo un cuadro por delante de la GPU (`Renderer::acquire`).
- Los docs de rendimiento citan mapas y rutas de cuando el juego estaba acá.

## Siguiente paso
- Revisar la API pública (ver `PENDING.md`).

## Neutral static diffuse transport study (2026-12-26)
- Offline tools/neutral-light-bake: bounded cosine BVH trace, reciprocal conservative exchange, explicit unresolved power, normalized RGB solve, cached geometry relight and scene-bound corner radiance. Eight tests and Blender neutral fixture/gallery exercised; no engine shader, runtime or default change. Reference comparison and limitations documented in the tool README.

## Neutral baked-radiance viewer (2026-12-26)
- Related to static diffuse bake PR: native standalone example reads scene-bound NLB1 mesh, exact indexed corners, half-float radiance, correct front/back, HDR audit or display-only. Actual neutral gallery 72.32% fewer vertex/index bytes; software native/CPU image controls, independent QA, no real GPU FPS or game integration. Reproduction and limits in tools/neutral-light-bake/README.md.

## Neutral photographic diffuse material witness (2026-12-26)
- Standalone normalized metric UV and linear mip atlas viewer, opt-in only. Photographic wood/carpet visually better than matte; 4× anisotropy reduced native 2× reference sampling error across four views, preserves material-group reflectance and uses cached patch transport. Independent Cycles/visual review. Not photoreal, shared-renderer integration or hardware FPS. See tools/neutral-light-bake/TEXTURES.md.

## Neutral unoccluded rectangular light dielectric optics (2026-12-26)
- Standalone NumPy reference and native wgpu compute, clustered exact GGX directional albedo table, reduced reciprocal diffuse complement, physical rectangle solid angle, exact angular-half-plane/Duffy quadrature and empirically gated adaptive tiers. Independent white furnace, rotated/translated, peak-aligned, clipped, millimetre/large-coordinate, real stone/wood source and Cycles direct specular controls. No scene occlusion, indirect glossy or game/main/default changes. Only software compute evidence. See tools/neutral-area-optics/README.md.

### Offline neutral indirect material response
Two camera witnesses of a fixed decorative room, same geometry/exposure, nonfloor pixels unchanged. Matched matte to hybrid coated floor raw reference RMSE improved 40.58% and 16.65%; compressed angular evaluation stage 5.68× CPU with .04774% additional relative L2 on actual paired samples. Nine tests and independent visual/numerical review; no GPU FPS claim or runtime integration. See `tools/neutral-area-optics/INDIRECT.md`.

### Neutral textile and sampled profile witness
Exact projected-area Charlie sheen with conservative numerical budget; independently validated angular table. Same static decorative cushion and physical source maps, 14,080→7,488 triangles, unchanged overall appearance in two actual Cycles controls. Repeat seed confirms texture detail (correlation .899/.879 vs matte .058). 11 tests passed. The additional volumetric sheen in Cycles is subtle; no photoreal, GPU or production claim. See `tools/neutral-textile/README.md`.

### Neutral architectural plaster and NDF filtering
Actual CC0 plaster with matched standard/raking Cycles controls; directional normal relief clear only under grazing, no displacement. Independent holdout beige NDF near mirror error 7.59/7.46%→.84/.87% with covariance; white single Gaussian regresses, stratified two bins correct aggregate but some individual cases remain worse than mean-only. Temporal residual measurement is NDF-only; no full BRDF, GPU or production claim. 9 tests and 11 renders. See `tools/neutral-plaster/README.md`.

### Neutral paper optics and lampshade witness
Actual finite-layer two-flux model validated against independent ODE/expm, reciprocal stacks, inverse and 100k extreme passivity controls. LUT slower than exact and rejected; existing bincount 13–14% less deposition time. Actual CC0 appearance and synthetic passive R/T maps, matched opaque/on/off lampshade demonstrates diffuse transmission, constant-vs-field macro visually inconclusive, no calibrated scattering/BRDF or production claim. 11 tests. See `tools/neutral-paper/README.md`.
