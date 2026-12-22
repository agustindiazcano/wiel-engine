#!/usr/bin/env bash
# Builds the two WASM artifacts: web/pkg (Wiel: sim + wgpu/WebGPU renderer) and web/pkg_sim (sim only, used by Three.js).
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --target wasm32-unknown-unknown --lib
wasm-bindgen --target web --out-dir web/pkg --out-name wiel_bench target/wasm32-unknown-unknown/release/wiel_bench.wasm
cargo build --release --target wasm32-unknown-unknown --lib --no-default-features --target-dir target/sim_only
wasm-bindgen --target web --out-dir web/pkg_sim --out-name wiel_sim target/sim_only/wasm32-unknown-unknown/release/wiel_bench.wasm
ls -la web/pkg/*.wasm web/pkg_sim/*.wasm
