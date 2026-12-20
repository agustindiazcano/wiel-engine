# LASTCONTEXT.md — Último Contexto de Sesión

> **Última actualización**: 2026-12-20 (ART)

## Renovación industrial en art/industrial-horror
- Hitos locales sobre d59f255: captura sin ventana y cámara de enemigos, patrulla y emisores, infectados y cazadores, escenarios y texturas. El conector de GitHub puede asignar SHA distintos a los commits publicados.
- Validación en Linux con llvmpipe. `cargo check`, `cargo test`, build release, ambos mapas y capturas del renderizador. Las cifras de UHD 620 de abajo son anteriores a estos modelos.
- Siguiente paso: comprobar la ventana interactiva en hardware físico y comparar el coste de multitudes con la versión anterior.

## Estado Actual
- Motor Rust + WGSL (`wgpu` 24, `winit` 0.30). Dos mapas: **EARTH OUTPOST** (zombies) y **LV-426 ALIEN HIVE** (xenomorfos + cinemática del dropship), seleccionables desde `Esc` → `MAP`.
- Escuadrón con órdenes RTS, 5 armas con modelo propio, soldados detallados, PHOTOREAL corregido (mipmaps, UV de objeto, materiales por malla).
- **Sandbox para agentes**: `toaster_engine.exe --script sandbox/gfx_tour.txt` (ver `AGENTS.md`). Las capturas quedan en `sandbox/out/`.
- Rendimiento (Intel UHD 620, `--novsync`, 300 hostiles extra): EARTH TOASTER 148.9 FPS, EARTH PHOTOREAL 68.0, LV-426 TOASTER 137.8, LV-426 PHOTOREAL 65.9. Limitado por GPU; CPU ≈1.7–3.4 ms/frame.

## Commits anteriores
`92c22a6` mallas alien · `52bb54f` mapa LV-426/xenos/cinemática/RTS · `27c354e` fix PHOTOREAL · `2d628ee` consola sandbox · `25829ad` modelos soldado/armas · `8bfe1c5` landmarks EARTH · `47c7d48` bench/--novsync · `e6da23d` perf GPU.

## Trabajo de rendimiento previo
- Atacar los 1% lows con `sandbox/bench.txt` y validar visualmente con `sandbox/gfx_tour.txt`.
