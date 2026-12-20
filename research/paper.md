# Leech24: smaller ciphertexts and the cost of decoding
## A measurement study of two experimental Rust KEM formats

### Abstract

A smaller ciphertext saves bandwidth on every exchange. The receiver also pays for recovering the message. We measure that trade-off in a Rust implementation with one ML-KEM-768 baseline and two experimental formats. On a Ryzen 7 7800X3D, the experimental formats saved 104 and 74 bytes per ciphertext. With AVX-512 dispatch, median decapsulation took 184.40 and 184.83 microseconds, compared with 77.47 for the baseline. This report describes one implementation and one machine. The measurements do not establish cryptographic security.

### 1. Design question

How much of a wire-size reduction comes from compressing the polynomial vector, and how much comes from changing the message representation? The repository keeps the public key at 1,184 bytes and the polynomial dimension at 256. It varies two compression widths and the number of transmitted coefficients in the second ciphertext component. The baseline follows the ML-KEM-768 design in FIPS 203 [1]. The two experimental formats require their own decoders.

### 2. Accounting for each byte

The first component contains 768 coefficients. Reducing its width from ten to nine bits saves 96 bytes. Variant A transmits 240 four-bit coefficients in the second component, saving another eight bytes. Variant B transmits those 240 coefficients at five bits each. This costs 22 bytes above the baseline second component and leaves a net saving of 74 bytes.

| Format | First (B) | Second (B) | Total (B) | With key (B) |
| --- | ---: | ---: | ---: | ---: |
| Baseline | 960 | 128 | 1,088 | 2,272 |
| Leech A | 864 | 120 | 984 | 2,168 |
| Leech B | 864 | 150 | 1,014 | 2,198 |

The denominator matters. Ciphertexts alone shrink by 9.56% and 6.80%. If a transfer also includes one public key, the respective reductions are 4.58% and 3.26%. These totals exclude framing, authentication and transport overhead.

### 3. What the decoder does

The experimental codec partitions 256 message bits into nine 26-bit words and one 22-bit tail. Four padding bits complete the last word. Each word maps to 24 coefficients using a binary column construction and a second set of parity-constrained bits. The receiver reconstructs ten lattice points, reads out the message bits and discards the padding. The companion specification fixes coordinate order, rounding and tie handling [2].

The scalar decoder supplies a reference result including coordinates, residuals and distance. A portable implementation and two x86 implementations use narrower arithmetic. The tests compare the complete result on sampled inputs, including ties. Agreement with a shared reference can miss a shared mistake.

---

### 4. Measurement protocol

The frozen P2 records [3] come from Linux x86-64, rustc 1.100.1, thin LTO and one code generation unit. The programs ran on logical CPU 0 of an AMD Ryzen 7 7800X3D. The default build selected AVX2. The optional build selected AVX-512F and BW. The release changes documentation, fixtures and version metadata while retaining the measured decoder and KEM implementation.

The decoder benchmark cycles through 200 deterministic inputs for 1,000 iterations per backend and reports elapsed time divided by iterations. The KEM benchmark uses 300 fixed-input iterations. It measures deterministic operations with raw-key validation, excluding fresh OS randomness. It sorts durations and selects the zero-based index floor(p times 300) for each reported percentile. The table gives microseconds from the AVX-512 build.

| Format | Encap median | Decap median | Decap P99 |
| --- | ---: | ---: | ---: |
| Baseline | 52.06 | 77.47 | 83.60 |
| Leech A | 51.76 | 184.40 | 188.80 |
| Leech B | 51.88 | 184.83 | 198.17 |

### 5. Interpreting the measurements

In the AVX-512 run, the scalar i64 decoder averaged 2,485.34 microseconds per block and the dispatched decoder averaged 10.87. The benchmark reported a 228.70-fold ratio using unrounded durations. This ratio compares two block decoders. At the protocol level A and B took about 2.38 and 2.39 times the baseline median decapsulation time.

Ten isolated AVX-512 block means total about 109 microseconds. The measured median decapsulation increases were 106.93 and 107.36 microseconds. Their similar scale motivates profiling the integrated decoder. Subtracting medians and summing isolated means cannot attribute a precise time to one component. The AVX2 run yielded 11.45 microseconds per block and median decapsulation times of 76.61, 188.83 and 189.19 microseconds in table order.

### 6. Evidence and open questions

The baseline has 80 NIST sample cases [4] and a two-way OpenSSL check. The project supplies generated examples for both experimental variants. Independent replication should check the same bytes with a separate implementation and repeat latency measurements on other processors and variable inputs. A single run provides no estimate of run-to-run uncertainty. No claim follows here about rare failure rates, side-channel resistance, equivalence to ML-KEM security or suitability for deployment.

### References

[1] NIST. FIPS 203, Module-Lattice-Based Key-Encapsulation Mechanism Standard (2024). https://doi.org/10.6028/NIST.FIPS.203

[2] Leech24 project. Reference specification and parameters, research/specification.md and research/parameters.json, v0.2.0-research.

[3] Leech24 project. P2 raw reports and verification/metrics.json. Source revision 965ca5e5a49e9d60cdf51a62110b976d06b73fdb.

[4] NIST ACVP Server. ML-KEM FIPS 203 sample projections. Source URLs and selection rules appear in crates/leech24-kem/tests/vectors/README.md.
