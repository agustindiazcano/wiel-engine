# Wiel Engine

Motor gráfico 3D escrito en **Rust + WGSL (`wgpu`)**, pensado para andar rápido en PCs de bajos recursos con una estética táctica nítida inspirada en *Men of War*.

Este repositorio es **solo el motor**, como librería. El juego que lo usa es [Wiel RTS](https://github.com/agustindiazcano/wiel-rts).

## Para la web: wiel3d
El mismo motor como librería de JavaScript y TypeScript, con WebGPU y WebGL2: ver [web/npm/README.md](web/npm/README.md).
```sh
npm install https://github.com/agustindiazcano/wiel-engine/releases/download/wiel3d-v0.2.0/wiel3d-0.2.0.tgz
```

## Para Rust
```toml
[dependencies]
wiel_engine = { git = "https://github.com/agustindiazcano/wiel-engine", tag = "v0.1.1" }
```

La escena mínima está en [examples/hello.rs](examples/hello.rs):
```sh
cargo run --release --example hello              # abre una ventana; Tab cambia el modo gráfico
cargo run --release --example hello -- foto.png  # dibuja un cuadro sin ventana
```

La API todavía puede cambiar entre versiones: conviene fijar un `tag`.

## Filosofía del Motor
- **Forward Rendering liviano en `wgpu`**: soporte nativo para DirectX 12, Vulkan y fallback OpenGL sin la sobrecarga de pipelines deferred ni raytracing.
- **GPU Instancing masivo**: cientos de entidades, props y partículas renderizados en una fracción mínima de *draw calls*.
- **Estética *Men of War* económica**: luz direccional cálida + sombra *shadow map* 1024×1024 con PCF 3×3 y *texel snapping* + iluminación hemisférica (cielo frío / tierra cálida) + niebla atmosférica + *tone mapping* ACES.
- **Geometría por código o glTF**: constructor de mallas con biseles, lofts y oclusión horneada, más un importador de `.glb`. LOD y sombras automáticos.
- **Optimización orientada a hardware**: diseño orientado a datos (cache-friendly), *frustum culling* en CPU, grilla espacial $O(1)$ y hoja de ruta hacia optimización a nivel máquina (ver [docs/OPTIMIZATION_PLAN.md](docs/OPTIMIZATION_PLAN.md)).

## Requisitos
- [Rust](https://www.rust-lang.org/) (edición 2021+, probado con `rustc 1.99`)
- GPU compatible con DX12, Vulkan o OpenGL (incluye GPUs integradas antiguas).

- Un compilador de C++ (lo necesita `meshopt`); en Windows, las Build Tools de Visual Studio.
- El sonido funciona solo en Windows; en otros sistemas el motor corre en silencio.

## Licencia
[MIT](LICENSE): se puede usar en proyectos libres o comerciales manteniendo el aviso de autoría.

## Documentación
- [AGENTS.md](AGENTS.md): qué va en el motor y qué en el juego, arquitectura y reglas.
- [docs/PERFORMANCE_ARCHITECTURE.md](docs/PERFORMANCE_ARCHITECTURE.md): diseño y mediciones de rendimiento.
- [docs/OPTIMIZATION_PLAN.md](docs/OPTIMIZATION_PLAN.md): plan de optimización.
