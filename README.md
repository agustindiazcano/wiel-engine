# Toaster Engine 3D

Motor gráfico 3D experimental escrito **desde cero en Rust + WGSL (`wgpu`)**, enfocado en alcanzar **rendimiento extremo (Top 1%) en PCs de bajos recursos ("tostadoras")** manteniendo una estética táctica nítida inspirada en *Men of War*.

El repositorio tiene dos paquetes: la librería del motor (`src/`) y, en `game/`, un prototipo jugable de supervivencia táctica 3D con un campo de batalla procedural, soldado jugable y oleadas escalables de zombies.

## Filosofía del Motor
- **Forward Rendering liviano en `wgpu`**: soporte nativo para DirectX 12, Vulkan y fallback OpenGL sin la sobrecarga de pipelines deferred ni raytracing.
- **GPU Instancing masivo**: cientos de entidades, props y partículas renderizados en una fracción mínima de *draw calls*.
- **Estética *Men of War* económica**: luz direccional cálida + sombra *shadow map* 1024×1024 con PCF 3×3 y *texel snapping* + iluminación hemisférica (cielo frío / tierra cálida) + niebla atmosférica + *tone mapping* ACES.
- **Geometría generada por código**: los personajes y props principales salen de `game/tools/models` como glTF y van embebidos en el ejecutable; el resto se genera al arrancar. Sin mallas ni texturas de terceros.
- **Optimización orientada a hardware**: diseño orientado a datos (cache-friendly), *frustum culling* en CPU, grilla espacial $O(1)$ y hoja de ruta hacia optimización a nivel máquina (ver [docs/OPTIMIZATION_PLAN.md](docs/OPTIMIZATION_PLAN.md)).

## Requisitos
- [Rust](https://www.rust-lang.org/) (edición 2021+, probado con `rustc 1.99`)
- GPU compatible con DX12, Vulkan o OpenGL (incluye GPUs integradas antiguas).

## Compilar y Ejecutar
```powershell
# Compilar ejecutable nativo optimizado
cargo build --release

# Ejecutar el prototipo
.\target\release\toaster_game.exe
```

## Usar el motor en otro proyecto
```toml
[dependencies]
toaster_engine = { git = "https://github.com/agustindiazcano/wiel-engine" }
```
El ejemplo mínimo es [examples/hello.rs](examples/hello.rs): `cargo run --release --example hello`.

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
- [game/tools/models/README.md](game/tools/models/README.md): model generator (glTF and STL). References in [game/assets/models/REFERENCES.md](game/assets/models/REFERENCES.md).
- [AGENTS.md](AGENTS.md) — Contexto del proyecto, estándares de ingeniería y reglas de commits atómicos.
- [docs/OPTIMIZATION_PLAN.md](docs/OPTIMIZATION_PLAN.md) — Plan maestro de optimización a nivel máquina (GPU, CPU/SoA, SIMD, compilador).

## Recorridos sin ventana

```sh
cd game
cargo run --release -- --headless --script sandbox/patrol.txt
```

El recorrido ejecuta el juego sin ventana a 1280×720 y guarda los PNG en `game/sandbox/out/`. Sin `--headless` abre la ventana normal. El comando de consola `lineup` agrega cuatro hostiles con semilla fija delante del punto inicial; `cam hostile 0` encuadra el primero. `cam prop crate|tree|spire|egg N` inspecciona el escenario y `cam free` devuelve el control.
