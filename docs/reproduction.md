# Reproducing a verification run

Start in the extracted workspace root. The full script uses x86-64 Linux, Rust stable (1.89 or newer with AVX-512 support), Bash, Python 3.9+, taskset and OpenSSL 3.5+ with ML-KEM. The packaged run records its precise toolchain in [tests.txt](../verification/tests.txt). Cargo needs its registry cache or network access for the initial fetch.

```bash
cargo fetch --locked
export CARGO_NET_OFFLINE=true
export RESULTS="$(mktemp -d)"
bash scripts/verify.sh
```

Use a fresh results directory for each run. By default the benchmark script pins to the lowest allowed logical CPU. Set CPU explicitly to keep it consistent across runs. Do not set target-cpu=native when comparing with the bundled baseline. Close other CPU-intensive jobs and keep power and thermal settings consistent.

## Individual checks

| Command | Scope |
| --- | --- |
| `bash scripts/verify.sh --tests-only` | Python checks, CT2, all targets, debug, release, release with all features, explicit OpenSSL run |
| `cargo test --workspace --locked --release --all-features` | Portable CI matrix, including the 80 bundled NIST cases |
| `cargo test --locked -p leech24-kem --test openssl -- --ignored` | OpenSSL public key and both shared secret directions |
| `bash scripts/bench.sh` | Four latency runs, three CT3 runs and metrics.json |
| `python3 -B -m unittest discover -s scripts -v` | Assembly scanner and benchmark reporting fixtures |

See [NIST input provenance](../crates/leech24-kem/tests/vectors/README.md) to regenerate the sample cases. Timing harness output is saved separately. No timing statistic is a security pass criterion. The DFR estimator is a separate modeling script outside the test and benchmark suite.

## Backend coverage

```bash
REQUIRE_BACKEND=Avx2 cargo test --release --locked -p leech24-simd --test differential_fuzz -- --nocapture
REQUIRE_BACKEND=Avx512 cargo test --release --locked -p leech24-simd --features avx512 --test differential_fuzz -- --nocapture
```

Run only the commands supported by the CPU. On ARM64 use REQUIRE_BACKEND=Scalar with the first command. A mismatch fails the coverage check. The portable implementation is compared directly on x86-64 too. The CI workflow runs release tests on Linux x86-64, Linux ARM64, macOS and Windows. Dedicated jobs check supported native backends. A missing x86 instruction set generates a visible skip warning. The assembly scanner runs only on Linux x86-64.

## Performance history

```bash
export RESULTS="$(mktemp -d)"
CPU=0 BASELINE="$PWD/verification/metrics.json" THRESHOLD=10 STRICT=1 bash scripts/bench.sh
```

Choose a previous metrics.json from a matching machine. Omit BASELINE and STRICT to establish a first record. In schema 1, each of two build configurations records 15 values in microseconds. Decoder entries are means over 1,000 iterations using a repeating corpus of 200 inputs. Key generation records median, P95 and P99. Each KEM variant records median encapsulation, median decapsulation and P99 decapsulation over 300 fixed-input iterations. The benchmark includes deterministic raw-key validation. CT3 logs are excluded from latency regression comparisons.

The comparator checks architecture, OS, CPU model, core, compiler and actual backend. A mismatch, malformed input or missing metric fails the comparison. A positive percentage means slower. Values exceeding the configured percentage are marked for review in changes.md. The default threshold of 10% is an advisory project setting. STRICT=1 makes flagged comparisons fail after writing the report. Confirm flags with repeated runs on an idle host, especially tail percentiles.

The benchmark workflow records artifacts on main or master pushes, manual runs and pull requests. On pull requests it measures the base checkout on the same runner when that checkout includes scripts/bench.sh. The workflow adds the comparison to the run summary and retains raw and JSON artifacts for 30 days. Hosted runner load varies, so comparisons there are advisory.
