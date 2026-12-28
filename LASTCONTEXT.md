# LASTCONTEXT.md — Latest Context (Wiel Engine)

> **Last updated**: 2026-12-28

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
