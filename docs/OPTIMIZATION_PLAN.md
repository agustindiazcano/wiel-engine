# Plan de Optimización Top 1% — Nivel Máquina ("Bare-Metal Toaster")

Este documento detalla la hoja de ruta técnica para llevar **Toaster Engine 3D** al **Top 1% mundial de rendimiento en hardware modesto**, **sin resignar calidad visual** (de hecho, mejorando estabilidad de sombras, nitidez y densidad de hordas).

Cada punto está diseñado para implementarse y validarse como **un commit atómico independiente** (`perf(...): ...`).

---

## Objetivos de Rendimiento (Hardware Tostadora / iGPU)
| Métrica | Estado Actual (Prototipo v0.1) | Meta Top 1% |
|---|---|---|
| Zombies simultáneos a 60+ FPS (iGPU) | ~150–250 | **1.000–2.500+** |
| CPU frame time (simulación + culling) | ~2–4 ms con 200 zombies | **< 0.5 ms con 1.000 zombies** |
| Bytes subidos CPU→GPU por zombie | 480 B (6 instancias × 80 B) | **32 B (1 instancia GPU-animated) → 15× menos** |
| Bandwidth de índices GPU | `u32` (4 B/índice) | **`u16` (2 B/índice) → 2× menos** |
| Bandwidth de vértices GPU | 36 B/vértice (`3×vec3<f32>`) | **20–24 B/vértice (empaquetado) → ~40% menos** |
| Lecturas de shadow map en caras oscuras | 9 taps PCF siempre | **0 taps (early-out) → ~40% menos bandwidth** |
| Chequeos de colisión estática / zombie | ~250 AABB lineales × 2 pasadas | **2–4 AABB vía grid plano CSR → ~50× más rápido** |

---

## Fase 1 — Ganancias Inmediatas en GPU (Cero Pérdida Visual)

### 1.1 `perf(shader): early-out PCF shadow sampling on back-lit and out-of-bounds fragments`
- **Problema**: `main.wgsl` ejecuta 9 `textureSampleCompareLevel` por píxel incluso cuando `n_dot_l <= 0.001` (caras que miran en contra del sol ya están 100% en sombra propia) o cuando el píxel cae fuera del frustum del *shadow map*.
- **Solución**: Cortocircuitar `sample_shadow_pcf` antes del bucle 3×3 cuando `n_dot_l <= 0.001` (retornar `0.0`) o `!in_bounds` (retornar `1.0`).
- **Impacto**: **-35% a -50% de lecturas de textura** en el pase principal con resultado visual idéntico bit-a-bit.

### 1.2 `perf(renderer): disable alpha blending on opaque 3D pass`
- **Problema**: `main_pipeline` tiene `BlendState::ALPHA_BLENDING` activado para toda la geometría 3D opaca (terreno, muros, árboles, zombies).
- **Solución**: Usar `blend: None` (`ColorTargetState` opaco) en `main_pipeline`. Esto habilita compresión de color por hardware (DCC/CCS), escrituras rápidas de ROP y mejor eficiencia de *Early-Z* en GPUs integradas (Intel UHD / AMD Vega).
- **Impacto**: Mejora directa de *fill-rate* en resoluciones 1080p/720p en iGPUs.

### 1.3 `perf(renderer): switch mesh index buffers from u32 to u16`
- **Problema**: Todas las mallas tienen < 65.535 vértices (el terreno 80×80 tiene 6.561), pero los índices se almacenan en `u32`.
- **Solución**: Usar `Vec<u16>` + `wgpu::IndexFormat::Uint16`.
- **Impacto**: **50% menos memoria y ancho de banda** en el *Input Assembler* de la GPU.

### 1.4 `perf(mesh): pack Vertex to 20 bytes (f32x3 pos + snorm8x4 normal + unorm8x4 color)`
- **Problema**: `Vertex` pesa 36 bytes (`pos: [f32;3]`, `normal: [f32;3]`, `color: [f32;3]`).
- **Solución**: Empaquetar `normal` en `[i8; 4]` (`Snorm8x4`, precisión > 1/127 más que suficiente para *low-poly* estilizado) y `color` en `[u8; 4]` (`Unorm8x4`). Total: **20 bytes/vértice** (alineado a 4 bytes).
- **Impacto**: **44% menos tráfico de vértices en VRAM/L2** de la GPU.

### 1.5 `perf(renderer): decouple shadow frustum culling from camera frustum`
- **Problema**: El pase de sombras hoy solo dibuja lo que sobrevivió al frustum de cámara (puede hacer desaparecer sombras de árboles altos justo fuera del borde, y dibuja objetos lejanos innecesarios).
- **Solución**: Hacer culling de sombras contra el AABB del *shadow map* (`camera_target ± 42m`), con `FrontFace` culling en el shadow pass (reduce *shadow acne* sin subir el bias).
- **Impacto**: Sombras visualmente más estables + menos vértices en el shadow pass.

---

## Fase 2 — Nivel Máquina en CPU (Data-Oriented Design, Cache L1 y Zero-Heap)

### 2.1 `perf(world): precompute static InstanceRaw and index static colliders in flat grid`
- **Problema**: `World::render` recalcula `Mat4::from_scale_rotation_translation` para ~250 props inmóviles cada frame, y `World::resolve_circle` recorre todos los props linealmente por cada zombie.
- **Solución**:
  - Precalcular `InstanceRaw` una sola vez en `World::generate()`.
  - Indexar todos los colliders estáticos en una **grilla plana estática** (sin `HashMap`, puro array contiguo `Vec<u32>`).
- **Impacto**: Colisiones mundo-zombie **~50× más rápidas** y cero cálculo matricial para props estáticos.

### 2.2 `perf(spatial): replace HashMap SpatialGrid with flat CSR counting-sort array`
- **Problema**: `HashMap<(i32, i32), Vec<usize>>` sufre *hashing*, indirecciones de punteros (*pointer chasing*) y fallos de caché L1/L2.
- **Solución**: Implementar un **Grid Plano de tamaño fijo** (ej. 64×64 celdas cubriendo 128×128m → 4.096 celdas = **16 KB, cabe entero en caché L1!**) usando *counting sort* / prefix-sum (`cell_offsets: [u32; 4097]`, `sorted_ids: Vec<u32>`).
- **Impacto**: **0 allocations, 0 hashing, 100% secuencial en L1/L2**, acelerando separación de hordas y raycasts de balas en **5×–10×**.

### 2.3 `perf(zombie): convert Zombie storage from AoS to Structure of Arrays (SoA)`
- **Problema**: Un `struct Zombie` grande mezcla datos calientes de física (`pos`, `vel`, `radius`) con datos fríos (`kind`, `tint_var`, `attack_cooldown`, `death_timer`). Al iterar física se desperdicia el 70% de cada línea de caché (64 bytes).
- **Solución**: Separar en arreglos paralelos contiguos (`pos_x: Vec<f32>`, `pos_z: Vec<f32>`, `vel_x: Vec<f32>`, `vel_z: Vec<f32>`, `radius: Vec<f32>`, `hp: Vec<f32>`, `flags: Vec<u8>`, etc.).
- **Impacto**: Permite al compilador LLVM emitir instrucciones **SIMD AVX2/SSE (8 floats por ciclo)** automáticamente en los bucles de movimiento, separación y frustum culling.

---

## Fase 3 — Animación en GPU (15× Menos Tráfico) y Código Máquina Nativo

### 3.1 `perf(gpu-anim): single-instance GPU procedural animation for zombies (6x fewer instances)`
- **Problema**: Cada zombie emite **6 instancias × 80 bytes = 480 bytes** por frame (torso, cabeza, 4 extremidades). 1.000 zombies = 6.000 instancias y ~480 KB/frame.
- **Solución**:
  - Unificar el modelo del zombie en **1 sola malla** con un atributo `part_id: u8` (0=torso, 1=cabeza, 2=brazo izq, 3=brazo der, 4=pierna izq, 5=pierna der) empaquetado en el 4º byte de `normal`.
  - Enviar **1 instancia compacta de 32 bytes** por zombie: `pos_xz + height`, `yaw + scale`, `walk_phase + death_t`, `packed_rgba_flash`.
  - El vertex shader rota brazos/piernas/torso con `sin(walk_phase)` en GPU en 4 instrucciones ALU.
- **Impacto**: **6× menos CPU, 6× menos instancias, 15× menos ancho de banda PCIe** → habilita **2.000+ zombies animados** en tostadoras con exactamente la misma calidad visual.

### 3.2 `perf(build): native machine-code compilation (AVX2/FMA, fat LTO, panic=abort, PGO)`
- **Solución**:
  - Configurar `.cargo/config.toml` para perfil de máximo rendimiento local:
    - `rustflags = ["-C", "target-cpu=native"]` (genera instrucciones nativas exactas del CPU: AVX2, FMA, BMI2, POPCNT en vez de SSE2 genérico de 2003).
  - En `Cargo.toml` (`[profile.release]`):
    - `lto = "fat"` (optimización inter-crate completa en LLVM, incluyendo `glam` y `wgpu`).
    - `panic = "abort"` (elimina tablas de unwinding y habilita más inlining/vectorización).
    - `codegen-units = 1` + `opt-level = 3`.
  - Script opcional de **PGO (Profile-Guided Optimization)** (`cargo pgo`) para optimizar predicción de saltos (*branch prediction*) y layout de instrucciones I-Cache en los bucles reales de combate.

### 3.3 `perf(threading): parallel zombie AI & culling across CPU cores` (Opcional para >2.000 entidades)
- Con el SoA + Grid Plano CSR ya listo, el bucle de steering/separación es *read-only* sobre posiciones del frame anterior y *write-only* sobre velocidades → paralelizable sin locks con `rayon` (o thread pool mínimo propio) en chunks de 256 zombies.

---

## Orden de Ejecución Recomendado (Commits Atómicos)
1. **Fase 1 (1.1 → 1.5)**: Menor complejidad, mayor retorno inmediato en GPU integrada.
2. **Fase 2 (2.1 → 2.3)**: Convierte la simulación en *bare-metal* cache-friendly.
3. **Fase 3 (3.1 → 3.2)**: Escala el motor a miles de zombies con 1 instancia/zombie y código máquina nativo (`target-cpu=native` + `lto=fat`).
