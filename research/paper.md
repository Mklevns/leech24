# Leech24: smaller ciphertexts and the cost of decoding
## A measurement study of two experimental Rust KEM formats

### Abstract

A smaller ciphertext saves bandwidth on every exchange. The receiver also pays for recovering the message. We measure that trade-off in a Rust implementation with one ML-KEM-768 baseline and two experimental formats. On a Ryzen 7 7800X3D, the experimental formats saved 104 and 74 bytes per ciphertext. With AVX-512 dispatch, median decapsulation took 203.48 and 236.01 microseconds, compared with 76.64 for the baseline. This report describes one implementation and one machine. The measurements do not establish cryptographic security.

### 1. Design question

How much of a wire-size reduction comes from compressing the polynomial vector, and how much comes from changing the message representation? The repository keeps the public key at 1,184 bytes and the polynomial dimension at 256. It varies two compression widths and the number of transmitted coefficients in the second ciphertext component. The baseline follows the ML-KEM-768 design in FIPS 203 [1]. The two experimental formats require their own decoders.

### 2. Accounting for each byte

The first component contains 768 coefficients. Reducing its width from ten to nine bits saves 96 bytes. Variant A transmits 192 five-bit coefficients in the second component, saving another eight bytes. Variant B transmits 240 coefficients at five bits each. This costs 22 bytes above the baseline second component and leaves a net saving of 74 bytes. In release v0.2.0, variant A sent 240 four-bit coefficients instead. Both layouts take 120 bytes.

| Format | First (B) | Second (B) | Total (B) | With key (B) |
| --- | ---: | ---: | ---: | ---: |
| Baseline | 960 | 128 | 1,088 | 2,272 |
| Leech A | 864 | 120 | 984 | 2,168 |
| Leech B | 864 | 150 | 1,014 | 2,198 |

The denominator matters. Ciphertexts alone shrink by 9.56% and 6.80%. If a transfer also includes one public key, the respective reductions are 4.58% and 3.26%. These totals exclude framing, authentication and transport overhead.

---

### 3. What the decoder does

Each word of the experimental codec maps to 24 coefficients, one point of a scaled Leech lattice. A binary column construction fixes 13 bits of the word. A second set of parity-constrained bits carries the rest. One block can carry 36 bits. Variant A splits the 256 message bits into eight 32-bit words, with no padding. Variant B uses nine 26-bit words and one 22-bit tail, completed by four padding bits. The receiver reconstructs eight or ten lattice points, reads out the message bits and discards any padding. The companion specification fixes coordinate order, rounding and tie handling [2].

The decoder always searches for the nearest point of the whole lattice. How many bits a word carries therefore changes how many blocks the message needs, not how often one block decodes wrongly. Variant A uses this to send fewer coefficients and spends the saved bytes on a fifth bit for each one. Less rounding noise reaches the decoder.

A model in the repository estimates the resulting failure rates. It treats the noise coefficients as independent and applies a union bound over the lattice's shortest vectors. It gives about 2^-184 for A, 2^-184 for B and 2^-169 for the baseline, against 2^-133 for the v0.2.0 layout of A. Coefficients within a block share the receiver's secret, so they are not independent. These are model estimates, not bounds.

The scalar decoder supplies a reference result including coordinates, residuals and distance. A portable implementation and two x86 implementations use narrower arithmetic. The tests compare the complete result on sampled inputs, including ties. Agreement with a shared reference can miss a shared mistake.


### 4. Measurement protocol

The P3 records [3] come from Linux x86-64, rustc 1.100.1, thin LTO and one code generation unit. The programs ran on logical CPU 0 of an AMD Ryzen 7 7800X3D. The default build selected AVX2. The optional build selected AVX-512F and BW. They measure the v0.3.0 implementation: the eight-block variant A and SIMD decoders whose control flow and memory addresses do not depend on the input. The P2 records of release v0.2.0 measured the earlier ten-block A and decoders that skipped work on secret-dependent conditions [5].

The decoder benchmark cycles through 200 deterministic inputs for 1,000 iterations per backend and reports elapsed time divided by iterations. The KEM benchmark uses 300 fixed-input iterations. It measures deterministic operations with raw-key validation, excluding fresh OS randomness. It sorts durations and selects the zero-based index floor(p times 300) for each reported percentile. The table gives microseconds from the AVX-512 build.

| Format | Encap median | Decap median | Decap P99 |
| --- | ---: | ---: | ---: |
| Baseline | 52.00 | 76.64 | 105.99 |
| Leech A | 51.78 | 203.48 | 279.75 |
| Leech B | 52.01 | 236.01 | 291.25 |

The P99 values are 23% to 38% above their medians, against at most 8% in P2, including for the unchanged baseline. They most likely reflect other activity on the host during this run.

---

### 5. Interpreting the measurements

In the AVX-512 run, the scalar i64 decoder averaged 2,521.63 microseconds per block and the dispatched decoder averaged 16.07. The benchmark reported a 156.94-fold ratio using unrounded durations. This ratio compares two block decoders. At the protocol level A and B took about 2.66 and 3.08 times the baseline median decapsulation time.

Eight isolated AVX-512 block means total about 129 microseconds and ten about 161. The measured median decapsulation increases were 126.84 microseconds for A and 159.37 for B. The decoder accounts for most of the extra receiver cost, and A's two fewer blocks explain most of its advantage over B. Subtracting medians and summing isolated means cannot attribute a precise time to one component. The AVX2 run yielded 16.38 microseconds per block and median decapsulation times of 76.63, 203.33 and 236.36 microseconds in table order.

In P2 the dispatched decoder averaged 10.87 microseconds per block, and A and B both took about 184 microseconds to decapsulate. The decoder now evaluates every candidate word in a fixed order, which costs about 48% more per block. A's eight-block layout recovers part of that cost.

### 6. Evidence and open questions

The baseline has 80 NIST sample cases [4] and a two-way OpenSSL check. The project supplies generated examples for both experimental variants. Independent replication should check the same bytes with a separate implementation and repeat latency measurements on other processors and variable inputs. A single run provides no estimate of run-to-run uncertainty, and the P3 tail percentiles show why repeated runs matter. Beyond the model estimates in section 3, no claim follows here about rare failure rates, side-channel resistance, equivalence to ML-KEM security or suitability for deployment.

### References

[1] NIST. FIPS 203, Module-Lattice-Based Key-Encapsulation Mechanism Standard (2024). https://doi.org/10.6028/NIST.FIPS.203

[2] Leech24 project. Reference specification and parameters, research/specification.md and research/parameters.json. The current revision describes the eight-block variant A; release v0.2.0 describes the ten-block layout.

[3] Leech24 project. P3 raw reports and verification/metrics.json. Source revision 3d6f9bfce608a0f45cd76fc1a5a81a1dc90b3bd5.

[4] NIST ACVP Server. ML-KEM FIPS 203 sample projections. Source URLs and selection rules appear in crates/leech24-kem/tests/vectors/README.md.

[5] Leech24 project. P2 raw reports and benchmarks/p2/metrics.json. Source revision 965ca5e5a49e9d60cdf51a62110b976d06b73fdb.
