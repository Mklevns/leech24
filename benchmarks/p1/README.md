# P1 verification

Local Linux x86-64 run on AMD Ryzen 7 7800X3D with rustc 1.100.1, Cargo 1.100.1 and OpenSSL 4.0.4. Dependencies were locked and cached. The CI workflow was prepared for GitHub Actions. Only its local test commands ran here.

## Tests

| Suite | Debug | Release | Release with all features |
| --- | ---: | ---: | ---: |
| Core | 8 | 8 | 8 |
| SIMD differential | 4 | 4 | 4 |
| KEM functional | 3 | 3 | 3 |
| KEM empirical | 3 | 3 | 3 |
| Checked API | 2 | 2 | 2 |
| NIST fixture (80 cases per execution) | 1 | 1 | 1 |

All 63 executions passed. An additional OpenSSL test ran separately and passed, for 64 Rust test executions. It is marked ignored in ordinary Cargo runs to keep OpenSSL optional outside verification. The baseline matched the derived public key and both shared secret directions. The NIST fixture includes 25 key generation, 25 encapsulation, 10 decapsulation and 20 key validation examples.

All five crates passed the all-targets, all-features build check. All five Python scanner tests passed. See tests.txt and ct2.txt for output. The assembly check covers three bodies. Jumps have not been manually classified.

## Benchmarks

Pinned to logical CPU 0. Decoder times are means over 1,000 iterations. KEM timings use 300 iterations with fixed inputs and checked deterministic operations. The two KEM timing harness configurations exercise variant A. The CT3 runs are single samples of harness behavior and do not establish constant-time execution. The separate analytical estimator is outside the test and benchmark matrix.

| Build | SIMD µs/block | Baseline median decap µs | A median decap µs | B median decap µs |
| --- | ---: | ---: | ---: | ---: |
| Default (AVX2) | 11.49 | 76.58 | 189.04 | 189.64 |
| AVX-512 | 10.91 | 76.61 | 183.69 | 184.05 |

Raw measurements are in bench_*.txt and ct3-*.txt. The benchmark now validates serialized keys on each call, so differences from P0 include additional work.

## Historical import for P2

The raw reports here are from P1. The metrics.json file was added in P2 by extracting their latency columns. The CPU, core, OS, compiler and backend labels come from the P1 run notes, toolchain log and pinned invocation. P1 did not print a runtime backend header. P2 records it directly.
