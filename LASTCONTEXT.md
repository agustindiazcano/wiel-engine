# LASTCONTEXT.md — Último Contexto de Sesión

> **Última actualización**: 2026-12-20 04:08 (ART)

## Estado Actual del Proyecto
- **Proyecto**: `toaster_engine` — Motor gráfico 3D desde cero en **Rust + WGSL (`wgpu` 24, `winit` 0.30, `glam` 0.29)**.
- **Cámaras (`C`)**:
  - **3ª Persona Táctica** (por defecto, estilo *Men of War*, órbita `Q/E` o click derecho, zoom rueda).
  - **1ª Persona (FPS)** al apretar **`C`**: *mouse-look* 360° con captura automática del cursor (`DeviceEvent::MouseMotion`), *viewmodel* 3D del arma con retroceso, mira centrada y linterna apuntando al frente.
- **Armas (`1–5`)**: **Pistola** (inicial), **SMG** (`100G`), **Fusil de Asalto** (`220G`), **Lanzallamas** (`340G`, daño en cono + fuego emisivo HDR) y **M249 SAW** (`500G`, cargador de 100).
- **Tienda (`B` / `Tab`) + Progresión**: Oro y XP por cada zombie y oleada, subida de nivel (+15 HP máx., +10% daño), compra de armas, **contratar soldados aliados IA (`120G`)**, comprar `+100 XP (80G)` y botiquín `+50 HP (60G)`.
- **Menú de Pausa (`Esc`)**: Resume, Graphics (`TOASTER OPTIMAL` / `PHOTOREAL EXPERIMENTAL`), Time of Day (`DAY` / `SUNSET` / `NIGHT`), Restart y Exit Game.

## Siguiente Paso Inmediato
- Finalizar compilación `--release` nativa de `target/release/toaster_engine.exe` y quedar listo para ejecutarlo cuando el usuario lo pida.
