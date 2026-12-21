# Wiel y Three.js en software

Prueba local de renderizado sin ventana. La rama de arte en GitHub no contiene el experimento. Esta rama local agrega una biblioteca que usa el empaquetado, los buffers, las mallas y la pasada principal del Renderer de Wiel. La opción comparison cambia el material, desactiva sombras y selecciona una salida lineal. Usarla solo para el benchmark.

## Reproducción desde la raíz de la rama local bench/local-renderers

Probado con Rust 1.100.1, Node 24.24.0, Chromium Headless Shell 156.0.8078.79 y Python con NumPy y Pillow. Instalar Mesa con Vulkan lavapipe y definir CHROME con la ruta al ejecutable de Chromium Headless Shell. Con varios ICD, seleccionar lvp para el control nativo mediante VK_ICD_FILENAMES. El script web pide SwiftShader explícitamente. Ejecutar en una máquina aislada sin otras cargas.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
RUSTFLAGS='' cargo build --target wasm32-unknown-unknown --features comparison --release --lib
cargo build --features comparison --example control --release
mkdir -p target/lab
wasm-bindgen target/wasm32-unknown-unknown/release/toaster_engine.wasm --target web --out-dir target/lab/pkg
cp comparison/{runner.cjs,web.js,summary.py} target/lab/
cd target/lab
npm install --no-audit --no-fund three@0.180.0 esbuild@0.28.2 playwright-core@1.66.1
printf '<!DOCTYPE html>' >test.html
../release/examples/control >native.csv
unset VK_ICD_FILENAMES
node runner.cjs
python3 summary.py
```

## Método

- Debian 13 x86-64 en máquina virtual con AMD EPYC 9V45 y 9 CPU lógicas disponibles. Control nativo de Wiel en Vulkan con Mesa llvmpipe LLVM 19.1.7. Chromium usa SwiftShader en WebGPU y ANGLE sobre SwiftShader en WebGL2. Todo se rasteriza en CPU.
- Semilla 426, cámara perspectiva de 49 grados y 60 posiciones sobre un arco periódico. Cuatro grupos instanciados de contenedores, infectados, huevos y cazadores en pose de reposo. Cuadrículas de 8×6, 16×12 y 32×24. Cada carga mantiene el encuadre y escala los objetos para ocupar la misma extensión. Sin descarte de instancias. Wiel genera la escena en Rust en ambas compilaciones. El control exporta a scene.bin las mallas, tintes, matrices de instancia y matrices de cámara para Three.js. El ajuste Z de WebGL2 traduce el intervalo de recorte. Three usa InstancedMesh y MeshBasicMaterial. Wiel agrupa y sube las instancias cada cuadro, Three puede conservar matrices estáticas en GPU.
- 640×360, escala 1, textura RGBA8 lineal, color de vértice multiplicado por tinte, profundidad Less, caras frontales, sin luces, sombras, MSAA, posprocesado, UI ni IA. La serie motion actualiza la altura de las 192 instancias mediante la misma onda triangular por índice. No mide la lógica completa del juego.
- Cada serie tiene 24 cuadros de calentamiento y 3 vueltas de 60 cuadros. Sin VSync ni límite de FPS. Se espera a que termine cada cuadro con device.poll en nativo y onSubmittedWorkDone en WebGPU. WebGL2 fuerza sincronía leyendo un píxel, con coste extra. FPS es 1000 dividido por el tiempo medio de cuadro en ms. Los percentiles agrupan las tres vueltas. La latencia serializada incluye la espera, no representa el throughput de cuadros solapados.
- submit mide tiempo de pared del hilo llamante hasta el envío, no uso total de CPU. performance.now en la web tiene resolución limitada y puede redondear a cero. pass mide 60 cuadros adicionales por carga estática con timestamp-query en la pasada de color, sin sumar sus tiempos a los de la serie principal. Son marcas del adaptador de software. Se omite el tiempo de pasada para nativo y WebGL2, así como RAM y VRAM, al no disponer de atribución fiable.
- loads.csv contiene una sola inicialización por variante hasta el primer cuadro sincronizado, con datos ya disponibles en memoria. Incluye evaluación del JS y creación del dispositivo y recursos. Wiel genera también los recursos del resto del juego. Se excluye el arranque del navegador, lectura del disco y transmisión. Se informa el tamaño del JS empaquetado más WASM o scene.bin y su estimación gzip, sin medir descargas en red.
- Los PNG corresponden al primer punto de cámara de cada carga. summary.csv compara RGB con el control nativo. MAE es el error absoluto medio en niveles de 0 a 255. La última columna registra el porcentaje de píxeles con diferencia mayor que tres en algún canal. Las comparaciones de imagen son fuera de los intervalos cronometrados.
- En los JSON, frames y motion contienen instancias, repetición, índice de cámara, envío y cuadro en ms. passes contiene instancias, índice y duración en ms. native.csv intercala las filas sample y motion con el adaptador, el primer cuadro y las rutas de captura.

## Lectura de esta corrida

En web, wasm es el renderizador de Wiel compilado a WASM/WebGPU, gpu es Three.js WebGPU y gl2 es Three.js WebGL2. El control native usa otro rasterizador de software. Las 12 capturas de esta carpeta son del benchmark aislado.

Las medianas de Wiel WASM y Three.js WebGPU fueron 3,4 y 4,7 ms con 48 instancias, 14,3 y 14,3 ms con 192, y 52,95 y 52,70 ms con 768. Con movimiento de 192 instancias dieron 14,3 y 14,6 ms. Hay variación entre vueltas. Con 768 instancias las medianas por vuelta variaron entre 50,75 y 54,60 ms en Wiel y entre 48,85 y 56,60 ms en Three. La diferencia entre motores a esa carga es menor que esa variación. Se ejecutaron en orden fijo y con rasterización por CPU. No se puede inferir una ventaja general ni predecir la velocidad del juego en una GPU física.

El tiempo al primer cuadro en memoria fue 345,6 ms en Wiel web y 143,8 ms en Three WebGPU. El tamaño estimado con gzip fue 132 053 y 327 848 bytes respectivamente. El módulo WASM genera los recursos mientras que Three recibe la escena binaria. Los tres pares de capturas WebGPU difieren como máximo un nivel RGB sobre 255. Ver visual.csv para el detalle.
