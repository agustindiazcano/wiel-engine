# LASTCONTEXT.md — Último Contexto (Wiel Engine, el motor)

> **Última actualización**: 2026-12-23 (ART)

## Motor y juego en repositorios separados (2026-12-23)
- Este repo quedó solo con la librería `wiel_engine`. El juego vive en https://github.com/agustindiazcano/wiel-rts y usa la etiqueta `v0.1.1`, la primera con licencia (MIT).
- El motor se llamaba Toaster Engine (`toaster_engine`). `TOASTER` sigue siendo el modo gráfico rápido.
- El historial del juego anterior a la separación está en este repo: `git log -- game src/game`.
- `bench/realmap`, que mide el juego contra Three.js, se mudó al juego.

## Últimos cambios del motor (2026-12-22)
- `Content` registra mallas, rigs, criaturas y personajes; `SceneLook` trae luz, cielo y vista; `Options` reemplaza la lectura de argumentos.
- `submit_sprite`: humo, fuego y halos suaves. `View`: vista térmica y visión nocturna.
- `CharacterFiles::recolored` cambia los colores de una textura BC1 sin decodificarla.
- Presentación pareja: la CPU va como máximo un cuadro por delante de la GPU (`Renderer::acquire`).
- Los docs de rendimiento citan mapas y rutas de cuando el juego estaba acá.

## Siguiente paso
- Revisar la API pública (ver `PENDING.md`).
