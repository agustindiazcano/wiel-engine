# AGENTS.md — Wiel Engine (el MOTOR)

> **Este repositorio es el motor, no el juego.** El juego es [Wiel RTS](https://github.com/agustindiazcano/wiel-rts) (nombre clave) y usa este motor como dependencia.

| | Motor: `wiel-engine` (acá) | Juego: `wiel-rts` |
|---|---|---|
| Qué es | Librería Rust `wiel_engine` | Ejecutable `wiel_rts` |
| Qué va | Render, shaders, luces, sombras, LOD, constructor de mallas, importador glTF, cámara, entrada, audio, partículas | Mapas, modelos, enemigos, armas, vehículos, cinemáticas, menús, sonidos, sandbox |
| Regla | No puede nombrar mapas, unidades ni reglas de un juego | No modifica el motor: pide el cambio acá |

**Cómo decidir dónde va un cambio**: si le serviría a otro juego distinto, va en el motor. Si no, va en el juego.

**Cómo llega un cambio del motor al juego**: se sube acá, se sube la versión en `Cargo.toml`, se crea la etiqueta (por ejemplo `v0.1.2`) y el juego actualiza `tag` en su `Cargo.toml`. Para probar los dos juntos sin publicar, ver "Trabajar con el motor local" en el `AGENTS.md` del juego.

## Protocolo Obligatorio de Inicio y Cierre de Sesión
1. **Al iniciar CUALQUIER sesión**: leer [PENDING.md](PENDING.md) y [LASTCONTEXT.md](LASTCONTEXT.md) antes de planificar o tocar código.
2. **Al cerrar un hito o sesión**: actualizar los dos.

## Contexto
**Wiel Engine** es un motor gráfico 3D en Rust + WGSL (`wgpu`) con dos objetivos:
- **Velocidad en PCs de bajos recursos ("tostadoras")**: diseño orientado a datos, poco tráfico a la GPU y trabajo mínimo por píxel.
- **Sin resignar calidad visual**: sombras PCF, luz hemisférica, niebla y *tone mapping* ACES.

Tiene dos modos gráficos: `TOASTER` (el rápido, para PCs lentas) y `PHOTOREAL` (PBR, relieve y bloom HDR). `TOASTER` es el nombre de ese modo, no del motor.

## Arquitectura
```text
src/                         # Librería `wiel_engine`
├── lib.rs               # Fachada y re-exports del motor
├── content.rs           # Lo que registra un juego: mallas, rigs, criaturas y personajes
├── lighting.rs          # Luz, niebla, vista térmica y cielo de un cuadro (los elige el juego)
├── types.rs             # Contratos POD (Vertex, InstanceRaw, SceneUniform, HudVertex, MeshIndex)
├── math.rs              # Transform, Aabb, Ray, Frustum (wgpu clip-space [0,1])
├── camera.rs            # Cámara táctica estilo Men of War (órbita, zoom, raycast)
├── frame_clock.rs       # Paso de simulación estable (promedia el tiempo de frame)
├── audio.rs             # Mezclador de 32 voces y salida de sonido (cpal, solo Windows)
├── os.rs                # Prioridad del hilo del loop (Windows)
├── hiz.rs               # Two-pass occlusion culling on the GPU (`Renderer::set_gpu_culling`, off by default)
├── gpu_timer.rs         # Tiempo de GPU por pase (`--gpu-timing`)
├── shaders.rs           # Ensamblado de módulos WGSL (`wgsl!`, `--shader-dir`)
├── input.rs             # Estado de teclado y mouse
├── spatial.rs           # Spatial Hash Grid 2D (XZ) para queries O(1)
├── mesh.rs              # Fachada de mallas y construcción en paralelo
├── mesh/                # builder (loft, biseles, blobs, AO horneado), flat (facetado), plate (placas con aberturas), grid (terreno por bloques),
│                        #   gltf (importador), optimize (LOD por error y sombra, meshopt)
├── png.rs               # Encoder PNG sin dependencias (capturas del sandbox)
├── scene_dump.rs        # Exporta un cuadro para otros renderizadores (`dumpscene`)
├── bc7.rs              # BC7 compressor of the material textures (modes 4, 5 and 6) and its decoder
├── textures.rs          # Materiales PBR procedurales 512x512 (capa del array == id de material, salvo hojas, nieve y hielo)
├── characters.rs        # Personajes texturados con skinning (.chr/.tex, BC1/BC3, 3 LODs)
├── geometry.rs          # Arena: un vertex buffer y un index buffer para todas las mallas
├── quality.rs           # `Quality`: ajustes del renderer avanzado, presets y resolución dinámica
├── post.rs              # Pases de pantalla del renderer avanzado (`post.wgsl`)
├── targets.rs           # Pool of render targets: images whose passes do not overlap share a texture
├── renderer.rs          # Forward Renderer en wgpu (sombras estáticas en caché, main pass, HUD 2D)
└── shaders/
    ├── common.wgsl      # Uniforms, vértices, tabla de materiales, UV de caja, niebla, ACES (se concatena a todos)
    ├── vs_static.wgsl   # Vértices estáticos instanciados + sombra (viento en follaje)
    ├── character_vs.wgsl / fs_character_*.wgsl # Skinning y texturas de personajes; la luz es `shade` de fs_*.wgsl
    ├── creature_vs.wgsl # Vértices de criaturas; usa el animate() del rig que registra el juego
    ├── fs_toaster.wgsl  # 1 fetch de textura + PCF 3x3 (early-out) + hemisférica + niebla + ACES
    ├── fs_photoreal.wgsl# PBR GGX + POM + PCF Poisson 25 (early-out)
    ├── sprite.wgsl      # Humo, fuego y halos suaves (`submit_sprite`), después del agua
    ├── sky.wgsl         # Cielo procedural al plano lejano (nubes, estrellas, gigante gaseoso)
    ├── shadow_restore.wgsl # Arranca el mapa de sombras desde la caché estática
    ├── bloom.wgsl       # HDR bloom (modo PHOTOREAL)
    └── hud.wgsl         # Overlays 2D en 1 draw call: formas y letras desde el atlas de `src/hud.rs`
assets/font/                 # Atlas de Rajdhani e íconos del HUD (OFL); lo genera tools/font/bake.py, junto con src/hud/glyphs.rs
examples/hello.rs            # Escena mínima, sin nada del juego
crates/wiel_physics/         # Librería de física independiente (`wiel_physics`, opcional en `wiel_engine` vía feature `physics` / `physics-c-kernels`): kernels C17 SIMD (`csrc/`), FFI (`ffi.rs`), ragdolls SoA de 8 carriles (`ragdoll.rs`) y grafo estructural (`struts.rs`)
web/                         # wiel3d: el motor para la web, como paquete de npm
├── src/                     # Capa WASM (`Engine`): escena, lotes de instancias, formas y .glb
├── npm/                     # API en JavaScript, tipos de TypeScript, package.json y README del paquete
├── build.mjs                # Compila los dos núcleos (WebGPU y WebGL2) y arma target/wiel3d-<versión>.tgz
├── compare/                 # El mismo mar en Wiel y en Three.js, con un botón (`npm install` y `npm start` ahí adentro)
├── examples/, serve.mjs     # Ejemplo: `node web/serve.mjs` y abrir la dirección que muestra
└── test/smoke.mjs           # Dibuja en el Chrome de la PC con cada núcleo y calidad
bench/                       # Benchmark propio en WASM contra Three.js y sus resultados
comparison/                  # Mediciones anteriores
docs/                        # Plan de optimización y arquitectura de rendimiento
```

## Cómo lo usa un juego
1. Construye sus mallas (`mesh::builder`, `mesh::gltf`, `mesh::grid`) y las prepara con `mesh::optimize`, declarando sus propiedades en `MeshTraits` (tipo de LOD, sombra, agua).
2. Registra mallas, rigs, criaturas y personajes en `content::Content` y crea el `Renderer` con `Options`.
3. En cada cuadro llama a `acquire`, `begin_frame` (con un `SceneLook`: luz, cielo y vista), los `submit_*` y `render`.

`examples/hello.rs` es la escena mínima y la prueba de que el motor no depende de ningún juego.

## Reglas de Mallas, Materiales y Shaders
- Frente = +Z, arriba = +Y, derecha anatómica = -X. El color real va horneado en los vértices: los tintes de instancia deben ser casi blancos.
- `MAT_GLOW` marca vértices autoiluminados: no tiene textura y sale por el camino emisivo. `push_point_light` agrega hasta 12 luces por cuadro.
- `MAT_ROOM` es un vidrio con un cuarto detrás, sin geometría (mapeo de interiores): lo pide un vértice `MAT_PLAIN` o `MAT_GLOW` con un número de parte negativo, `Vertex::room_part`, que ubica la esquina del cuarto. Con `MAT_GLOW` el cuarto está encendido. Entre 70 y 130 m vuelve a ser un vidrio liso.
- `MAT_SNOW` y `MAT_ICE` solo tienen relieve, destellos y profundidad con `Quality::snow_ice`; sin eso se ven como `MAT_PLAIN`. En `MAT_ICE` el color del vértice dice dónde hay nieve encima (claro) y dónde hielo a la vista (oscuro). `Renderer::set_snow_cover` pone nieve sobre `MAT_ROCK`.
- `fs_photoreal.wgsl` llama a `shade` una sola vez: cada llamada de más alarga mucho la primera compilación del driver.
- `MAT_WATER` es la superficie del agua: se mezcla al final, sobre todo lo opaco. Con `SceneLook::clear_water`, `submerge` tiñe lo que está bajo y = 0 según los metros de agua que lo tapan.
- Una malla recibe niveles de LOD y de sombra automáticos (`mesh/optimize.rs`). El renderer elige el nivel por error proyectado (`LOD_ERROR_PX`).
- Lo que nunca se mueve va con `submit_static` (su sombra queda en caché); lo demás con `submit`. Si cambia el mundo estático, llamar a `invalidate_static_shadows`.
- `submit_sprite` dibuja humo, fuego y halos suaves, después del agua.
- Un rig define `animate(vert, inst) -> Posed` en WGSL. `Rig::validate` lo compila sin GPU: usarlo en un test del juego.
- `Options::shader_dir` lee los shaders del disco para probar cambios sin recompilar.

## El motor en el navegador (`web/`)
- El mismo código corre en la web. Ahí no hay hilos, ni bloqueos, ni C++: usar `mesh::build_parallel`, `web_time::Instant` y no llamar a `meshopt` fuera de `mesh/optimize.rs`.
- `Options::lazy` hace materiales y pipelines de PHOTOREAL recién cuando se usan: en la web el arranque importa.
- La versión de `web/npm/package.json` y la de `web/Cargo.toml` van juntas. El paquete se publica en una release `wiel3d-v<versión>`.
- Comprobar con `cargo check -p wiel3d --target wasm32-unknown-unknown` (con `RUSTFLAGS` vacío) y `web/test/smoke.mjs`.

## Verificar un cambio
- `cargo test` y `cargo run --release --example hello -- captura.png`, que dibuja un cuadro sin ventana.
- Un cambio visual o de rendimiento se prueba además con el juego, que tiene recorridos con capturas y benchmarks.

## Principios de Ingeniería y Performance ("Lenguaje Máquina")
Todo agente o desarrollador que trabaje en este repo debe respetar estas reglas:
1. **Cero asignaciones (`malloc`/heap) en el hot loop**: nunca crear `Vec`, `String` ni `HashMap` nuevos por frame; reutilizar buffers prealocados (`clear()` manteniendo capacidad).
2. **Data-Oriented Design (SoA > AoS)**: para entidades masivas (criaturas, partículas, proyectiles), priorizar arreglos contiguos amigables con **L1/L2 cache** y auto-vectorización **SIMD (SSE4.2 / AVX2 / FMA)**.
3. **Mínimo tráfico CPU → GPU**: compactar vértices e instancias al mínimo de bytes posible; usar GPU instancing y evitar recomputar matrices estáticas.
4. **Cero desperdicio en shaders**: evitar lecturas de textura innecesarias (ej. early-out en PCF), evitar alpha blending en geometría opaca, minimizar divergencia de warps/wavefronts.
5. **Compatibilidad con tostadoras**: cualquier optimización avanzada (compute culling, indirect draw, AVX2) debe mantener compatibilidad limpia con GPUs integradas antiguas y fallbacks seguros en `wgpu`.
6. **Medir antes y después**: toda optimización debe reflejarse en métricas reales (FPS, CPU frame time ms, GPU draw calls, instancias activas, bytes subidos por frame).

## Flujo de Trabajo con Git y Commits Atómicos
Trabajamos **estrictamente con commits atómicos locales**:
1. **Un commit = un cambio lógico completo y compilable**: nunca mezclar refactor, nueva feature y docs en un mismo commit.
2. **Validación obligatoria antes de commitear**:
   - Ejecutar `cargo check --all-targets` (y `cargo test` cuando haya tests) antes de cada commit.
   - El código commiteado siempre debe compilar sin errores.
3. **Convención de mensajes (Conventional Commits)**:
   - `feat(scope): ...` — nueva funcionalidad
   - `perf(scope): ...` — optimización de rendimiento medible
   - `fix(scope): ...` — corrección de bug
   - `refactor(scope): ...` — reestructuración sin cambio de comportamiento
   - `docs: ...` — documentación (`README.md`, `AGENTS.md`, planes)
   - `chore: ...` — configuración de build, dependencias, gitignore
4. **Avances incrementales**: al ejecutar planes multi-paso (como `docs/OPTIMIZATION_PLAN.md`), cada hito o sub-optimización completada y verificada debe quedar registrada en su propio commit atómico.
5. **No commitear artefactos de build**: `/target` y binarios compilados permanecen ignorados en `.gitignore`.
6. **Preservar PRs y autoría de colaboradores (nunca clonar/reemplazar PRs ajenos)**: al revisar o integrar trabajo de un PR de un colaborador (ej. `lucasdiazcano`), **modificar y pushear los fixes directamente sobre la rama de su PR y mergear ese mismo PR**, en lugar de crear un PR clonado aparte que copie su código bajo otro autor. Solo si es estrictamente necesario combinar o extraer partes de varios PRs, preservar sus commits mediante `git cherry-pick` (manteniendo el `Author` original) y/o incluir `Co-Authored-By: <Nombre> <email>` — nunca borrar su historial de commits ni su participación como colaborador en `main`.
