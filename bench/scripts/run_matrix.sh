#!/usr/bin/env bash
# Full measurement matrix. Resumable: a case whose CSV exists is skipped. Run on an otherwise idle machine.
#   ./scripts/run_matrix.sh [group...]     groups: sim render game sea control ablation webgl2 (default: all)
set -uo pipefail
cd "$(dirname "$0")/.."
export VK_ICD_FILENAMES=/opt/pw-browsers/chromium-1243/chrome-linux64/vk_swiftshader_icd.json LD_LIBRARY_PATH=/opt/pw-browsers/chromium-1243/chrome-linux64
export NODE_PATH=$(npm root -g)
R=results/raw; mkdir -p $R
RUNS=${RUNS:-3}
GROUPS_SEL=${*:-sim render game sea control ablation webgl2 seacost}
web() { # engine scene n mode opts cam preset tag
  local out="$R/web_${1}_${2}_${3}_${4}_${8}"
  [ -f "$out.csv" ] && return 0
  (cd web && node run.mjs "$1" "$2" "$3" "$4" $RUNS "../$out" "$5" "$6" "$7") 2>&1 | grep -v "^\[page\]" | tail -1
}
nat() { # scene n mode opts cam preset tag
  local out="$R/native_wiel_${1}_${2}_${3}_${7}"
  [ -f "$out.csv" ] && return 0
  ./target/release/wiel_bench_native "$1" "$2" "$3" $RUNS "$out.csv" "$4" "$5" "$6" 2>/dev/null; echo "native $1 $2 $3 $7"
}
has() { [[ " $GROUPS_SEL " == *" $1 "* ]]; }
BS=bloom,shadows
PHYS="balls:100 balls:250 balls:500 balls:1000 boxes:200 ragdolls:4 ragdolls:12 ragdolls:24 water:128"
REFS="ref:48 ref:192 ref:768"

if has sim; then
  for c in $PHYS sea:128; do IFS=: read sc n <<<"$c"; web wiel $sc $n sim $BS 0 day base; done
fi
if has render; then
  for c in $REFS $PHYS; do IFS=: read sc n <<<"$c"
    for m in render full; do
      web wiel $sc $n $m $BS 0 day base
      web three-webgpu $sc $n $m $BS 0 day base
    done
  done
fi
if has game; then
  for cam in 0 1 2; do
    for m in render full; do
      web wiel game 60 $m $BS $cam day cam$cam
      web three-webgpu game 60 $m $BS $cam day cam$cam
      web three-webgpu game 60 $m $BS+cull $cam day cam${cam}_cull
    done
  done
fi
if has sea; then
  for pr in day sunset night; do for m in render full; do
    web wiel sea 128 $m $BS 0 $pr $pr
    web three-webgpu sea 128 $m $BS 0 $pr $pr
  done; done
fi
if has control; then   # Wiel native (Vulkan/SwiftShader) control, same scenes
  for c in $REFS $PHYS sea:128 game:60; do IFS=: read sc n <<<"$c"
    for m in render full; do nat $sc $n $m $BS 0 day base; done
  done
  for sc in "balls 1000" "boxes 200" "ragdolls 24" "water 128"; do set -- $sc; nat $1 $2 sim $BS 0 day base; done
fi
if has webgl2; then    # Three.js WebGL2 reference (separate, not the primary comparison)
  for c in ref:48 ref:768 balls:500 boxes:200; do IFS=: read sc n <<<"$c"; web three-webgl2 $sc $n full $BS 0 day base; done
  web three-webgl2 game 60 full $BS 0 day cam0
fi
if has ablation; then  # Wiel before/after, one optimisation at a time (web)
  for c in boxes:200 ragdolls:12 game:60 ref:768; do IFS=: read sc n <<<"$c"
    for o in dirty_upload shadow_cache tight_shadow_cull; do web wiel $sc $n full $BS+$o 0 day opt_$o; done
    web wiel $sc $n full $BS+dirty_upload+shadow_cache+tight_shadow_cull 0 day opt_all
  done
fi
if has seacost; then   # sea cost split: full / no bloom / no water surface / neither
  for e in wiel three-webgpu; do
    web $e sea 128 full shadows 0 day c_nobloom
    web $e sea 128 full bloom+shadows+nowater 0 day c_nowater
    web $e sea 128 full shadows+nowater 0 day c_none
    web $e sea 128 sim $BS 0 day c_simonly
  done
fi
echo "matrix done"
