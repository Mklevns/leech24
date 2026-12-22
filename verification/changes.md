9 increases above 10%.

| Build | Metric | Previous µs | Current µs | Change | Flag |
| --- | --- | ---: | ---: | ---: | --- |
| default | a.decaps.median | 188.83 | 203.33 | +7.68% |  |
| default | a.decaps.p99 | 195.84 | 212.68 | +8.60% |  |
| default | a.encaps.median | 51.73 | 51.75 | +0.04% |  |
| default | b.decaps.median | 189.19 | 236.36 | +24.93% | review |
| default | b.decaps.p99 | 198.46 | 329.90 | +66.23% | review |
| default | b.encaps.median | 51.86 | 51.94 | +0.15% |  |
| default | baseline.decaps.median | 76.61 | 76.63 | +0.03% |  |
| default | baseline.decaps.p99 | 81.20 | 81.15 | -0.06% |  |
| default | baseline.encaps.median | 52.06 | 52.06 | +0.00% |  |
| default | dispatch | 11.45 | 16.38 | +43.06% | review |
| default | keygen.median | 46.33 | 46.43 | +0.22% |  |
| default | keygen.p95 | 49.51 | 49.89 | +0.77% |  |
| default | keygen.p99 | 59.52 | 58.89 | -1.06% |  |
| default | scalar_i64 | 2504.87 | 2458.30 | -1.86% |  |
| default | scalar_u32 | 2192.36 | 2189.01 | -0.15% |  |
| avx512 | a.decaps.median | 184.40 | 203.48 | +10.35% | review |
| avx512 | a.decaps.p99 | 188.80 | 279.75 | +48.17% | review |
| avx512 | a.encaps.median | 51.76 | 51.78 | +0.04% |  |
| avx512 | b.decaps.median | 184.83 | 236.01 | +27.69% | review |
| avx512 | b.decaps.p99 | 198.17 | 291.25 | +46.97% | review |
| avx512 | b.encaps.median | 51.88 | 52.01 | +0.25% |  |
| avx512 | baseline.decaps.median | 77.47 | 76.64 | -1.07% |  |
| avx512 | baseline.decaps.p99 | 83.60 | 105.99 | +26.78% | review |
| avx512 | baseline.encaps.median | 52.06 | 52.00 | -0.12% |  |
| avx512 | dispatch | 10.87 | 16.07 | +47.84% | review |
| avx512 | keygen.median | 46.35 | 46.27 | -0.17% |  |
| avx512 | keygen.p95 | 48.73 | 50.67 | +3.98% |  |
| avx512 | keygen.p99 | 60.56 | 60.19 | -0.61% |  |
| avx512 | scalar_i64 | 2485.34 | 2521.63 | +1.46% |  |
| avx512 | scalar_u32 | 2248.17 | 2249.33 | +0.05% |  |
