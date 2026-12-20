#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
results=${RESULTS:-$(mktemp -d)}
mkdir -p "$results"
echo "Results in $results"
{
  rustc -V
  cargo -V
  openssl version
  python3 -B -m unittest discover -s scripts -v
  bash scripts/ct2_audit.sh | tee "$results/ct2.txt"
  cargo check --locked --workspace --all-targets --all-features
  cargo test --locked --workspace
  cargo test --locked --workspace --release
  cargo test --locked --workspace --release --all-features
  cargo test --locked -p leech24-kem --test openssl -- --ignored
} 2>&1 | tee "$results/tests.txt"
if [[ ${1:-} == --tests-only ]]; then exit 0; fi
RESULTS="$results" bash scripts/bench.sh
