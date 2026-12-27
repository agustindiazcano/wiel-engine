# LASTCONTEXT.md — Último Contexto (Wiel Engine, el motor)

> **Última actualización**: 2026-12-24 (ART)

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

## Neutral ceramic material witness
Optional ID23 models opaque dielectric glaze with F0=.04, illustrative roughness .20 and no material texture read. Actual 256-ID compute audit and 12 neutral legacy renders exact except intended reserved ID. No default or game asset assignments. See docs/ART_CERAMIC_GLAZE.md.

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
