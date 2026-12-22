# LASTCONTEXT.md — Último Contexto de Sesión

> **Última actualización**: 2026-12-22 (ART)

## Estado Actual
- Motor Rust + WGSL (`wgpu` 24, `winit` 0.30). Dos mapas: **EARTH OUTPOST** (zombies) y **LV-426 ALIEN HIVE** (xenomorfos + cinemática del dropship), seleccionables desde `Esc` → `MAP`.
- Escuadrón con órdenes RTS, 5 armas con modelo propio, soldados detallados, PHOTOREAL corregido (mipmaps, UV de objeto, materiales por malla).
- **Sandbox para agentes**: `toaster_engine.exe --script sandbox/gfx_tour.txt` (ver `AGENTS.md`). Las capturas quedan en `sandbox/out/`.
- **Remodelado visual** en la rama `claude/wonderful-mendel-st719r` (sin PR): mallas en `src/engine/mesh/`, shaders modulares, `game/soldier.rs` con IK, mapas con props nuevos.
- **Oficial táctico** en la rama `claude/exciting-hawking-6mc4h9` (sobre el remodelado, PR #4): `mesh/officer.rs`, `Outfit` en `game/soldier.rs`, material `MAT_TWILL`. Comparte esqueleto y anclajes de armas con el marine. Lleva `mesh/carbine.rs` como fusil de asalto. La carabina tiene 20.812 triángulos (límite 22.000) y dos materiales propios.
- **Personajes texturados** (misma rama, PR #6): `engine/characters.rs` y `assets/characters/`. Oficial = Police_Male_02 (10.881 triángulos, teñido azul marino), marine = Military_Male_03 (15.517). Unos 9 MB por personaje dentro del ejecutable. Lavapipe, TOASTER, 30 aliados: 68 a 72 ms por cuadro contra 67 a 69 de los procedurales.
- Rendimiento del remodelado, solo Vulkan por software (lavapipe, 1280x720, TOASTER): EARTH vista táctica 33.0 → ~14 FPS, LV-426 32.5 → 14.0. **Falta medir en GPU real.**
- Rendimiento previo al remodelado (Intel UHD 620, `--novsync`, 300 hostiles extra): EARTH TOASTER 148.9 FPS, EARTH PHOTOREAL 68.0, LV-426 TOASTER 137.8, LV-426 PHOTOREAL 65.9. Limitado por GPU; CPU ≈1.7–3.4 ms/frame.

## Commits de esta sesión
`92c22a6` mallas alien · `52bb54f` mapa LV-426/xenos/cinemática/RTS · `27c354e` fix PHOTOREAL · `2d628ee` consola sandbox · `25829ad` modelos soldado/armas · `8bfe1c5` landmarks EARTH · `47c7d48` bench/--novsync · `e6da23d` perf GPU.

## Siguiente Paso Inmediato
- Correr `sandbox/bench.txt` en la UHD 620 y comparar con los valores previos; ajustar distancias de LOD si hace falta.
- Después, atacar los 1% lows.
