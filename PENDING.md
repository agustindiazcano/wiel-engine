# PENDING.md — Tareas Pendientes (Wiel Engine, el motor)

> **Regla**: leer este archivo al inicio de cada sesión y actualizarlo al completar o agregar tareas. Lo que es del juego va en el `PENDING.md` de `wiel-rts`.

- [ ] 🔴 **Elegir la licencia** (la decide el autor): sin licencia, nadie más tiene permiso para usar el motor.
- [ ] 🔴 **PHOTOREAL a 60 FPS sostenidos**: en frío llega (GPU ~12 ms); a los pocos segundos la GPU baja de frecuencia y la misma escena cuesta ~19 ms (48 a 51 FPS). Descartado, sin ganancia medible: normales y tabla de materiales más baratas en vértices, salida temprana en niebla total, PCF con salida temprana, sol solo donde no hay sombra. Queda `f16` en shaders (requiere actualizar `wgpu`).
- [ ] 🟡 **Revisar y documentar la API pública** antes de recomendarla a terceros.
- [ ] 🟡 **Probar el backend GL real**: el camino sin copia de profundidad solo se probó forzado sobre Vulkan.
- [ ] 🟡 **Pausas aisladas de 200 ms en la GPU**: aparecieron por ráfagas y no se reprodujeron; si vuelven, medir con `Options::gpu_timing`.
- [ ] 🟢 **Paquete web** (propuesto): WASM + API en JavaScript.
- [ ] 🟢 **Sonido fuera de Windows**.
