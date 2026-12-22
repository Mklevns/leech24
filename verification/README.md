# P3 local verification

Linux x86-64, AMD Ryzen 7 7800X3D, CPU 0 for benchmarks, Rust 1.100.1 and OpenSSL 4.0.4, at the v0.3.0 version bump (3d6f9bf). The [raw log](tests.txt) covers 29 Rust tests per configuration (debug, release and release with all features) plus one explicit OpenSSL test, for 88 successful executions. The ACVP fixture checks 80 baseline examples in each configuration. The five scanner, six benchmark tooling and two research parameter tests are listed in [Python results](python.txt). The assembly scan completed for the three listed functions with the same jump inventory as P2. Its jumps were not manually classified.

[Backend checks](backends.txt) record the AVX2 build requiring its backend. The AVX-512 backend check was not captured in this run; CI's AVX-512 backend job and the all-features test configuration cover it. The portable u32 path also runs directly in the differential suite. The Linux ARM64, macOS and Windows jobs require hosted runners and were not executed locally.

## Performance

| Active backend | Decoder mean µs/block | Baseline decap median µs | A decap median µs | B decap median µs |
| --- | ---: | ---: | ---: | ---: |
| AVX2 | 16.38 | 76.63 | 203.33 | 236.36 |
| AVX-512 | 16.07 | 76.64 | 203.48 | 236.01 |

[All 30 measurements](metrics.json) were compared with the [P2 record](../benchmarks/p2/metrics.json). [Nine increases exceeded 10%](changes.md), and the code changes explain the median ones:

* The SIMD decoders no longer skip work on secret-dependent conditions, so a block takes about 16 µs instead of 11.
* Leech A now decodes eight blocks and B ten. Each decapsulation median is close to the baseline plus that many block times: 76.6 + 8 × 16.1 = 205 µs for A and 76.6 + 10 × 16.1 = 237 µs for B.

Four P99 flags (A and B with AVX-512, B with AVX2 and the AVX-512 baseline) are 27% to 66% above P2, while their medians match the explanation above. The baseline's code did not change, so these tails most likely reflect host activity during the run, not the implementation. This is one run per build. Repeat on an idle host before relying on tail percentiles.

The four bench_*.txt files contain raw latency reports. The three ct3-*.txt files capture one decoder run and two variant A harness runs. Their sample counts are small and these timing measurements do not establish constant-time execution. The separate analytical estimator was not part of the benchmark suite.
