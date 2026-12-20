# PENDING.md — Tareas Pendientes (Toaster Engine 3D)

> **Regla**: Leer este archivo al inicio de cada sesión y actualizarlo al completar o agregar tareas.

## En Curso (Prioridad Alta)
- [ ] **Ola A — Revisión y Commits Atómicos** (subagentes Helium High ejecutándose en paralelo):
  - [ ] Fase 1.1–1.5 (GPU): early-out PCF 3×3 en `main.wgsl`, desactivar blending opaco, índices `u16`, `Vertex` empaquetado 20B, culling de sombras desacoplado.
  - [ ] Fase 2.1–2.2 (CPU): Grid Plano CSR 16 KB (L1) en `spatial.rs`, `InstanceRaw` precalculado y grilla estática de colisiones en `world.rs`.
  - [ ] Fase 2.3 + 3.2 (CPU/Build): `ZombieManager` en SoA (`zombie.rs`), `.cargo/config.toml` (`-C target-cpu=native`) y `Cargo.toml` (`lto = "fat"`, `panic = "abort"`).
- [ ] **Ola B — Fase 3.1 (GPU-Driven Animation)**:
  - [ ] Unificar malla de zombie en 1 sola malla (`MeshId::ZombieUnified`) con `part_id` en el 4º byte de `Vertex.normal`.
  - [ ] Instancia compacta de 32 bytes para zombies (`ZombieInstanceRaw`) + shader de animación procedural en GPU (`zombie.wgsl` / `zombie_shadow.wgsl`) → **6× menos instancias y 15× menos tráfico PCIe**.
- [ ] **Compilación `--release` final y benchmark local**:
  - [ ] Verificar `target/release/toaster_engine.exe` sin warnings ni errores.
  - [ ] Ejecutar el juego cuando el usuario lo pida y medir FPS / frametime / draw calls reales.

## Pendiente (Siguiente Iteración)
- [ ] **Conectar repositorio remoto Git** (`git remote add origin ...` y `git push -u origin main`) cuando el usuario provea la URL.
- [ ] **Fase 3.3 (Opcional)**: Paralelización multi-core del bucle SoA de zombies para >2.000 entidades simultáneas.
- [ ] **PGO (Profile-Guided Optimization)**: Script opcional para compilar con perfiles reales de ejecución.
- [ ] **Mejoras de Gameplay / Audio** (cuando el usuario lo indique): sonido procedural, más armas, destrucción de cobertura o mapa ampliado.
