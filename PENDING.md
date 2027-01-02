# PENDING.md — Tareas Pendientes (Wiel Engine, el motor)

> **Regla**: leer este archivo al inicio de cada sesión y actualizarlo al completar o agregar tareas. Lo que es del juego va en el `PENDING.md` de `wiel-rts`.

- [x] Add six optical water palettes and per-body optics for analytic water and FFT oceans.
- [x] Resolve opt-in water refraction from current opaque HDR color and guard displaced samples with full-resolution scene depth.
- [ ] Measure the optional opaque copy and refraction pass. Extend underwater exit-ray integration and implement interactive wakes and splashes.
- [x] Water interaction first pass (T1) — add bounded analytic contact rings and procedural rain normals in analytic and FFT water. Use opaque depth to shape refracted shoreline foam. Game captures passed in High and Toaster on Vulkan.
- [x] Verify the bounded-water shoreline history in the High and Toaster game captures on Vulkan.
- [ ] Extend wetness to ocean wave run-up after choosing a surface signal that matches the rendered waves.
- [x] Prototype directional wake normals in the bounded contact buffer. Verify heading and trail in the game HIGH capture.
- [x] Improve shoreline coverage and foam breakup at actual ground intersections. Compare shallow beaches, steep banks and elevated bodies on the analytic and refracted paths.
- [x] Keep live optical and wave updates independent for global and local water. Support separate clarity, reflection and refraction controls and check their response in the blend and refracted paths.
- [x] Visual audit wins (~0–0.2 ms): post-tonemap CAS sharpen, 4-quadrant auto-exposure, 3-way lift/gamma/gain in `apply_grade`, `AgX` default on `LOW+`, 2×2 PCF on `far_shadow_map` + `fs_shafts` up to `130 m`, and synced `cloud_shade()` / `cloud_vol_density()`.
- [x] Full-spectrum water palettes (`AMAZON`, `DARK_RIVER`, `LIGHT_CLAY`, `ABYSSAL` + `WaterPalette::with_rgb_tint`), POM `MAT_SAND` / `MAT_ASPHALT` procedural layers (preserving partial `WTX` overrides), and native `Bc5RgUnorm` upload without CPU decode/BC7 re-encode in `src/textures.rs`.
- [x] Display & quality controls: preset-scaled `Quality::pom_steps` (`8/12/16/24` in `fs_photoreal.wgsl`), `Quality::gamma` (`post.rs`/`post.wgsl`), and `Renderer::set_present_mode` / `set_vsync_mode` (`renderer.rs`).
- [x] Atmosphere, 1 m fog, temporal volumetric clouds, space storms, 64-mesh impostors & indoor portal culling (`AtmosphereFx`, `Renderer::set_atmosphere_fx`, `Renderer::set_indoor_portals`, `RoomPortal`/`PortalCuller`, 5 cloud profiles `Cumulus`/`Stratus`/`Anvil`/`Cirrus`/`ValleyMist`, `cloud_flash`, `Sky::Space` nebula/ion ribbons, animated 3D fBm froxel mist, `MAX_IMPOSTOR_MESHES = 64` / `16384`).
- [x] Glossy interior floors & `<35 m` normal-mapped decals: `MAT_POLISHED_FLOOR` (`29`), `MAT_WOOD_FINE` (`30`) preserving `MAT_COUNT = 19`, `MAX_DECALS = 1024` ring buffer, and `DecalKind::FootprintLeft` / `FootprintRight` (`< 35 m` distance-culled) + `TireTrack`.
- [ ] Support reusable long-swell and wind-wave composition, plus transitions between liquid water, thin ice, floes and frozen surfaces. Reuse instancing, animation and LOD for submerged vegetation and aquatic fauna.
- [ ] Next water stage — tune the directional hull wake prototype and add persistent advected foam, lens droplets and underwater surface exit.
- [ ] Check the other graphics backends and measure water contact cost before adding a simulation grid.

- [ ] Improve shoreline coverage and foam breakup at actual ground intersections. Compare shallow beaches, steep banks and elevated bodies on the analytic and refracted paths.
- [ ] Keep live optical and wave updates independent for global and local water. Support separate clarity, reflection and refraction controls and check their response in the blend and refracted paths.
- [ ] Support reusable long-swell and wind-wave composition, plus transitions between liquid water, thin ice, floes and frozen surfaces. Reuse instancing, animation and LOD for submerged vegetation and aquatic fauna.
- [x] P0 instrumentation in PR #81. Meter logical writes by path with the optional `upload-meter` feature.
- [ ] P3. Compare unchanged and partial buffer writes with full writes in real scenes. Retain only measured improvements.
- [ ] P4/P5. Measure worker imbalance before changing partitioning or concurrency.

- [x] **`wiel_physics` workspace crate (`crates/wiel_physics/`)**: extracted the C17 SIMD kernels (`Scalar`, `SSE2`, `AVX2`) and game-agnostic Rust physics core (`ffi`, `ragdoll::Batch`/`Motion`, `struts::Struts`) into a standalone workspace crate with zero `wgpu`/`winit` dependency, re-exported optionally by `wiel_engine` behind the `physics` and `physics-c-kernels` features (with pure-Rust / `wasm32` fallback).
- [ ] 🟡 **Probar los suelos mezclados de `v0.1.23` en la web y con GL**, y medir el costo de sus bordes en un mapa muy pintado.
- [ ] 🟡 **Pase 2D nuevo, `v0.1.9`** (`src/hud.rs`, `assets/font/`): falta probarlo en el navegador y con GL.
- [x] **Renderer avanzado, `v0.1.8`** (`quality.rs`, `post.rs`): calidad configurable de PHOTOREAL. Ver `docs/PERFORMANCE_ARCHITECTURE.md`.
- [x] **SOTA Graphics Phase 3A (`v0.1.16`, branch `feat/graphics-phase3a`)**: per-object velocity vectors (`Rg16Float` / `prev_model` for static, character, and creature batches feeding SGSR2-TAA and motion blur), 16×16 Stochastic Tile-Based Lighting (SRS up to 128 point lights in an L1-cached `256×2` `Rgba32Float` payload texture), 64×64 LUT branchless LTC Area Lights (`Renderer::push_area_light`), and exponential-depth Froxel Volumetric Fog & Spotlights (`80×45×32` / `160×90×64` with 6-neighbor variance clipping, `Renderer::push_spotlight`).
- [x] **Snow and ice (`v0.1.19`, branch `feat/snow-ice`)**: `MAT_SNOW`, `MAT_ICE` and snow on the rocks (`Renderer::set_snow_cover`).
- [x] **Smoke sheets (`v0.1.18`, branch `feat/smoke-sheets`)**: simulated explosions and fires instead of soft puffs (`Renderer::submit_plume`).
- [x] **SOTA Graphics Phase 3B (`v0.1.17`, branch `feat/graphics-phase3b`)**: compute World GI without RT hardware (16,384-cell 2-cascade spatial-hash radiance cache + quarter-res SDF sphere tracer, outdoor-gated for leak-free interiors), 5-mip Rough SSR with virtual reflection motion vectors, staggered local environment probes (`EnvProbe`), 3-cascade `64×64` GPU JONSWAP/TMA FFT ocean with Jacobian folding whitecaps + smoothed depth-buffer shoreline foam + Snell-dispersed RGB underwater caustics, POM self-shadowing, translucent smoke shadows, grass actor collision + wind in `vs_shadow`, RAM-cached Octahedral Impostors (`Renderer::register_impostor`), projected screen-space decals (`Renderer::push_decal`), compute GPU particles with screen-space depth collision (`Renderer::push_particle_burst`), and `WTX2` BC7/BC5 1K–2K loader/packer (`WTX_FLAG_BC7_BC5`).
- [ ] 🟡 **Advanced renderer**: smaller history target format, Phase 4 (`OVERDRIVE` 8K/CSM/PCSS/ReSTIR shadows, planar water reflections + wakes, FFT Convolution Bloom, Bokeh DOF, TDR-safe dispatch splitting), and dedicated GPU measurements.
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
