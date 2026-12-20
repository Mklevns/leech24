# P2 local verification

Linux x86-64, AMD Ryzen 7 7800X3D, CPU 0 for benchmarks, Rust 1.100.1 and OpenSSL 4.0.4. The [raw log](tests.txt) covers 22 Rust tests per configuration (debug, release and release with all features) plus one explicit OpenSSL test, for 67 successful executions. The ACVP fixture checks 80 baseline examples in each configuration. The five scanner and five benchmark tooling tests are listed in [Python results](python.txt). The assembly scan completed for the three listed functions. Its jump inventory was not manually classified.

[Backend checks](backends.txt) require the selected backend separately for each x86-64 build. The portable u32 path also runs directly in the differential suite. The Linux ARM64, macOS and Windows jobs require hosted runners and were not executed locally.

## Performance

| Active backend | Decoder mean µs/block | Baseline decap median µs | A decap median µs | B decap median µs |
| --- | ---: | ---: | ---: | ---: |
| AVX2 | 11.45 | 76.61 | 188.83 | 189.19 |
| AVX-512 | 10.87 | 77.47 | 184.40 | 184.83 |

[All 30 measurements](metrics.json) were compared with the [P1 record](../benchmarks/p1/metrics.json). [No increase exceeded 10%](changes.md). This is one run per build. Small differences may reflect scheduling or clock variation.

The four bench_*.txt files contain raw latency reports. The three ct3-*.txt files capture one decoder run and two variant A harness runs. These timing measurements do not establish constant-time execution. The separate analytical estimator was not part of the benchmark suite.
