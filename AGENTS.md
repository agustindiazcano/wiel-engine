# AGENTS.md — Toaster Engine 3D

## Protocolo Obligatorio de Inicio y Cierre de Sesión
1. **Al iniciar CUALQUIER sesión**: leer obligatoriamente [PENDING.md](PENDING.md) y [LASTCONTEXT.md](LASTCONTEXT.md) antes de planificar o tocar código, para retomar el contexto exacto y las tareas pendientes.
2. **Al cerrar un hito o sesión**: actualizar [PENDING.md](PENDING.md) (tildando lo completado y agregando nuevos pendientes) y [LASTCONTEXT.md](LASTCONTEXT.md) (resumiendo el último estado, commits y siguiente paso inmediato).

## Contexto del Proyecto
**Toaster Engine 3D** (`toaster_engine`) es un motor gráfico 3D construido **desde cero en Rust + WGSL (`wgpu`)**, diseñado con una premisa clara:
- **Velocidad Top 1% en PCs de bajos recursos ("tostadoras")** aprovechando el hardware al límite (Data-Oriented Design, cache locality, SIMD, mínimo bandwidth PCIe/VRAM y compilación agresiva a código máquina nativo).
- **Sin resignar calidad visual**: estética táctica nítida estilo *Men of War* (sombras direccionales PCF, iluminación hemisférica cielo/tierra, niebla atmosférica, *tone mapping* fílmico ACES, siluetas claras y jugabilidad fluida con cientos/miles de entidades).
- **Ejecutable nativo autocontenido** (`target/release/toaster_game.exe`) con geometría procedural, dos personajes texturados embebidos y arranque instantáneo.

## Arquitectura Actual
Dos paquetes en un workspace. El motor no conoce al juego: nada de `src/` puede nombrar mapas, mallas ni criaturas concretas. El juego se va a mudar a su propio repositorio, así que todo lo suyo vive en `game/`.
```text
src/                         # Librería `toaster_engine`
├── lib.rs               # Fachada y re-exports del motor
├── content.rs           # Lo que registra un juego: mallas, rigs, criaturas y personajes
├── lighting.rs          # Luz, niebla, vista térmica y cielo de un cuadro (los elige el juego)
├── types.rs             # Contratos POD (Vertex, InstanceRaw, SceneUniform, HudVertex, MeshIndex)
├── math.rs              # Transform, Aabb, Ray, Frustum (wgpu clip-space [0,1])
├── camera.rs            # Cámara táctica estilo Men of War (órbita, zoom, raycast)
├── frame_clock.rs       # Paso de simulación estable (promedia el tiempo de frame)
├── audio.rs             # Mezclador de 32 voces y salida de sonido (cpal, solo Windows)
├── os.rs                # Prioridad del hilo del loop (Windows)
├── gpu_timer.rs         # Tiempo de GPU por pase (`--gpu-timing`)
├── shaders.rs           # Ensamblado de módulos WGSL (`wgsl!`, `--shader-dir`)
├── input.rs             # Estado de teclado y mouse
├── spatial.rs           # Spatial Hash Grid 2D (XZ) para queries O(1)
├── mesh.rs              # Fachada de mallas y construcción en paralelo
├── mesh/                # builder (loft, biseles, blobs, AO horneado), flat (facetado), plate (placas con aberturas), grid (terreno por bloques),
│                        #   gltf (importador), optimize (LOD por error y sombra, meshopt)
├── png.rs               # Encoder PNG sin dependencias (capturas del sandbox)
├── scene_dump.rs        # Exporta un cuadro para otros renderizadores (`dumpscene`)
├── textures.rs          # 18 materiales PBR procedurales 512x512 (capa del array == id de material)
├── characters.rs        # Personajes texturados con skinning (.chr/.tex, BC1/BC3, 3 LODs)
├── geometry.rs          # Arena: un vertex buffer y un index buffer para todas las mallas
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
    └── hud.wgsl         # Overlays 2D en 1 draw call
examples/hello.rs            # Escena mínima, sin nada del juego
game/                        # Paquete `toaster_game` (ejecutable)
├── src/main.rs              # Event loop winit 0.30, opciones de línea de comandos, telemetría en la ventana
├── src/game/
│   ├── ids.rs               # MapId y MeshId
│   ├── content.rs           # Registro de rigs, criaturas y personajes en el motor
│   ├── lighting.rs          # Luz y cielo de cada mapa
│   ├── models.rs            # MeshId -> generador y propiedades (LOD, sombra, agua) + tests de presupuesto y winding
│   ├── models/              # assets (glTF embebidos), soldier, officer, carbine, weapons, zombie, xeno, props, dropship, terrain,
│   │                        #   vehicles, carrier, jungle, antarctica, city, beasts, refinery, drones, fortress, flak, jets, landing
│   ├── shaders/             # anim_zombie, anim_xeno, anim_beast (animate() de cada rig)
│   ├── mod.rs               # Orquestación de juego, controles y loop
│   ├── world.rs             # Mapas: EARTH OUTPOST, LV-426, NEON SQUARE, BLACKSTORM, LV-2, OPEN SEA, LOST VALLEY, ANTARCTICA y FORTRESS ISLAND (world/city.rs, blackstorm.rs, refinery.rs, carrier.rs, jungle.rs, antarctica.rs, fortress.rs)
│   ├── cinematic.rs         # Cinemática de aterrizaje del dropship en LV-426
│   ├── arrival.rs           # Cinemática de LV-2: nave nodriza, colonia, refinería
│   ├── assault.rs           # Asalto nocturno a FORTRESS ISLAND (182 s): tomas, actores, AC-130, visión nocturna y térmica, paracaidistas; después, blindados de apoyo
│   ├── jets.rs              # Cazas de despegue vertical y su circuito (OPEN SEA y FORTRESS ISLAND)
│   ├── flak.rs              # Baterías antiaéreas
│   ├── ordnance.rs          # Trazadoras, cohetes, misiles, contramedidas, explosiones y humo
│   ├── track.rs             # Trayectorias suaves por puntos con tiempo
│   ├── insertion.rs         # Llegada del escuadrón en dos helicópteros (`plan` por mapa)
│   ├── vehicles.rs          # Black Hawk, Little Bird, V-22 y lancha: manejo, piloto automático y escuadra a bordo (OPEN SEA)
│   ├── sea_route.rs         # Rutas de la lancha alrededor del portaaviones y las islas
│   ├── civilians.rs         # Civiles de LV-2 y evento de contaminación
│   ├── ballistics.rs        # Zonas de impacto (cabeza, torso, piernas)
│   ├── nav.rs               # Búsqueda de caminos con campos de flujo compartidos
│   ├── drones.rs            # Drones artillado y de misiles
│   ├── hud.rs               # Brújula y detector de movimiento
│   ├── blackstorm.rs        # Operación Blackstorm: cinemática, tormenta, rayos y estadios de máquinas
│   ├── console.rs           # Consola sandbox para agentes (scripts / stdin / capturas / bench)
│   ├── allies.rs            # Escuadrón aliado IA + selección y órdenes RTS
│   ├── weapons.rs / shop.rs / menu.rs
│   ├── soldier.rs           # Pose de marine compartida (IK de brazos, pies al suelo) + brazos FPS
│   ├── sound.rs / sound/bank.rs # Eventos del juego -> sonidos; síntesis de efectos y ambientes
│   ├── player.rs            # Movimiento WASD, apuntado, disparo, dash
│   ├── zombie.rs            # Oleadas de zombies (Shambler, Runner, Brute) y soldados con fusil, IA y separación
│   └── effects.rs           # Trazadoras emisivas, partículas con rebote y HUD táctico 2D
├── assets/models/           # .glb generados (embebidos con include_bytes!), stl/, REFERENCES.md
├── assets/characters/       # Personajes convertidos
├── sandbox/                 # Scripts de recorridos y mediciones
└── tools/                   # Generador de modelos (SDF -> glTF + STL) y conversor de personajes
docs/
└── OPTIMIZATION_PLAN.md     # Plan de optimización Top 1% a nivel máquina (CPU + GPU + compilador)
```

## Sandbox para Agentes (depurar sin mouse ni teclado)
El ejecutable acepta comandos entre frames. Correrlo desde `game/`: las rutas `sandbox/...` son relativas a esa carpeta. Toda respuesta sale por stdout con prefijo `[console]`.
- `toaster_game.exe --script sandbox/gfx_tour.txt` ejecuta un script (una orden por línea, `#` comenta).
- `--console` lee órdenes de stdin en vivo; `--exit-after-script` cierra al terminar; `--novsync` destapa FPS para medir.
- Órdenes clave: `map earth|lv426|city|blackstorm|lv2|carrier|jungle|antarctica|fortress`, `gfx toaster|photoreal`, `tod day|sunset|night`, `cam pose EX EY EZ TX TY TZ`,
  `cam fps|tactical|free`, `wait S`, `frames N`, `screenshot ruta.png` (lectura directa de la GPU),
  `stats`, `bench S`, `god on`, `freeze on`, `fixeddt 0.016`, `spawn N`, `weapon 1-5`, `allies N`, `select all`, `order X Z`, `skip`, `quit`. `help` lista todo.
- Modelos: `outfit marine|officer`, `tpose on|off`, `inspect on|off` (solo el arma), `yaw R`, `hud on|off`, `cam lens FOV NEAR`. `sandbox/officer_tour.txt` captura al oficial en T-pose, primeros planos y armado; `sandbox/carbine_tour.txt` captura su carabina.
- `models textured|procedural` alterna los soldados; `sandbox/characters_tour.txt` captura los texturados.
- `--headless --script X` captura sin ventana; `lineup`, `cam hostile N` y `cam prop crate|spire|egg|tree|sandbag|barrel|ruinwall N` encuadran modelos.
- Rendimiento: `--size 1920x1009` fija el tamaño, `--gpu-timing` mide cada pase de GPU, `bench S [archivo.csv]` informa ritmo de frames y los peores,
  `omit PARTE..` saca partes del pase principal y `abshaders RONDAS DIR..` compara carpetas de shaders en un mismo proceso (con `--novsync`).
  `--shader-dir DIR` lee los shaders del disco. `sandbox/bench_squad.txt` imita una partida real. No comparar tiempos de GPU entre corridas: la frecuencia varía.
- Sonido: `volume 0-100`, `soundcheck` (nivel y costo), `dumpsounds DIR` (exporta los WAV) y `--mute`. `--headless` no abre audio.
- `dumpscene DIR` exporta el cuadro actual (geometría, texturas, instancias) y `bench/realmap` lo compara con Three.js en la GPU real; método y límites en su README.
- `cargo build --profile iter` compila en ~15 s para iterar; las cifras finales salen de `--release`.
- `sandbox/lv2_tour.txt` recorre LV-2. `aim N head|torso|legs`, `sights on|off`, `fire`, `key`, `mouse X Y [left|right]`, `cam command`, `allies N [rifle|smg|gunner|medic]`, `wound N` y `drone gun|missile` prueban combate y escuadrón.
- Sin argumentos el juego abre en LV-2; `earth`, `lv426`, `city`, `blackstorm`, `lv2`, `carrier`, `jungle`, `antarctica` o `fortress` eligen otro mapa. Con `--script` o cualquier otro argumento arranca en EARTH.
- `sandbox/city_tour.txt`, `blackstorm_tour.txt`, `carrier_tour.txt`, `jungle_tour.txt` y `antarctica_tour.txt` recorren esos mapas; `sandbox/bench_big_maps.txt` mide los cuatro mapas grandes.
- `sandbox/fortress_tour.txt` captura cada toma del asalto; `seek S` salta a cualquier segundo de esa cinemática. `J` manda los cazas a volar o a aterrizar. `Esc` → `RESTART` repite la cinemática; `R` al morir vuelve directo a la batalla.
- Vehículos en modo comando (`V`): click elige, click derecho envía (o hace subir a los soldados si apunta a un vehículo), `Z` carga o descarga, `H` frena.
- Vehículos en OPEN SEA: `X` sube o baja, `Z` embarca o desembarca la escuadra, `W/S` avanza, `A/D` gira, `Q/E` ladea, `Espacio` sube y `Shift` baja.
- Scripts incluidos: `sandbox/gfx_tour.txt` (regresión visual de ambos mapas y modos), `sandbox/models_tour.txt`
  (soldados, armas y puntos de interés), `sandbox/bench.txt` (rendimiento con 300 hostiles extra).
- `stats` informa también `tris` (triángulos de los pases principal y de sombra).
- Flujo recomendado: tocar shaders/mallas → `cargo build --release` → correr el tour → mirar los PNG en `sandbox/out/` (ignorado por git).
- `bench` separa `cpu_update_ms`, `cpu_render_submit_ms` y `swapchain_wait_ms` (back-pressure de GPU): si domina este último, el cuello es la GPU.

## Reglas para Modelos y Materiales
- Frente = +Z, arriba = +Y, derecha anatómica = -X. El color real va horneado en los vértices: los tintes de instancia deben ser casi blancos.
- Rutas relativas a `game/src/game/` salvo `mesh/optimize.rs`, que es del motor. Las propiedades de cada malla (tipo de LOD, sombra, agua) se declaran en `models.rs::traits`.
- Pivotes: `models/zombie.rs` y `models/xeno.rs` deben coincidir con `anim_*.wgsl` (`models/beasts.rs` con `anim_beast.wgsl`); `models/soldier.rs` exporta las medidas que usa el IK de `soldier.rs`; las bocas de fuego coinciden con `WeaponKind::muzzle_local`.
- `MAT_GLOW` marca vértices autoiluminados: no tiene textura y sale por el camino emisivo. `push_point_light` agrega hasta 12 luces por frame.
- `MAT_WATER` es la superficie del agua (mar y río): se mezcla al final, sobre todo lo opaco. Con `light_count.y = 1` (OPEN SEA) es transparente: `submerge` tiñe cada píxel con y < 0 según los metros de agua que lo tapan. `MAT_SEABED` es el fondo y `MAT_RIPPLE` la textura de olas.
- Una malla nueva recibe niveles de LOD y de sombra automáticos (`mesh/optimize.rs`). El renderer elige el nivel por error proyectado (`LOD_ERROR_PX`).
- Lo que nunca se mueve va con `submit_static` (su sombra queda en caché); lo demás con `submit`. Si cambian los props del mundo, llamar a `invalidate_static_shadows`.
- Marine, infected, stalker, barrel, crate, sandbags, brood pod and rock come from `game/assets/models/*.glb`. Edit them in
  `game/tools/models` (see its README), never by hand; `models/assets.rs` tests pivots, colliders and budgets.
  `--procedural-models` starts with the previous Rust builders for A/B captures and benchmarks.
- Marine y oficial son avatares de Microsoft Rocketbox (MIT, conservar `game/assets/characters/LICENSE.md`) convertidos con `game/tools/characters/convert.py`. Regenerarlos si cambian las medidas del esqueleto. Sin soporte BC, o con `models procedural`, se usan las mallas procedurales.

## Principios de Ingeniería y Performance ("Lenguaje Máquina")
Todo agente o desarrollador que trabaje en este repo debe respetar estas reglas:
1. **Cero asignaciones (`malloc`/heap) en el hot loop**: nunca crear `Vec`, `String` ni `HashMap` nuevos por frame; reutilizar buffers prealocados (`clear()` manteniendo capacidad).
2. **Data-Oriented Design (SoA > AoS)**: para entidades masivas (zombies, partículas, proyectiles), priorizar arreglos contiguos amigables con **L1/L2 cache** y auto-vectorización **SIMD (SSE4.2 / AVX2 / FMA)**.
3. **Mínimo tráfico CPU → GPU**: compactar vértices e instancias al mínimo de bytes posible; usar GPU instancing y evitar recomputar matrices estáticas.
4. **Cero desperdicio en shaders**: evitar lecturas de textura innecesarias (ej. early-out en PCF), evitar alpha blending en geometría opaca, minimizar divergencia de warps/wavefronts.
5. **Compatibilidad con tostadoras**: cualquier optimización avanzada (compute culling, indirect draw, AVX2) debe mantener compatibilidad limpia con GPUs integradas antiguas y fallbacks seguros en `wgpu`.
6. **Medir antes y después**: toda optimización debe reflejarse en métricas reales (FPS, CPU frame time ms, GPU draw calls, instancias activas, bytes subidos por frame).

## Flujo de Trabajo con Git y Commits Atómicos
Trabajamos **estrictamente con commits atómicos locales** (antes y después de conectar un repositorio remoto):
1. **Un commit = un cambio lógico completo y compilable**: nunca mezclar refactor, nueva feature y docs en un mismo commit.
2. **Validación obligatoria antes de commitear**:
   - Ejecutar `cargo check --workspace --all-targets` (y `cargo test --workspace` cuando haya tests) antes de cada commit.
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
