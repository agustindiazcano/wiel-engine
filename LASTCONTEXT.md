# LASTCONTEXT.md — Último Contexto (Wiel Engine, el motor)

> **Última actualización**: 2026-12-23 (ART)

## Depth prepass en PHOTOREAL (2026-12-23, rama `perf/depth-prepass`, sin unir)
- Las mallas instanciadas escriben primero su profundidad (`Stage::DepthPrepass` en `renderer.rs`). TOASTER no cambia. `omit prepass` lo apaga para medir.
- Mejora de 2 a 12 % en el pase principal; en EARTH no es concluyente. Probado solo en Vulkan.
- Para medir en la UHD 620: alternar en una misma corrida y comparar cada bloque con sus vecinos. Un control idéntico a la base llegó a diferir 6 %.
- Siguiente paso: unir, etiquetar una versión nueva y actualizar `tag` en el juego.

## Motor y juego en repositorios separados (2026-12-23)
- Este repo quedó solo con la librería `wiel_engine`. El juego vive en https://github.com/agustindiazcano/wiel-rts y usa la etiqueta `v0.1.1`, la primera con licencia (MIT).
- El motor se llamaba Toaster Engine (`toaster_engine`). `TOASTER` sigue siendo el modo gráfico rápido.
- El historial del juego anterior a la separación está en este repo: `git log -- game src/game`.
- `bench/realmap`, que mide el juego contra Three.js, se mudó al juego.

## wiel3d, el motor para la web (2026-12-23)
- `web/` compila el motor a WASM con una API corta en JavaScript. Dos núcleos: WebGPU y WebGL2; cada navegador baja solo el suyo.
- Probado instalado en un proyecto vacío con Vite 7 y TypeScript, y en Chrome 159 sobre una UHD 620. No se probó en Firefox, Safari ni celulares.
- Cambios en el motor: `Renderer::with_surface`, `Renderer::set_meshes`, `Options::lazy`, vista sRGB para los canvas y `mesh/simplify_web.rs` en lugar de `meshopt`.

## Últimos cambios del motor (2026-12-22)
- `Content` registra mallas, rigs, criaturas y personajes; `SceneLook` trae luz, cielo y vista; `Options` reemplaza la lectura de argumentos.
- `submit_sprite`: humo, fuego y halos suaves. `View`: vista térmica y visión nocturna.
- `CharacterFiles::recolored` cambia los colores de una textura BC1 sin decodificarla.
- Presentación pareja: la CPU va como máximo un cuadro por delante de la GPU (`Renderer::acquire`).
- Los docs de rendimiento citan mapas y rutas de cuando el juego estaba acá.

## Siguiente paso
- Revisar la API pública (ver `PENDING.md`).
