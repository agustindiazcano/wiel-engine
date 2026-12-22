#!/usr/bin/env bash
# Same camera, same sim step (capture_step), three renderers: Wiel native, Wiel WASM/WebGPU, Three.js WebGPU.
set -euo pipefail
cd "$(dirname "$0")/.."
export VK_ICD_FILENAMES=/opt/pw-browsers/chromium-1243/chrome-linux64/vk_swiftshader_icd.json LD_LIBRARY_PATH=/opt/pw-browsers/chromium-1243/chrome-linux64
export NODE_PATH=$(npm root -g)
S=results/shots; mkdir -p $S/native $S/web
CASES="ref:192:day balls:500:day boxes:200:day ragdolls:12:day water:128:day game:60:day sea:128:day sea:128:sunset sea:128:night"
for c in $CASES; do IFS=: read sc n pr <<<"$c"; tag="${sc}_${n}_${pr}"
  ./target/release/wiel_bench_native $sc $n shot /dev/null /tmp/x.csv bloom,shadows 0 $pr $S/native/wiel_native_$tag.png 2>/dev/null
  (cd web && node run.mjs wiel $sc $n shot 1 ../$S/web/wiel_web_$tag.png bloom,shadows 0 $pr >/dev/null && node run.mjs three-webgpu $sc $n shot 1 ../$S/web/three_webgpu_$tag.png bloom,shadows 0 $pr >/dev/null)
  echo "$tag"
done
