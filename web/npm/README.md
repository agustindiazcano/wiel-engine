# wiel3d

Fast 3D for the web. Thousands of objects with shadows and automatic detail levels, on a Rust engine that draws with WebGPU, or WebGL2 where there is none.

```js
import { createScene } from 'wiel3d';

const scene = await createScene('#view');

scene.add(scene.plane({ size: 200, material: 'terrain', color: '#7d8a55' }), { static: true });
const crate = scene.box({ size: 1, bevel: 0.05, material: 'wood', color: '#a9743f' });
const crates = scene.add(crate, { count: 1000 });

scene.camera.position = [30, 18, 30];
scene.start((delta, time) => {
  for (let i = 0; i < 1000; i++) {
    crates.setPosition(i, (i % 32 - 16) * 1.6, 1 + Math.sin(time + i), (Math.floor(i / 32) - 16) * 1.6);
  }
});
```

```html
<canvas id="view" style="width: 100vw; height: 100vh"></canvas>
```

## Install

From the release on GitHub:

```sh
npm install https://github.com/agustindiazcano/wiel-engine/releases/download/wiel3d-v0.2.0/wiel3d-0.2.0.tgz
```

It works with Vite, webpack and other bundlers, and straight from a `<script type="module">`. Types for TypeScript are included.

## How it works

You make a **model** once and place many copies of it in a **batch**. The engine draws all the copies together, skips the ones out of view and picks their level of detail. Copies that never move go with `static: true`, which also keeps their shadows.

| | |
|---|---|
| Shapes | `box`, `sphere`, `cylinder`, `cone`, `plane`, `terrain({ height: (x, z) => … })` |
| Your own | `geometry({ positions, normals, colors, indices })`, `await loadGLB(url)` |
| Place | `scene.add(model, { count, static, position, rotation, scale, color })` |
| Move | `batch.set(i, { position, rotation, scale, color })`, or `setPosition`, `setRotation`, `setScale`, `setColor` |
| Fastest | write into `batch.data` (13 numbers per copy) and call `batch.update()` |
| Light | `scene.sun`, `scene.fog`, `scene.lights` (12 at once) |
| Effects | `scene.puff()` for smoke and fire, `scene.glow()` for halos, materials `'glow'` and `'water'` |
| Sea | `scene.sea = true` for clear water at height 0, `scene.waves = 1` for waves of about a meter, `waveAt(x, z, time, height)` to make things float |
| Quality | `scene.quality = 'fast'` or `'high'` (PBR, relief and bloom) |

Materials: `plain`, `terrain`, `stone`, `wood`, `cloth`, `paint`, `concrete`, `foliage`, `skin`, `metal`, `bark`, `rock`, `camo`, `glow`, `water`. Their textures are generated on the page the first time they are used, so nothing else is downloaded.

Levels of detail are made when a model is created, which takes time for large ones: a mesh of 62,000 triangles held the page for about 0.8 seconds on an Intel UHD 620.

Units are meters, Y is up and angles are in radians, except `camera.fov`, in degrees.

## Size and start-up

Each browser downloads only the core it can use, compressed: about 0.3 MB with WebGPU, 1 MB with WebGL2.

The first start with WebGL2 can be slow while the browser compiles the shaders: between 5 and 35 seconds in Chrome on Windows with an Intel UHD 620. With WebGPU it took between 3 and 8 seconds on the same computer.

`import { createScene } from 'wiel3d/slim'` keeps the engine in a separate `.wasm` file instead of inside the JavaScript. The download is the same size, but the browser does not have to unpack it from text. Use it if your bundler follows `new URL('./file.wasm', import.meta.url)`. In Vite, add `optimizeDeps: { exclude: ['wiel3d'] }`.

## Not there yet

- Images: textures of your own and the ones inside `.glb` files. Shapes, base colors and vertex colors do load.
- Skeletal animation, picking with the mouse and ready-made camera controls.
- Tested only in Chrome on Windows. Not yet in Firefox, Safari or phones.
- Version 0.2: the API can still change.

If you need those today, use Three.js, which has them all and a far larger ecosystem.

MIT license.
