# PENDING.md — Tareas Pendientes (Wiel Engine, el motor)

> **Regla**: leer este archivo al inicio de cada sesión y actualizarlo al completar o agregar tareas. Lo que es del juego va en el `PENDING.md` de `wiel-rts`.

- [ ] 🟡 **Pase 2D nuevo, `v0.1.9`** (`src/hud.rs`, `assets/font/`): falta probarlo en el navegador y con GL.
- [x] **Renderer avanzado, `v0.1.8`** (`quality.rs`, `post.rs`): calidad configurable de PHOTOREAL. Ver `docs/PERFORMANCE_ARCHITECTURE.md`.
- [ ] 🟡 **Renderer avanzado**: velocidad por objeto para TAA y desenfoque, historia en un formato más chico, y medir en una placa dedicada.
- [ ] 🔴 **Publicar los cuartos tras las ventanas** (rama `feat/window-rooms`) como `v0.1.6`: falta el permiso del autor.
- [x] Cuartos detrás de los vidrios (`MAT_ROOM`), en TOASTER y PHOTOREAL.
- [x] Support automatic opaque triangles from visible static geometry in v0.1.5.
- [x] Include experimental CPU occlusion for opaque rectangles or solid boxes in v0.1.4, with optional frame-time trials.
- [x] Avoid duplicate panel projections and reject visible sphere queries early. Verified with moving views on all axes.
- [ ] Check more adapters before enabling CPU occlusion by default. The web package would need explicit occluder inputs and browser measurements.
- [x] **Licencia**: MIT, desde la versión `v0.1.1`.
- [ ] 🔴 **PHOTOREAL a 60 FPS sostenidos**: en frío llega (GPU ~12 ms); a los pocos segundos la GPU baja de frecuencia y la misma escena cuesta ~19 ms (48 a 51 FPS). Descartado, sin ganancia medible: normales y tabla de materiales más baratas en vértices, salida temprana en niebla total, PCF con salida temprana, sol solo donde no hay sombra. Queda `f16` en shaders (requiere actualizar `wgpu`).
- [x] **Depth prepass en PHOTOREAL** (`v0.1.2`): el pase principal cuesta de 2 a 12 % menos según la escena; no alcanza para 60 FPS sostenidos. Tabla en `docs/PERFORMANCE_ARCHITECTURE.md`.
- [ ] 🟡 **PHOTOREAL, próximas mejoras genéricas**: relieve (POM) más barato (quitarlo ahorra ~13 % en LOST VALLEY, ese es el techo) y texturas de materiales en BC7 (sin medir).
- [ ] 🟡 **Revisar y documentar la API pública** antes de recomendarla a terceros.
- [ ] 🟡 **Probar el backend GL real**: el camino sin copia de profundidad solo se probó forzado sobre Vulkan.
- [ ] 🟡 **Pausas aisladas de 200 ms en la GPU**: aparecieron por ráfagas y no se reprodujeron; si vuelven, medir con `Options::gpu_timing`.
- [x] **wiel3d 0.1.0** (`web/`): el motor como paquete de npm, instalable desde GitHub.
- [ ] 🔴 **Publicar wiel3d en npm**: falta que el autor inicie sesión con su cuenta.
- [x] **Versión `v0.1.2`**: depth prepass y los cambios de wiel3d. `Options` tiene el campo nuevo `lazy`, que el juego agrega en `options()` de `src/main.rs`.
- [x] **Versión `v0.1.3`**: olas y remolinos (`sea.rs`), con dos ópticas del agua a elegir (`Sea::optics`: estándar o las fórmulas de Diaz-Cano). `SceneLook` tiene los campos nuevos `waves` y `sea`: quien actualice agrega `waves: 0.0, sea: None`.
- [ ] 🔴 **wiel3d contra Three.js**: la misma batalla en los dos con 50, 200, 500 y 2.000 unidades animadas, midiendo CPU, FPS y peores cuadros. Publicar todo, también donde gane Three.js.
- [x] **wiel3d: niveles de detalle en la web**: simplificador propio en Rust (`mesh/simplify_web.rs`), con un test que lo compara con `meshopt`.
- [ ] 🟡 **wiel3d: costo por píxel**: en `web/compare`, con los mismos triángulos, Three.js sigue entre 3% y 38% más rápido. Falta averiguar por qué; la pista es que sin luces puntuales quedaban iguales.
- [ ] 🟢 **wiel3d: carga de modelos grandes**: simplificar 62.000 triángulos frena la página unos 0,8 s en la UHD 620. Se podría hacer en un worker.
- [x] **wiel3d 0.2.0**: olas (`scene.waves`, `waveAt`) y niveles de detalle, como release de GitHub.
- [ ] 🟡 **wiel3d: texturas propias** y las de los `.glb`; después animaciones, selección con el mouse y controles de cámara.
- [ ] 🟡 **wiel3d: arranque en WebGL2**: la primera vez tarda entre 5 y 35 s en la UHD 620 con Chrome en Windows, casi todo en compilar shaders. En WebGPU no pasa.
- [ ] 🟢 **wiel3d: tamaño del núcleo WebGL2** (1 MB comprimido, contra 0,3 MB del de WebGPU).
- [ ] 🟢 **Sonido fuera de Windows**.

- [x] Opt-in textureless dielectric glazed ceramic ID 23 with explicit legacy ID compatibility and neutral native validation. See docs/ART_CERAMIC_GLAZE.md.
- [ ] Evaluate ceramic on hardware and adopt only after compatible game engine pin is available.

- [x] Standalone neutral static diffuse light bake tool with conservative reciprocal transport, cached relighting and per-corner radiance export. See tools/neutral-light-bake/README.md.
- [ ] Future neutral architectural viewer: integrate baked diffuse radiance as a separate optional channel, with calibrated direct/specular separation, sparse transport and reference checks. Do not change existing graphics defaults from this pilot.

- [x] Independent neutral baked-radiance wgpu viewer, compact exact indexed corners, fp16 validation and display-only path. One draw per neutral view, no live transport. Next: optional calibrated material/lightmap texture and contact validation; no shared renderer defaults.

- [x] Standalone neutral diffuse photograph viewer: patch-average relight, exact periodic area normalization, linear mip atlas and one indexed native draw. See tools/neutral-light-bake/TEXTURES.md.
- [ ] Optional neutral material optics: physically directional normal response, calibrated separate glossy transport and contact refinement; actual hardware profiling before adoption. No shared renderer default changes.

- [x] Standalone neutral finite-area dielectric reflectance: deterministic directional albedo, reciprocal energy complement, exact angular-domain clipping, tested native compute and adaptive order. See tools/neutral-area-optics/README.md.
- [ ] For any future neutral architectural optical integration, explicitly validate occluded direct transport and separate indirect/specular energy; measure real hardware, filter signed normal distributions and respect geometry/shading horizon decisions. No shared renderer defaults or runtime scene adoption from this witness.

- [x] Opt-in offline neutral angular indirect material response: calibrated diffuse-complement directional moments and one nonemissive glossy response. Two independent cameras; 9 tests; no runtime integration. See `tools/neutral-area-optics/INDIRECT.md`.

- [x] Opt-in neutral textile optics and static adaptive profile: reciprocal Charlie directional response, actual photographed textile swatch and contact-preserving mesh refinement, 11 test groups. No game/runtime changes. See `tools/neutral-textile/README.md`.

- [x] Opt-in neutral architectural plaster: source-scale matched photographic material, five moment and stratified Gaussian NDF approximation, independent holdout, regression/failure documentation, 9 tests. No runtime changes. See `tools/neutral-plaster/README.md`.

- [x] Opt-in neutral paper optics: stable finite-layer diffuse R/T/A, composition and inverse, bounded fiber formation with conserved deposition, 11 tests and matched Cycles lamp controls. No game/runtime changes. See `tools/neutral-paper/README.md`.
