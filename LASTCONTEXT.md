# LASTCONTEXT.md — Último Contexto de Sesión

> **Última actualización**: 2026-12-20 03:54 (ART)

## Estado Actual del Proyecto
- **Proyecto**: `toaster_engine` — Motor gráfico 3D desde cero en **Rust + WGSL (`wgpu` 24, `winit` 0.30, `glam` 0.29)**.
- **Modo por defecto**: **`TOASTER (OPTIMAL)`** (bare-metal, 0 pases extra, 20 B `Vertex`, 32 B `ZombieInstanceRaw` en GPU, Grid Plano CSR 16 KB en L1, SoA, `-C target-cpu=native` + `lto = "fat"`).
- **Modo experimental**: **`PHOTOREAL (EXPERIMENTAL)`** activable en vivo desde el menú **`Esc`** con texturas PBR procedurales (`Texture2DArray` 256×256×4), **Parallax Occlusion Mapping (POM 8 pasos)**, **Cook-Torrance GGX**, **sombras PCF 5×5 Poisson**, linterna táctica + fogonazo dinámico y **HDR Bloom / Glow**.
- **Hora del día**: selector en vivo **`DAY` / `SUNSET` / `NIGHT`** desde el menú `Esc` (en noche se activa la linterna táctica del soldado y el brillo de trazadoras/fogonazos).
- **Menú `Esc`**: pausa la simulación y permite elegir Resume, Graphics Mode, Time of Day, Restart Battle o Exit Game (con mouse o teclado).

## Siguiente Paso Inmediato
- Finalizar compilación `--release` nativa con todas las nuevas features y quedar listo para ejecutar el juego cuando el usuario lo pida.
