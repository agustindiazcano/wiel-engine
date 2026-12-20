# AGENTS.md — Toaster Engine 3D

## Protocolo Obligatorio de Inicio y Cierre de Sesión
1. **Al iniciar CUALQUIER sesión**: leer obligatoriamente [PENDING.md](PENDING.md) y [LASTCONTEXT.md](LASTCONTEXT.md) antes de planificar o tocar código, para retomar el contexto exacto y las tareas pendientes.
2. **Al cerrar un hito o sesión**: actualizar [PENDING.md](PENDING.md) (tildando lo completado y agregando nuevos pendientes) y [LASTCONTEXT.md](LASTCONTEXT.md) (resumiendo el último estado, commits y siguiente paso inmediato).

## Contexto del Proyecto
**Toaster Engine 3D** (`toaster_engine`) es un motor gráfico 3D construido **desde cero en Rust + WGSL (`wgpu`)**, diseñado con una premisa clara:
- **Velocidad Top 1% en PCs de bajos recursos ("tostadoras")** aprovechando el hardware al límite (Data-Oriented Design, cache locality, SIMD, mínimo bandwidth PCIe/VRAM y compilación agresiva a código máquina nativo).
- **Sin resignar calidad visual**: estética táctica nítida estilo *Men of War* (sombras direccionales PCF, iluminación hemisférica cielo/tierra, niebla atmosférica, *tone mapping* fílmico ACES, siluetas claras y jugabilidad fluida con cientos/miles de entidades).
- **Ejecutable nativo autocontenido** (`target/release/toaster_engine.exe`) con geometría procedural y arranque instantáneo.

## Arquitectura Actual
```text
src/
├── main.rs                  # Event loop winit 0.30, telemetría FPS/draw calls en ventana
├── engine/
│   ├── mod.rs               # Fachada y re-exports del motor
│   ├── types.rs             # Contratos POD (Vertex, InstanceRaw, SceneUniform, HudVertex, MeshId)
│   ├── math.rs              # Transform, Aabb, Ray, Frustum (wgpu clip-space [0,1])
│   ├── camera.rs            # Cámara táctica estilo Men of War (órbita, zoom, raycast)
│   ├── input.rs             # Estado de teclado y mouse
│   ├── spatial.rs           # Spatial Hash Grid 2D (XZ) para queries O(1)
│   ├── mesh.rs              # Generador procedural de mallas 3D y terreno
│   ├── renderer.rs          # Forward Renderer en wgpu (shadow pass, main pass, HUD 2D)
│   └── shaders/
│       ├── shadow.wgsl      # Depth pass instanciado (shadow map 1024x1024)
│       ├── main.wgsl        # Iluminación direccional + PCF 3x3 + hemisférica + niebla + ACES
│       └── hud.wgsl         # Overlays 2D en 1 draw call
└── game/
    ├── mod.rs               # Orquestación de juego, controles y loop
    ├── world.rs             # Campo de batalla táctico 100x100m (props, colliders)
    ├── player.rs            # Soldado articulado, movimiento WASD, apuntado, disparo, dash
    ├── zombie.rs            # Oleadas de zombies (Shambler, Runner, Brute), IA y separación
    └── effects.rs           # Trazadoras emisivas, partículas con rebote y HUD táctico 2D
docs/
└── OPTIMIZATION_PLAN.md     # Plan de optimización Top 1% a nivel máquina (CPU + GPU + compilador)
```

## Principios de Ingeniería y Performance ("Lenguaje Máquina")
Todo agente o desarrollador que trabaje en este repo debe respetar estas reglas:
1. **Cero asignaciones (`malloc`/heap) en el hot loop**: nunca crear `Vec`, `String` ni `HashMap` nuevos por frame; reutilizar buffers prealocados (`clear()` manteniendo capacidad).
2. **Data-Oriented Design (SoA > AoS)**: para entidades masivas (zombies, partículas, proyectiles), priorizar arreglos contiguos amigables con **L1/L2 cache** y auto-vectorización **SIMD (SSE4.2 / AVX2 / FMA)**.
3. **Mínimo tráfico CPU → GPU**: compactar vértices e instancias al mínimo de bytes posible; usar GPU instancing y evitar recomputar matrices estáticas.
4. **Cero desperdicio en shaders**: evitar lecturas de textura innecesarias (ej. early-out en PCF), evitar alpha blending en geometría opaca, minimizar divergencia de warps/wavefronts.
5. **Compatibilidad con tostadoras**: cualquier optimización avanzada (compute culling, indirect draw, AVX2) debe mantener compatibilidad limpia con GPUs integradas antiguas y fallbacks seguros en `wgpu`.
6. **Medir antes y después**: toda optimización debe reflejarse en métricas reales (FPS, CPU frame time ms, GPU draw calls, instancias activas, bytes subidos por frame).

## Flujo de Trabajo con Git y Commits Atómicos
Trabajamos **estrictamente con commits atómicos locales** (antes y después de conectar un repositorio remoto):
1. **Un commit = un cambio lógico completo y compilable**: nunca mezclar refactor, nueva feature y docs en un mismo commit.
2. **Validación obligatoria antes de commitear**:
   - Ejecutar `cargo check` (y `cargo test` cuando haya tests) antes de cada commit.
   - El código commiteado siempre debe compilar sin errores.
3. **Convención de mensajes (Conventional Commits)**:
   - `feat(scope): ...` — nueva funcionalidad
   - `perf(scope): ...` — optimización de rendimiento medible
   - `fix(scope): ...` — corrección de bug
   - `refactor(scope): ...` — reestructuración sin cambio de comportamiento
   - `docs: ...` — documentación (`README.md`, `AGENTS.md`, planes)
   - `chore: ...` — configuración de build, dependencias, gitignore
4. **Avances incrementales**: al ejecutar planes multi-paso (como `docs/OPTIMIZATION_PLAN.md`), cada hito o sub-optimización completada y verificada debe quedar registrada en su propio commit atómico.
5. **No commitear artefactos de build**: `/target` y binarios compilados permanecen ignorados en `.gitignore`.
