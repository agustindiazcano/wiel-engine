# PENDING.md — Tareas Pendientes (Toaster Engine 3D)

> **Regla**: Leer este archivo al inicio de cada sesión y actualizarlo al completar o agregar tareas.

## Completado
- [x] **Plan de Optimización Top 1% (Fases 1, 2, 3.1 y 3.2)**: GPU early-out PCF, pase 3D opaco, índices `u16`, `Vertex` 20B, shadow culling desacoplado, Grid Plano CSR 16 KB (L1), `World` precalculado + grilla estática, `ZombieManager` SoA, animación de zombies en GPU con 1 instancia de 32 B y build nativo (`-C target-cpu=native`, `lto = "fat"`, `panic = "abort"`).
- [x] **Menú de Pausa (`Esc`) + Modo Gráfico Dual + Hora del Día**: `TOASTER (OPTIMAL)` por defecto, `PHOTOREAL (EXPERIMENTAL)` (PBR procedural + Parallax Occlusion Mapping + GGX + PCF 5×5 + HDR Bloom), y `DAY` / `SUNSET` / `NIGHT` con linterna táctica y fogonazo dinámico.
- [x] **Modo Primera Persona (FPS) con tecla `C`** (`camera.rs`, `input.rs`, `player.rs`, `main.rs`): alterna entre cámara táctica 3ª persona y FPS con *mouse-look* 360° (bloqueo/liberación automática del cursor), *viewmodel* 3D del arma con retroceso y mira centrada.
- [x] **5 Armas Desbloqueables (`1–5`)** (`weapons.rs`, `player.rs`, `effects.rs`, `zombie.rs`): **Pistola**, **SMG**, **Fusil de Asalto**, **Lanzallamas** (daño AoE en cono + chorro de partículas HDR emisivas) y **M249 SAW** (100 balas).
- [x] **Economía (Oro y XP/Niveles), Escuadrón Aliado y Tienda (`B` / `Tab`)** (`allies.rs`, `shop.rs`, `game/mod.rs`): recompensa en oro/XP por baja y por oleada, subida de nivel (+15 HP máx., +10% daño), compra de soldados aliados IA con casco azul táctico que te siguen y disparan zombies, compra de armas, +100 XP y botiquín.

## En Curso / Próximo Paso Inmediato
- [ ] **Prueba en vivo y medición de FPS**: ejecutar `target/release/toaster_engine.exe` cuando el usuario lo indique y probar FPS (`C`), Tienda (`B`), Escuadrón Aliado, 5 armas y `TOASTER` vs `PHOTOREAL` en Día/Atardecer/Noche.

## Pendiente (Siguiente Iteración)
- [ ] **Conectar repositorio remoto Git** (`git remote add origin ...` y `git push -u origin main`) cuando el usuario provea la URL.
- [ ] **Limpieza de warnings menores**: eliminar warnings de `dead_code` / re-exports no usados en `src/engine/`.
- [ ] **Fase 3.3 (Opcional)**: Paralelización multi-core del bucle SoA de zombies para >2.000 entidades simultáneas.
- [ ] **Audio procedural / SFX** (disparos, lanzallamas, compras, oleadas) cuando el usuario lo indique.
