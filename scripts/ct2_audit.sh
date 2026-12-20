#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
crate=${1:-"$root/crates/leech24-core"}
tmp=$(mktemp -d)
trap 'rm -f -- "$tmp/core.s"; rmdir -- "$tmp"' EXIT
cargo rustc --locked --manifest-path "$crate/Cargo.toml" --release --lib \
    --target x86_64-unknown-linux-gnu -- --emit="asm=$tmp/core.s"
python3 "$root/scripts/ct2_scan.py" "$tmp/core.s"
