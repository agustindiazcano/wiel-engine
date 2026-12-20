# LASTCONTEXT.md — Último Contexto de Sesión

> **Última actualización**: 2026-12-20 03:39 (ART)

## Estado Actual del Proyecto
- **Proyecto**: `toaster_engine` — Motor gráfico 3D desde cero en **Rust + WGSL (`wgpu` 24, `winit` 0.30, `glam` 0.29)** optimizado a nivel máquina para volar en PCs de bajos recursos ("tostadoras") con estética táctica *Men of War*.
- **Plan de Optimización Top 1% (`docs/OPTIMIZATION_PLAN.md`)**: **COMPLETADO (Fases 1, 2, 3.1 y 3.2)** con revisión manual del coordinador tras cada ola de subagentes **Gemini Helium (High)** y commits atómicos locales en `main`.
  - Durante la revisión de Ola A se detectó y corrigió un bug de `hud_pipeline` (había perdido `ALPHA_BLENDING` y tenía `cull_mode: Front` por un reemplazo duplicado en `renderer.rs`).
  - Durante la revisión de Ola B se verificó la matemática right-handed de `rot_x`/`rot_y` en `zombie.wgsl` y el layout exacto de 32 bytes de `ZombieInstanceRaw`.

## Últimos Commits Atómicos en `main`
- `perf(gpu-anim): single-instance 32B GPU-animated zombies in 1 draw call`
- `62f9773` `perf(zombie,build): convert zombies to SoA layout and enable native CPU codegen with fat LTO`
- `bd5e495` `perf(world): precompute static InstanceRaw and index static colliders in flat grid`
- `642df79` `perf(spatial): replace HashMap grid with flat 64x64 CSR counting-sort array`
- `a314026` `perf(gpu): early-out PCF shadows, opaque 3D pass, u16 indices, 20B Vertex, and shadow culling`
- `119cd85` `docs: add PENDING.md, LASTCONTEXT.md, and session protocol in AGENTS.md`

## Siguiente Paso Inmediato
- Finalizar compilación `cargo build --release` con `target-cpu=native` + `lto = "fat"` + `panic = "abort"`.
- Quedar a la espera de que el usuario pida **ejecutar el motor** para probarlo en vivo o conectar un repositorio Git remoto.
