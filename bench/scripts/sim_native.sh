#!/usr/bin/env bash
# Native, render-free simulation timings (3 runs per case). Raw CSV in results/raw/sim_native_*.csv
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --no-default-features --bin sim_bench
B=target/release/sim_bench
OUT=results/raw
for n in 100 250 500 1000; do $B balls $n 3 $OUT/sim_native_balls_$n.csv 1; done
$B boxes 200 3 $OUT/sim_native_boxes_200.csv 1
for n in 4 12 24; do $B ragdolls $n 3 $OUT/sim_native_ragdolls_$n.csv 1; done
$B water 128 3 $OUT/sim_native_water_128.csv 1
$B sea 128 3 $OUT/sim_native_sea_128.csv 1
