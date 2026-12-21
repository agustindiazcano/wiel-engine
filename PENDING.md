# PENDING.md — Tareas Pendientes (Toaster Engine 3D)

> **Regla**: Leer este archivo al inicio de cada sesión y actualizarlo al completar o agregar tareas.

## Completado
- [x] Patrulla sellada y aliados con visor, cinco emisores visuales, infectados y cazadores de cresta, bosque quemado, carga, rampa, colmena y texturas. Recorrido reproducible en `sandbox/patrol.txt`.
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
- [x] **Material `MAT_GLOW` + 12 luces puntuales** en `scene.wgsl` compartido por todos los pipelines de color.
- [x] **Pipeline de bestias en GPU** (`beast*.wgsl`): terópodos, calamar, androide, juggernaut, centinela y caminante en un buffer, 1 draw call por especie.
- [x] **Mapa NEON SQUARE** (`map city`): cruce estilo Times Square de noche, carteles animados, patrulleros y ambulancias con sirenas que iluminan la calle, raptores, rex y calamares terrestres además de zombies.
- [x] **Mapa BLACKSTORM FRONT** (`map blackstorm`): cinemática de 22 s de la Operación Blackstorm (bombarderos siembran la nube, apagón solar, rayos), tormenta permanente y oleadas de máquinas que evolucionan: androides, war frames, centinelas, caminantes de asedio. Recorrido en `sandbox/blackstorm_tour.txt`.

## Pendiente (Siguiente Iteración)
- [ ] Comprobar la renovación visual en una GPU integrada con ventana interactiva y medir el coste de los detalles de las hordas.
- [ ] **Medir NEON SQUARE y BLACKSTORM en GPU real** (`bench` con 300 hostiles): solo se validaron en llvmpipe. Vigilar el coste de las 12 luces puntuales en PHOTOREAL.
- [ ] **Ciudad con hora del día**: NEON SQUARE fuerza `NIGHT`; los presets `DAY`/`SUNSET` existen pero no se ajustaron visualmente.
- [ ] **Nubes de BLACKSTORM**: 200 instancias opacas; evaluar impostores o niebla volumétrica barata.
- [ ] 🟡 **1% lows** (≈25 FPS en PHOTOREAL con 300 hostiles): perfilar picos (posible `tracers.remove(0)`, `particles.retain`, recreación de buffers).
- [ ] 🟡 **Dropship en la cinemática con llamas VTOL más visibles en TOASTER** (el brillo HDR solo luce en PHOTOREAL).
- [ ] 🟢 **Hitbox de corredores cuadrúpedos** (altura de impacto `1.18` aproximada).
- [ ] 🟢 **Limpieza de warnings** (`dead_code` / re-exports en `src/engine/mod.rs`, `HumanoidLimb` legado).
- [ ] 🟢 **Fase 3.3**: paralelizar el bucle SoA de zombies para >2.000 entidades.
- [ ] ⚪ **Audio procedural / SFX**.
