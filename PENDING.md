# PENDING.md — Tareas Pendientes (Toaster Engine 3D)

> **Regla**: Leer este archivo al inicio de cada sesión y actualizarlo al completar o agregar tareas.

## Completado
- [x] **Plan de Optimización Top 1% (Fases 1, 2, 3.1 y 3.2)**: GPU early-out PCF, pase 3D opaco, índices `u16`, `Vertex` 20B, shadow culling desacoplado, Grid Plano CSR 16 KB (L1), `World` precalculado + grilla estática, `ZombieManager` SoA, animación de zombies en GPU con 1 instancia de 32 B y build nativo (`-C target-cpu=native`, `lto = "fat"`, `panic = "abort"`).
- [x] **Menú de Pausa con `Esc`** (`font.rs`, `menu.rs`, `game/mod.rs`, `main.rs`): fuente bitmap 5×7 procedural en 1 draw call, pausa limpia, navegación con mouse y teclado, selector de modo gráfico, hora del día, reiniciar y salir del juego.
- [x] **Modo Gráfico Dual + Hora del Día**:
  - `TOASTER (OPTIMAL)` como modo por defecto al iniciar (0 pases extra, máxima velocidad).
  - `PHOTOREAL (EXPERIMENTAL)` con texturas PBR procedurales 256×256×4 (`albedo/roughness` + `normal/AO/height`), **Parallax Occlusion Mapping (8 pasos)**, **Cook-Torrance GGX**, **sombras PCF 5×5 Poisson rotadas**, linterna táctica dinámica, fogonazo puntual y **HDR Bloom / Glow** (`Rgba16Float` + blur separable + ACES).
  - Selector en vivo de **Hora del Día**: `DAY`, `SUNSET`, `NIGHT` (en ambos modos gráficos).

## En Curso / Próximo Paso Inmediato
- [ ] **Prueba en vivo y medición de FPS**: ejecutar `target/release/toaster_engine.exe` cuando el usuario lo indique y validar ambos modos (`TOASTER` vs `PHOTOREAL`) y las 3 horas del día (`DAY` / `SUNSET` / `NIGHT`).

## Pendiente (Siguiente Iteración)
- [ ] **Conectar repositorio remoto Git** (`git remote add origin ...` y `git push -u origin main`) cuando el usuario provea la URL.
- [ ] **Limpieza de warnings menores**: eliminar los ~13 warnings de `dead_code` / re-exports no usados en `src/engine/`.
- [ ] **Fase 3.3 (Opcional)**: Paralelización multi-core del bucle SoA de zombies para >2.000 entidades simultáneas.
- [ ] **PGO (Profile-Guided Optimization)**: Script opcional para compilar con perfiles reales de ejecución.
- [ ] **Mejoras de Gameplay / Audio** (cuando el usuario lo indique): sonido procedural, más armas, destrucción de cobertura o mapa ampliado.
