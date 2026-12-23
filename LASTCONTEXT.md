# LASTCONTEXT.md — Último Contexto de Sesión

> **Última actualización**: 2026-12-22 (ART)

## FORTRESS ISLAND (2026-12-22, rama `feat/fortress-island`, sin unir; sale de `refactor/engine-crate`)
- Mapa nuevo (`map fortress`), de noche: isla con fortaleza, playa y el portaaviones frente a la costa. Lo defienden soldados que disparan (`ZombieKind::Soldier`).
- Cinemática de 182 s en `game/assault.rs`. Todo es función del tiempo: `SHOTS` tiene el inicio de cada toma y `shot` las cámaras. Los actores salen de `cast`.
- Cazas de despegue vertical en `game/jets.rs`; en OPEN SEA y en la isla vuelan solos y `J` los llama. Nadie los puede derribar.
- El uniforme de la guarnición es el del marine recoloreado al arrancar (`CharacterFiles::recolored`).
- Motor: `submit_sprite` (humo, fuego y halos) y `SceneLook::view` (vista térmica y visión nocturna).
- Los otros 8 mapas dan las mismas capturas que antes, salvo los cazas nuevos en OPEN SEA.
- FPS promedio a 1280x720, `--novsync`, una corrida, UHD 620: cinemática en TOASTER de 65 a 130 según la toma y en PHOTOREAL 49 a 51 (dos tomas); jugando después, 93 en TOASTER.
- Siguiente paso: que el autor mire la cinemática y pruebe la batalla.

## Motor y juego separados en paquetes (2026-12-22, rama `refactor/engine-crate`, sin unir)
- `src/` es la librería `toaster_engine`; `game/` es el paquete `toaster_game`, con assets, sandbox y herramientas. El ejecutable ahora es `target/release/toaster_game.exe`.
- El motor no nombra nada del juego. El juego registra su contenido con `Content` (`src/content.rs`) y manda la luz con `SceneLook` (`src/lighting.rs`). `Options` reemplaza la lectura de argumentos dentro del motor.
- `examples/hello.rs` dibuja una escena sin nada del juego.
- Verificado en cada paso con 16 capturas (8 mapas, dos modos): 10 idénticas píxel a píxel; las 6 de NEON SQUARE, LOST VALLEY y ANTARCTICA difieren en menos de 500 píxeles, igual que dos corridas de la versión anterior entre sí.
- FPS: dos corridas alternadas de cada versión, 18 aliados y 150 hostiles, sin diferencia medible (la variación entre corridas es mayor).
- Siguiente paso: el autor pasa el repositorio del juego; se muda `game/` y su dependencia `path = ".."` pasa a ser el repo del motor. Llevar también los perfiles de `Cargo.toml` y `.cargo/config.toml`.

## OPEN SEA ampliada (2026-12-22, rama `feat/carrier-fleet` unida a `main`)
- Agua transparente sin copiar la profundidad: `submerge` (common.wgsl) tiñe lo sumergido y la superficie (`fs_water`) se mezcla después del cielo. El río usa la misma superficie, opaca.
- `mesh/carrier.rs`: casco completo de 280 m, islas (`ISLETS`) con playa que baja al fondo; `height`, `footing` y `off_shore` salen de la misma costa.
- `game/vehicles.rs`: una `Spec` por vehículo. `send` elige lugar para aterrizar o espera en el aire; cada aeronave viaja a su propia altura. La lancha usa `game/sea_route.rs`.
- Los tests mandan las tres aeronaves a cada isla y de vuelta, y la lancha alrededor del barco.
- FPS promedio a 1280x720, versión anterior contra nueva, alternadas (dos corridas cada una), con otra partida abierta. No comparar con las tablas de abajo:

| Vista | TOASTER | PHOTOREAL |
|---|---|---|
| Cubierta | 88 → 90 | 63 → 60 |
| Pantalla llena de mar | 107 → 81 | 88 → 63 |

- Siguiente paso: que el autor pruebe el manejo y las órdenes desde `V`.

## Mapas grandes (2026-12-22, rama `feat/big-maps` unida a `main`)
- Navegación, grillas, terreno y alcance de cámara dependen del tamaño de cada mapa (`World::walk_half`, `terrain::grid`).
- `game/insertion.rs`: dos helicópteros bajan 16 soldados en NEON SQUARE, LOST VALLEY y ANTARCTICA. Un mapa nuevo se agrega en `plan`.
- `game/vehicles.rs`: física simple de helicóptero y lancha. El casco es una barrera por debajo de la cubierta; la playa frena solo a la lancha.
- Los tests comprueban que los enemigos llegan al punto de aterrizaje desde 32 direcciones en selva y Antártida, y que un helicóptero va a la isla y vuelve.
- Al salir de NEON SQUARE la hora vuelve a `DAY`; antes su noche pasaba al mapa siguiente.
- Notebook del autor, 1280x720, `--novsync`, 300 hostiles extra (ninguno en OPEN SEA), 16 soldados, una corrida de `sandbox/bench_big_maps.txt`. FPS promedio (1% low):

| Mapa | TOASTER | PHOTOREAL |
|---|---|---|
| NEON SQUARE | 104,1 (72,5) | 68,1 (34,8) |
| LOST VALLEY | 110,0 (45,9) | 73,5 (36,4) |
| ANTARCTICA | 149,7 (65,1) | 84,9 (41,1) |
| OPEN SEA | 156,6 (72,4) | 96,4 (44,8) |

- LOST VALLEY de noche, en una corrida anterior: 91,4 (23,4) y 57,1 (31,0).

## LV-2 y combate nuevo (2026-12-22, rama `feat/lv2-refinery` unida a `main`)
- `game/arrival.rs`: una línea de tiempo con las tomas en constantes; las naves son funciones del tiempo (`ships`) y la cámara sale de `shot`. El hangar está en y = 600, la nave nodriza en y = 1200 y la colonia en x = 600 del mismo mundo. `Renderer::space` cambia luz y cielo.
- `game/civilians.rs`: civiles y `Outbreak` (acercamiento, calma, alarma, contenedores rotos). Hasta la rotura, `ZombieManager::hold` frena las oleadas.
- `world/refinery.rs` y `mesh/refinery.rs`: el techo del galpón es una malla aparte sin colisión que se oculta desde arriba. `World::alarm` prende las balizas y apaga las lámparas del galpón.
- Los infectados de LV-2 son humanos; el resto usa mallas de xenomorfo (`ZombieKind::is_xeno`).
- `CARGO_PROFILE_TEST_OPT_LEVEL=1 cargo test` corre los tests en ~10 s en vez de ~50 (la primera vez recompila dependencias).
- `sandbox/lv2_tour.txt` recorre la misión.

## Sonido (2026-12-22, rama `feat/sound`, unida a `main`)
- `engine/audio.rs`: mezclador en el hilo del driver (`cpal`, solo Windows; en otros sistemas corre en silencio). Cupo fijo de voces por tipo: disparos 12, impactos 6, pasos 5, criaturas 6, grandes 3. El juego envía eventos por una cola acotada y controla los ambientes con atómicos.
- `game/sound/bank.rs` sintetiza todo en un hilo aparte al arrancar. `game/sound.rs` decide qué suena, desde dónde y cuánto; `Game::update_sound` corre después de cada paso.
- Se oye desde el jugador en la cámara táctica, y desde la cámara en primera persona y cinemáticas.
- Verificado con mediciones (espectro, nivel en los cuatro mapas, ritmo con y sin sonido); falta que el autor lo escuche.
- Siguiente paso: ajustar según lo que diga el autor y decidir el PR.

## Presentación pareja (2026-12-22, PR #9, en `main`)
- Causa de las ráfagas: el driver encolaba varios cuadros, frenaba el loop y los soltaba juntos. `Renderer::acquire` espera a que la GPU termine el cuadro anterior y toma la imagen al final de cada cuadro, así la entrada que llega durante la espera entra en el siguiente.
- UHD 620, 1920x1009, 18 aliados. TOASTER con VSync: 60 FPS, p99 de 22,3 a 18,4 ms, cuadros de más de 19 ms en 8 s de 17 a 1. PHOTOREAL en caliente, alternando en una misma corrida: p99 de ~41 a ~24 ms, variación entre cuadros de ~18 a ~1,7 ms, mismos FPS (~49).
- PHOTOREAL arranca a 60 FPS y baja a los pocos segundos con la escena congelada: cae la frecuencia de la GPU, probablemente por el límite de potencia de la notebook. La CPU usa menos del 1 % de un núcleo. Comparar siempre dentro de una misma corrida.
- Probado a mano: redimensionar, minimizar, restaurar y maximizar.

## Ritmo de frames y costo de GPU (2026-12-22)
- Diagnóstico en la UHD 620 a 1080p con 18 aliados: 100 % limitado por GPU. TOASTER da 59 a 60 FPS con caídas aisladas (peor frame, 21 a 50 ms); PHOTOREAL, 31 a 49 según cantidad de enemigos y temperatura. Los FPS promedio no subieron: lo que mejoró es la regularidad del movimiento. Detalle en `docs/PERFORMANCE_ARCHITECTURE.md`.
- Comparación con Three.js en la GPU real (`bench/realmap`): motor 64 FPS, Three afinado 58, Three típico 39. El p99 del motor es peor (43 ms contra 24). Es una escena quieta: falta medir con unidades, física e IA, donde el autor espera una brecha mucho mayor.

## Integración de todas las ramas (2026-12-21)
- `main` reúne los PR #1 a #6, `bench/` y `comparison/`. Las bestias usan `CreatureBatch` (LOD y sombras de la Fase 4) y `MAT_GLOW` sale por el camino emisivo de `common.wgsl`.
- Corregido al integrar: contorno invertido de la palanca de culata en `mesh/carbine.rs` y cielo demasiado claro en la tormenta de BLACKSTORM.
- UHD 620, 300 hostiles extra, `--novsync`, FPS promedio (1% low):

| Mapa | TOASTER | PHOTOREAL |
|---|---|---|
| EARTH OUTPOST | 118,5 (28,0) | 69,4 (29,5) |
| LV-426 | 104,3 (39,5) | 58,5 (22,6) |
| NEON SQUARE | 123,3 (35,4) | 68,5 (32,9) |
| BLACKSTORM | 144,9 (49,0) | 73,2 (32,3) |

- Siguiente paso: perfilar los 1% lows.

## Mapas NEON SQUARE y BLACKSTORM (rama claude/wizardly-newton-4x5vlr, base art/industrial-horror)
- Motor: `MAT_GLOW` (vértices autoiluminados), `common.wgsl` con 12 luces puntuales con culling por frustum, bestias animadas en GPU (`anim_beast.wgsl`) (rango de `part_id` selecciona especie), perfil de suelo `City`.
- NEON SQUARE: cruce de avenidas con plaza y gradas, torres con ventanas encendidas, carteles animados, 7 patrulleros y 3 ambulancias con sirenas (luz puntual + lámparas emisivas), barricadas y tráfico abandonado. Hostiles: zombies, raptores, rex y calamares terrestres que entran por las avenidas.
- BLACKSTORM FRONT: trinchera, tanques ardiendo, cráteres y la ciudad de las máquinas al norte. `StormDirector` (`src/game/blackstorm.rs`) maneja la cinemática, el cielo (mezcla de preset despejado a tormenta + destello de rayo) y los carteles de estadio. Oleadas: androides (I), war frames (II), centinelas (III), caminantes (IV).

## Estado Actual
- **Fase 4 de optimización** en `claude/youthful-franklin-dl61ap`, sobre el remodelado del PR #4 (sin PR propio). Diseño, resultados y constantes de ajuste en `docs/PERFORMANCE_ARCHITECTURE.md`. Triángulos por frame en TOASTER: EARTH 335k → 148k, LV-426 437k → 222k. **Falta medir FPS en la UHD 620.**
- Dependencia nueva: `meshopt` compila C++, así que el build necesita un compilador de C++ (en Windows, las Build Tools de Visual Studio).
- Motor Rust + WGSL (`wgpu` 24, `winit` 0.30). Dos mapas: **EARTH OUTPOST** (zombies) y **LV-426 ALIEN HIVE** (xenomorfos + cinemática del dropship), seleccionables desde `Esc` → `MAP`.
- Escuadrón con órdenes RTS, 5 armas con modelo propio, soldados detallados, PHOTOREAL corregido (mipmaps, UV de objeto, materiales por malla).
- **Sandbox para agentes**: `toaster_engine.exe --script sandbox/gfx_tour.txt` (ver `AGENTS.md`). Las capturas quedan en `sandbox/out/`.
- **Remodelado visual** en la rama `claude/wonderful-mendel-st719r` (sin PR): mallas en `src/engine/mesh/`, shaders modulares, `game/soldier.rs` con IK, mapas con props nuevos.
- **Oficial táctico** en la rama `claude/exciting-hawking-6mc4h9` (sobre el remodelado, PR #4): `mesh/officer.rs`, `Outfit` en `game/soldier.rs`, material `MAT_TWILL`. Comparte esqueleto y anclajes de armas con el marine. Lleva `mesh/carbine.rs` como fusil de asalto. La carabina tiene 20.812 triángulos (límite 22.000) y dos materiales propios.
- **Personajes texturados** (misma rama, PR #6): `engine/characters.rs` y `assets/characters/`. Oficial = Police_Male_02 (10.881 triángulos, teñido azul marino), marine = Military_Male_03 (15.517). Unos 9 MB por personaje dentro del ejecutable. Lavapipe, TOASTER, 30 aliados: 68 a 72 ms por cuadro contra 67 a 69 de los procedurales.
- Rendimiento del remodelado, solo Vulkan por software (lavapipe, 1280x720, TOASTER): EARTH vista táctica 33.0 → ~14 FPS, LV-426 32.5 → 14.0. **Falta medir en GPU real.**
- **glTF models** on branch `claude/hopeful-pasteur-v74m86`, stacked on the remodel branch. Generated by `tools/models`, embedded by `src/engine/mesh/assets.rs`.
- glTF vs `--procedural-models`, lavapipe, 1280x720, 60 extra hostiles, one run each: EARTH TOASTER 15.3 vs 17.9 FPS (379k vs 294k tris), LV-426 TOASTER 14.8 vs 18.1 FPS (468k vs 358k tris). PHOTOREAL render submit: 122 vs 109 ms and 120 vs 107 ms. **No real GPU measurement yet.**
- Rendimiento previo al remodelado (Intel UHD 620, `--novsync`, 300 hostiles extra): EARTH TOASTER 148.9 FPS, EARTH PHOTOREAL 68.0, LV-426 TOASTER 137.8, LV-426 PHOTOREAL 65.9. Limitado por GPU; CPU ≈1.7–3.4 ms/frame.

## Commits anteriores
`92c22a6` mallas alien · `52bb54f` mapa LV-426/xenos/cinemática/RTS · `27c354e` fix PHOTOREAL · `2d628ee` consola sandbox · `25829ad` modelos soldado/armas · `8bfe1c5` landmarks EARTH · `47c7d48` bench/--novsync · `e6da23d` perf GPU.

## Siguiente Paso Inmediato
- Unir `refactor/engine-crate` y mudar `game/` a su repositorio cuando el autor lo pase (ver `PENDING.md`).
- El autor prueba los mapas grandes, LV-2 y el sonido; ajustar lo que diga.
