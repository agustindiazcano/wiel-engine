# Toaster Engine 3D

Motor gráfico 3D experimental escrito **desde cero en Rust + WGSL (`wgpu`)**, enfocado en alcanzar **rendimiento extremo (Top 1%) en PCs de bajos recursos ("tostadoras")** manteniendo una estética táctica nítida inspirada en *Men of War*.

Incluye un prototipo jugable de supervivencia táctica 3D con un campo de batalla procedural, soldado jugable y oleadas escalables de zombies.

## Filosofía del Motor
- **Forward Rendering liviano en `wgpu`**: soporte nativo para DirectX 12, Vulkan y fallback OpenGL sin la sobrecarga de pipelines deferred ni raytracing.
- **GPU Instancing masivo**: cientos de entidades, props y partículas renderizados en una fracción mínima de *draw calls*.
- **Estética *Men of War* económica**: luz direccional cálida + sombra *shadow map* 1024×1024 con PCF 3×3 y *texel snapping* + iluminación hemisférica (cielo frío / tierra cálida) + niebla atmosférica + *tone mapping* ACES.
- **Geometría 100% procedural**: sin assets externos pesados, arranque instantáneo y binario nativo de ~5 MB.
- **Optimización orientada a hardware**: diseño orientado a datos (cache-friendly), *frustum culling* en CPU, grilla espacial $O(1)$ y hoja de ruta hacia optimización a nivel máquina (ver [docs/OPTIMIZATION_PLAN.md](docs/OPTIMIZATION_PLAN.md)).

## Requisitos
- [Rust](https://www.rust-lang.org/) (edición 2021+, probado con `rustc 1.99`)
- GPU compatible con DX12, Vulkan o OpenGL (incluye GPUs integradas antiguas).

## Compilar y Ejecutar
```powershell
# Compilar ejecutable nativo optimizado
cargo build --release

# Ejecutar el prototipo
.\target\release\toaster_engine.exe
```

## Controles del Prototipo (Jugador vs Zombies)
| Acción | Control |
|---|---|
| Moverse (relativo a cámara) | `W A S D` o Flechas |
| Apuntar en 3D | Mouse |
| Disparar | Click Izquierdo |
| Recargar / Reiniciar al morir | `R` (o `Enter` al morir) |
| Correr (gasta stamina) | `Shift` |
| Dash táctico | `Espacio` |
| Rotar cámara | `Q` / `E` o Click Derecho + arrastrar |
| Zoom | Rueda del mouse |
| Salir | `Esc` |

La barra de título muestra telemetría en vivo: **FPS, frametime (ms), Draw Calls, Instancias totales, Instancias culled, Oleada, Zombies, Kills, HP y Munición**.

## Documentación
- [AGENTS.md](AGENTS.md) — Contexto del proyecto, estándares de ingeniería y reglas de commits atómicos.
- [docs/OPTIMIZATION_PLAN.md](docs/OPTIMIZATION_PLAN.md) — Plan maestro de optimización a nivel máquina (GPU, CPU/SoA, SIMD, compilador).

## Recorrido visual de la patrulla

```sh
cargo run --release -- --headless --script sandbox/patrol.txt
```

El recorrido ejecuta el juego sin ventana a 1280×720 y guarda los PNG en `sandbox/out/`. Requiere un adaptador wgpu, por ejemplo Vulkan con Mesa lavapipe. Sin `--headless` abre la ventana normal. Para ver los cinco modelos ficticios en primera persona usá `sandbox/models_tour.txt`.

La patrulla lleva un respirador sellado y el escuadrón usa visores azules. El comando de consola `lineup` agrega cuatro variantes con semilla fija delante del punto inicial. Con la simulación congelada, `cam hostile 0` encuadra la primera. `cam prop crate 0`, `cam prop tree 0`, `cam prop spire 0` y `cam prop egg 0` permiten inspeccionar el escenario según el mapa. `cam free` devuelve el control.
