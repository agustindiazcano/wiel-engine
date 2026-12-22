# LASTCONTEXT.md — Último Contexto de Sesión

> **Última actualización**: 2026-12-22 (UTC)

## Estado Actual
- **Fase 4 de optimización** en `claude/youthful-franklin-dl61ap`, sobre el remodelado del PR #4 (sin PR propio). Diseño, resultados y constantes de ajuste en `docs/PERFORMANCE_ARCHITECTURE.md`. Triángulos por frame en TOASTER: EARTH 335k → 148k, LV-426 437k → 222k. **Falta medir FPS en la UHD 620.**
- Dependencia nueva: `meshopt` compila C++, así que el build necesita un compilador de C++ (en Windows, las Build Tools de Visual Studio).
- Merge con el PR #3 probado en una copia: conflictos en `Cargo.toml`, `Cargo.lock` y `mesh.rs`. En `build_all_meshes` hay que usar `imported[id].clone().unwrap_or_else(|| build(id))` dentro de `optimize`.
- Motor Rust + WGSL (`wgpu` 24, `winit` 0.30). Dos mapas: **EARTH OUTPOST** (zombies) y **LV-426 ALIEN HIVE** (xenomorfos + cinemática del dropship), seleccionables desde `Esc` → `MAP`.
- Escuadrón con órdenes RTS, 5 armas con modelo propio, soldados detallados, PHOTOREAL corregido (mipmaps, UV de objeto, materiales por malla).
- **Sandbox para agentes**: `toaster_engine.exe --script sandbox/gfx_tour.txt` (ver `AGENTS.md`). Las capturas quedan en `sandbox/out/`.
- **Remodelado visual** en la rama `claude/wonderful-mendel-st719r` (sin PR): mallas en `src/engine/mesh/`, shaders modulares, `game/soldier.rs` con IK, mapas con props nuevos.
- Rendimiento del remodelado, solo Vulkan por software (lavapipe, 1280x720, TOASTER): EARTH vista táctica 33.0 → ~14 FPS, LV-426 32.5 → 14.0. **Falta medir en GPU real.**
- Rendimiento previo al remodelado (Intel UHD 620, `--novsync`, 300 hostiles extra): EARTH TOASTER 148.9 FPS, EARTH PHOTOREAL 68.0, LV-426 TOASTER 137.8, LV-426 PHOTOREAL 65.9. Limitado por GPU; CPU ≈1.7–3.4 ms/frame.

## Commits de esta sesión
`92c22a6` mallas alien · `52bb54f` mapa LV-426/xenos/cinemática/RTS · `27c354e` fix PHOTOREAL · `2d628ee` consola sandbox · `25829ad` modelos soldado/armas · `8bfe1c5` landmarks EARTH · `47c7d48` bench/--novsync · `e6da23d` perf GPU.

## Siguiente Paso Inmediato
- Correr `sandbox/bench.txt` con `--novsync` en la UHD 620 y comparar con las cifras previas al remodelado.
