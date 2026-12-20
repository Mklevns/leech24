# leech24-core

This crate provides the no_std scalar reference decoder and its 26-bit and ten-block codecs.
The implementation uses i64 arithmetic and aims to avoid data-dependent control flow.
CT1 refers to source design intent. CT2 refers to a limited assembly check.

From the repository root, run the following commands.

```bash
cargo test --locked --release --manifest-path crates/leech24-core/Cargo.toml
python3 -B scripts/test_ct2.py
bash scripts/ct2_audit.sh
```

The scanner checks three named function bodies in x86-64 Linux release assembly.
See the [project README](../../README.md) for coverage limits and results.
