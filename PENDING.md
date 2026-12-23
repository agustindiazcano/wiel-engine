# PENDING.md — Tareas Pendientes (Toaster Engine 3D)

> **Regla**: Leer este archivo al inicio de cada sesión y actualizarlo al completar o agregar tareas.

## Completado
- [x] **Plan de Optimización Top 1% (Fases 1, 2, 3.1 y 3.2)**: early-out PCF, pase opaco, índices `u16`, `Vertex` 20B, shadow culling, grid CSR, `ZombieManager` SoA, animación en GPU, build nativo con `lto = "fat"`.
- [x] **Menú de Pausa + Modo Gráfico Dual + Hora del Día** (`TOASTER` / `PHOTOREAL`, `DAY` / `SUNSET` / `NIGHT`).
- [x] **FPS (`C`), 5 armas, economía, escuadrón aliado y tienda (`B` / `Tab`)**.
- [x] **Mapa LV-426 Alien Hive** (`world.rs`): terreno de basalto propio, espiras de colmena, huevos, muros de resina, dropship aterrizado con suministros.
- [x] **Xenomorfos** (`mesh.rs`, `xeno*.wgsl`, `zombie.rs`): Drone, Guerrero bípedo, Corredor cuadrúpedo y Pretoriano; cola animada en GPU; sangre ácida verde emisiva.
- [x] **Cinemática del dropship** (`cinematic.rs`): aproximación, giro VTOL, aterrizaje con polvo y llamas, rampa y despliegue de 4 marines (`SPACE` salta).
- [x] **Control RTS del escuadrón**: `CTRL`+click/arrastre selecciona, click derecho mueve, `F1` todos, `F2` ninguno, `G` reagrupar.
- [x] **Selector de mapa en el menú `Esc`** y argumento `lv426` para arrancar directo en la colmena.
- [x] **PHOTOREAL corregido**: mipmaps + LOD por derivadas (sin moiré), UV en espacio de objeto (no "nadan"), material `MAT_PLAIN`, arpillera en sandbags, resina orgánica en colmena/quitina.
- [x] **Modelos nuevos**: soldado (casco con antiparras/NVG, cara, chaleco MOLLE, radio, rodilleras, botas) y una malla propia por arma (pistola, SMG, fusil, lanzallamas, M249).
- [x] **Mapa EARTH mejorado**: granjas en ruinas, torre de vigilancia, camión calcinado, depósito de combustible, alambrados.
- [x] **Sandbox para agentes** (`console.rs`): scripts, stdin, capturas PNG por GPU, `stats`, `bench`, `--novsync`.
- [x] **perf(gpu)**: terreno al final (early-Z) + PCF con early-out en todos los shaders. UHD 620: LV-426 PHOTOREAL 41.4 → 65.9 FPS.
- [x] **Repositorio remoto** conectado: `https://github.com/agustindiazcano/wiel-engine`.
- [x] **Remodelado visual completo**: marines con codos y rodillas (IK), 5 armas, zombies, xenomorfos, props de ambos mapas, dropship, 15 materiales PBR 512x512, cielo procedural, pasto con viento, AO horneado y LOD.
- [x] **Fase 4 de optimización** (`docs/PERFORMANCE_ARCHITECTURE.md`): arena de geometría, LOD por error en pantalla, sombras estáticas en caché, instancias de 56 B, PCF bilineal, HUD en el último pass, `StagingBelt`, una sola construcción de grilla por tick.
- [x] **glTF model pipeline** (`tools/models`, `assets/models`, `mesh/assets.rs`): marine, infected, stalker, barrel, crate, sandbags, brood pod and rock, plus STL exports and CI. Weapons stay procedural and are not exported.
- [x] **Oficial táctico policial** (`mesh/officer.rs`): 83k triángulos, atuendo por defecto del jugador (`Outfit::Officer`); la escuadra sigue como marines.
- [x] **Carabina negra del oficial** (`mesh/carbine.rs`): reemplaza al fusil solo con `Outfit::Officer`; mismos anclajes que `weapons::rifle`. Empuñadura, guardamonte y culata rehechos con `mesh/plate.rs`; acabados `MAT_MOLDED` y `MAT_ANODIZED`.
- [x] **Marine y oficial texturados** (`characters.rs`, `tools/characters/convert.py`): avatares de Microsoft Rocketbox (MIT) con skinning, color 2048 BC1, normales y rugosidad 1024 BC3, 3 LODs y brazos en primera persona. Reemplazan a los procedurales, que quedan de respaldo.
- [x] **Material `MAT_GLOW` + 12 luces puntuales** en `common.wgsl`, compartidos por todos los pipelines de color.
- [x] **Pipeline de bestias en GPU** (`anim_beast.wgsl`): terópodos, calamar, androide, juggernaut, centinela y caminante con LOD y sombra por especie.
- [x] **Mapa NEON SQUARE** (`map city`): cruce estilo Times Square de noche, carteles animados, patrulleros y ambulancias con sirenas que iluminan la calle, raptores, rex y calamares terrestres además de zombies.
- [x] **Mapa BLACKSTORM FRONT** (`map blackstorm`): cinemática de 22 s de la Operación Blackstorm (bombarderos siembran la nube, apagón solar, rayos), tormenta permanente y oleadas de máquinas que evolucionan: androides, war frames, centinelas, caminantes de asedio. Recorrido en `sandbox/blackstorm_tour.txt`.
- [x] **Integración de todas las ramas** (PR #1 a #6 y benchmarks): base glTF/texturada; de `art/industrial-horror` entraron mapas, bestias, luces y modo headless, no sus modelos de patrulla, armas y enemigos.
- [x] **Medición en la UHD 620** de los cuatro mapas con 300 hostiles (`sandbox/bench.txt`, `sandbox/bench_new_maps.txt`); tabla en `LASTCONTEXT.md`.
- [x] **Ritmo de frames**: paso de simulación estable (`frame_clock.rs`), BRDF única para linterna y fogonazo, e instrumentación de GPU por pase.
- [x] **Entrega pareja de cuadros**: la CPU va como máximo un cuadro por delante de la GPU y toma la imagen antes de leer la entrada (`Renderer::acquire`), título de la ventana una vez por segundo, prioridad del hilo (`os.rs`). PHOTOREAL limitado por GPU: p99 de ~41 a ~24 ms con los mismos FPS.
- [x] **Copia del mapa de sombras**: medida (0,4 a 0,5 ms) y reemplazada por un dibujo (`shadow_restore.wgsl`), con imagen idéntica.
- [x] **Parches de los uniformes**: decidido por el autor el 2026-12-22, se quedan la bandera de EE.UU. del marine y el `S.W.A.T.` del oficial.
- [x] **Sonido** (`engine/audio.rs`, `game/sound.rs`): 27 efectos y 7 ambientes sintetizados al arrancar, mezclador propio de 32 voces, volumen en `Esc` y `--mute`. Mezclar cuesta de 2 a 5 % de un núcleo, sin efecto medible en FPS.
- [x] **Combate** (`game/ballistics.rs`): balas en 3D con cabeza (x2,5), torso y piernas (x0,55), mira con el botón derecho en primera persona, retroceso, dispersión y ráfagas de los aliados.
- [x] **Brújula y detector de movimiento** (`game/hud.rs`) con enemigos y aliados.
- [x] **Soldados por especialidad** (`game/allies.rs`): fusil, SMG, ametralladora pesada y médico que busca, cura y levanta heridos; se compran en la tienda.
- [x] **Drones** (`game/drones.rs`): artillado y de misiles, seguidores y comprables.
- [x] **Vista de comando 100 % RTS** (`V`): el jugador también se selecciona y recibe órdenes.
- [x] **Búsqueda de caminos** (`game/nav.rs`): campos de flujo compartidos por aliados, civiles y hordas.
- [x] **LV-2 REFINERY** (`map lv2`, mapa inicial al abrir el juego sin argumentos): cinemática nave nodriza → colonia → refinería (`game/arrival.rs`), galpón con contenedores, 30 civiles y alerta de contaminación (`game/civilians.rs`).
- [x] **NEON SQUARE ampliada**: ciudad, edificios y vehículos más grandes; 16 soldados llegan en dos helicópteros que aterrizan (`game/insertion.rs`).
- [x] **OPEN SEA** (`map carrier`): portaaviones sin enemigos, aeronaves y una lancha manejables con escuadra a bordo (`game/vehicles.rs`).
- [x] **OPEN SEA ampliada**: portaaviones de 280 m, tres islas, agua transparente, Little Bird, V-22 y un Black Hawk; los vehículos se eligen y reciben órdenes en modo comando (`V`).
- [x] **LOST VALLEY** (`map jungle`): selva con río, templo, manadas de raptores y rex.
- [x] **ANTARCTICA** (`map antarctica`): estación polar, lago helado, infectados y calamares.
- [x] **Motor y juego en paquetes separados**: librería `toaster_engine` y `game/` (`toaster_game`), con ejemplo mínimo en `examples/hello.rs`.

## Pendiente (Siguiente Iteración)
- [ ] 🔴 **LV-2 a gusto del autor**: probar a mano dificultad (10 marines y un dron pueden resultar demasiado), duración de la cinemática (56 s) y de la calma (11 s, `CALM` en `civilians.rs`).
- [ ] 🔴 **Mapas grandes a gusto del autor**: probar a mano el manejo de las tres aeronaves y la lancha (también desde `V`), y la dificultad de selva y Antártida con 16 soldados.
- [ ] 🔴 **Mudar el juego a su repositorio**: los paquetes ya están separados; falta que el autor pase el repo.
- [ ] 🟡 **Publicar el motor como librería**: elegir licencia, revisar la API pública y documentarla, etiquetar la versión 0.1.0.
- [ ] 🟢 **Paquete web del motor** (propuesto): WASM + API en JavaScript dentro del repo del motor, después de separar el juego.
- [ ] 🟢 **Civiles**: no hablan ni se convierten en infectados al morir.
- [ ] 🟡 **Probar el backend GL real**: el camino sin copia de profundidad solo se probó forzado sobre Vulkan.
- [ ] 🔴 **PHOTOREAL a 60 FPS sostenidos**: en frío llega (GPU ~12 ms); a los pocos segundos la GPU baja de frecuencia y la misma escena cuesta ~19 ms (48 a 51 FPS). Descartado, sin ganancia medible: normales y tabla de materiales más baratas en vértices, salida temprana en niebla total, PCF con salida temprana, sol solo donde no hay sombra. Queda `f16` en shaders (requiere actualizar `wgpu`; la imagen no sería idéntica bit a bit).
- [ ] 🟡 **Pausas aisladas de 200 ms en la GPU**: aparecieron por ráfagas y no se reprodujeron después; si vuelven, correr `bench` con `--gpu-timing` y mirar qué otro programa usa la GPU.
- [ ] 🟢 **Ciudad con hora del día**: NEON SQUARE fuerza `NIGHT`; los presets `DAY`/`SUNSET` existen pero no se ajustaron visualmente.
- [ ] 🟢 **Nubes de BLACKSTORM**: 200 instancias opacas; evaluar impostores o niebla volumétrica barata.
- [ ] 🟡 **Dropship en la cinemática con llamas VTOL más visibles en TOASTER** (el brillo HDR solo luce en PHOTOREAL).
- [ ] 🟢 **Hitbox de corredores cuadrúpedos** (altura de impacto `1.18` aproximada).
- [ ] 🟢 **Limpieza de warnings** (`dead_code` / re-exports en `src/engine/mod.rs`, `HumanoidLimb` legado).
- [ ] 🟢 **Fase 3.3**: paralelizar el bucle SoA de zombies para >2.000 entidades.
- [ ] 🟡 **Ajustar el sonido con el oído del autor**: niveles y timbre se verificaron solo con mediciones. Las ganancias están en `Sfx::mix` (`game/sound.rs`) y los timbres en `game/sound/bank.rs`; `dumpsounds DIR` los exporta a WAV. Si las voces de criaturas no convencen, pasar a grabaciones libres.
- [ ] ⚪ **Explosiones**: el sonido `Sfx::Boom` ya existe (lo usa el aterrizaje del dropship); los barriles todavía no explotan.
