# Engine vs Three.js on the real map

Both renderers draw the same exported frame: EARTH OUTPOST by day in TOASTER mode at 1920x1009, without soldiers or
zombies. `dumpscene DIR` (engine console) writes the geometry, textures, instances and draw list.

| Case | What it draws |
|---|---|
| `engine` | The game's release build, simulation frozen, `--novsync` |
| `three-tuned` | Three.js WebGPU with the engine's own draw list, LOD, culling, WGSL and cached shadow map |
| `three-typical` | Three.js WebGPU as commonly written: `InstancedMesh` at full detail, Lambert, shadows redrawn every frame |

```sh
cargo build --release
mkdir work && cd work && npm init -y && npm install three@0.187.0 playwright-core && cd ..
node bench/realmap/run.mjs work 5
```

It opens Chrome full screen for a few seconds per case. Leave the computer alone and compile nothing meanwhile.

## Results (2026-12-22, Intel UHD 620, Chrome 159, Three.js 0.187, 5 alternating rounds)

| Case | FPS, median (range) | Median frame | p99 frame | CPU per frame | Triangles |
|---|---|---|---|---|---|
| `engine` | 63.7 (61.0-86.7) | 16.0 ms | 42.7 ms | 0.80 ms | 212 k |
| `three-tuned` | 58.2 (56.0-59.9) | 17.0 ms | 24.0 ms | 0.90 ms | 211 k |
| `three-typical` | 39.2 (37.9-40.1) | 24.8 ms | 32.6 ms | 1.90 ms | about 1.2 M with shadows |

`three-tuned` differs from the engine in 0.03% of the pixels (by more than 8/255). `three-typical` looks close but uses
another lighting model and tone curve, so its image is not equal.

The older suite in `bench/` (its own Rust renderer in WASM against Three.js, both in Chrome, 640x360, 4x MSAA, one
frame at a time, 3 rounds) gave these median frame times on the same GPU:

| Scene | Rust in WASM | Three.js WebGPU |
|---|---|---|
| 768 instances | 10.9 ms | 13.2 ms |
| 60 soldiers | 12.8 ms | 17.5 ms |
| 500 balls | 11.8 ms | 18.7 ms |

It was built from commit 16936fa, whose meshes it needs. Its WebGL2 case is not usable on a real GPU: `gl.finish()`
returns in Chrome before the GPU is done.

## Limits

- One computer, one camera, static scene. Nothing here measures simulation, physics, units, skinning or PHOTOREAL, so
  it does not show how either one scales in a full game. See "What that test leaves out" in
  `docs/PERFORMANCE_ARCHITECTURE.md`.
- The engine runs on Vulkan and Chrome normally on Direct3D 12, so drivers and shader compilers differ too.
- `three-tuned` encodes sRGB in the shader (the canvas has no sRGB format) and leaves out the point light loop, which
  has no lights in this frame. It does not upload instances every frame; the engine does.
- Chrome counts queued frames as shown, which reports more than twice the real rate. `three_map.js` only counts
  frames the GPU has finished and keeps two in flight, like the engine.
