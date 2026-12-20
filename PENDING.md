# PENDING.md — Tareas Pendientes (Toaster Engine 3D)

> **Regla**: Leer este archivo al inicio de cada sesión y actualizarlo al completar o agregar tareas.

## Completado (Plan de Optimización Top 1% — Fases 1, 2 y 3.1/3.2)
- [x] **Fase 1.1–1.5 (GPU)** (`a314026`): early-out PCF 3×3 en `main.wgsl`, pase 3D opaco sin `ALPHA_BLENDING`, índices `u16`, `Vertex` empaquetado a 20 bytes (`Snorm8x4` + `Unorm8x4`) y *shadow frustum culling* desacoplado.
- [x] **Fase 2.2 (Spatial Grid)** (`642df79`): reemplazo de `HashMap` por **Grid Plano CSR 64×64 (16 KB L1-resident, cero allocations)**.
- [x] **Fase 2.1 (World)** (`bd5e495`): `InstanceRaw` precalculado + grilla estática de colisiones `for_each_in_radius`/`for_each_in_aabb` sin heap allocations.
- [x] **Fase 2.3 + 3.2 (SoA + Build Nativo)** (`62f9773`): `ZombieManager` en **Structure of Arrays (SoA)** + `.cargo/config.toml` (`-C target-cpu=native`) + `Cargo.toml` (`lto = "fat"`, `panic = "abort"`).
- [x] **Fase 3.1 (GPU-Driven Zombie Animation)** (`perf(gpu-anim)`): malla unificada `ZombieUnified` con `part_id` en `normal.w`, instancia compacta de **32 bytes** (`ZombieInstanceRaw` → **15× menos tráfico PCIe**) y animación procedural en `zombie.wgsl` / `zombie_shadow.wgsl` (**1 solo draw call** para toda la horda).

## En Curso / Próximo Paso Inmediato
- [ ] **Compilación `--release` nativa final**: verificar `target/release/toaster_engine.exe` compilado con `target-cpu=native` + `lto = "fat"`.
- [ ] **Prueba en vivo y medición de FPS**: ejecutar el juego cuando el usuario lo indique y verificar métricas reales (FPS, ms, draw calls, instancias, zombies simultáneos).

## Pendiente (Siguiente Iteración)
- [ ] **Conectar repositorio remoto Git** (`git remote add origin ...` y `git push -u origin main`) cuando el usuario provea la URL.
- [ ] **Limpieza de warnings menores**: eliminar los ~12 warnings de `dead_code` / re-exports no usados en `src/engine/`.
- [ ] **Fase 3.3 (Opcional)**: Paralelización multi-core del bucle SoA de zombies para >2.000 entidades simultáneas.
- [ ] **PGO (Profile-Guided Optimization)**: Script opcional para compilar con perfiles reales de ejecución.
- [ ] **Mejoras de Gameplay / Audio** (cuando el usuario lo indique): sonido procedural, más armas, destrucción de cobertura o mapa ampliado.
