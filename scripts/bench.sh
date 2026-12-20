#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
export CPU=${CPU:-$(python3 -c 'import os;print(min(os.sched_getaffinity(0)))')}
results=${RESULTS:-$(mktemp -d)}
mkdir -p "$results"
echo "Benchmark directory: $results"
bench() {
  local label=$1
  shift
  taskset -c "$CPU" cargo run --locked --release "$@" | tee "$results/$label.txt"
}
for feature in default avx512; do
  bench "bench_simd-$feature" -p leech24-simd --features "$feature" --bin bench_simd
  bench "bench_pareto-$feature" -p leech24-kem --features "$feature" --bin bench_pareto
  bench "ct3-kem-$feature" -p leech24-ct3-kem --features "$feature"
done
bench ct3-core -p leech24-ct3
python3 -B scripts/metrics.py "$results"
