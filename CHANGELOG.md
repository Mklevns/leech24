# Changelog

## v0.3.0 · 2026-12-22

Research release with a constant-time SIMD decoder, per-format domain separation and a new variant A layout. Leech A and B keys, ciphertexts and shared secrets differ from v0.2.0; the baseline is unchanged.

* Removed secret-dependent timing from the AVX2 decoder used by Leech A and B decapsulation. The old decoder skipped hexacodewords by comparing path metrics, fell back to a scalar pass when a word contained equal-distance paths, and read column tables at an index taken from the decoded backpointer. Exact codewords decoded in about twice the time of random inputs. Equal-distance paths are now ordered inside the SIMD lanes by a 12-bit lexicographic rank key. Every word is reconstructed with register shuffles and compared, so control flow and addresses depend only on loop indices. Outputs are unchanged and still match the i64 reference bit for bit. The decoder is about 1.6 times slower per block, so the recorded P2 benchmark figures no longer describe this backend.
* Added a tie-dense differential test for every backend.
* Added domain separation between formats. Leech A and B append a 13-byte ASCII label (`LEECH24-768-A`, `LEECH24-768-B`) to the input of G and insert it between z and the ciphertext in J. The baseline label is empty, so baseline outputs, the ACVP results and OpenSSL interoperability are unchanged. Before this change, one key and message gave the same shared secret and coins under every format. Wire formats and keys are unchanged, but A and B ciphertexts and shared secrets differ from v0.2.0, and their research fixtures were regenerated.
* Extended the domain separation to key generation: G(d || 0x03 || L). One seed now gives an unrelated key pair per format, so A and B keys no longer share the baseline's secret vector. Baseline keys, the ACVP results and OpenSSL interoperability are unchanged. Breaking API change: `deterministic::keygen` and `generate_keypair` take a variant; typed keys record it; `EncapsulationKey::from_bytes` and `DecapsulationKey::from_bytes` take it; `encapsulate` takes no argument; `decapsulate` returns `Result` and rejects a ciphertext of another variant with `Error::VariantMismatch`. The research fixture now has per-variant `ek` and `dk` fields; the baseline values are unchanged.
* Lowered Leech A's estimated decryption failure rate from about 2^-133 to 2^-184 at the same 984-byte ciphertext. A Leech block can carry 36 bits, but A used 26 bits in each of ten blocks. A now uses eight blocks of 32 bits (192 coefficients of v), and the bytes freed by the 48 untransmitted coefficients pay for dv = 5 instead of 4. The estimate is a union bound over the Leech minimal vectors that assumes independent coefficients, so it is a model figure, not a proven bound. The ML-KEM-768 baseline is 2^-169 in the same model. Decapsulation decodes two fewer blocks. This changes A's wire layout (dv and the number of v coefficients) but not its size; A ciphertexts differ from before, and shared secrets for the same message are unchanged. scripts/dfr_estimator.py now uses per-variant block counts and reports the minimal-vector bound next to the original packing-radius bound. research/paper.md describes the new layout and marks its P2 timings as measured on the v0.2.0 layout, which were not remeasured.
* Applied the same change to the optional AVX-512 backend. In an interleaved run, its median decode time was 24.0 µs for exact codewords and 13.1 µs for random inputs before the change, and 15.1 µs for both after it.
* Recorded P3 verification on the same Ryzen 7 7800X3D: 88 Rust test executions and 13 Python tests passed. The decoder takes about 16 µs per block instead of 11, and median decapsulation is 76.6 µs for the baseline, 203 µs for A and 236 µs for B. The P2 record moved to benchmarks/p2. The paper reports the P3 measurements.
* Split the paper into three pages, since the new measurements overflowed two; the renderer now counts the pages itself.
* Corrected the Barrett multiplier comment: 20159 is round(2^26 / 3329), not the floor.

The experimental variants remain research prototypes.

## v0.2.0 · 2026-12-19

Full research release of the [frozen implementation](https://github.com/Mklevns/leech24/releases/tag/v0.2.0-research). The original prerelease remains available.

* Added GitHub citation and Zenodo software metadata with the author's ORCID.
* Included MIT and Apache 2.0 license texts and aligned all five package manifests.
* Updated the release guide, paper and packaging script for the full tag. The implementation, wire formats, compatibility examples and recorded P2 results are unchanged.

The experimental variants remain research prototypes.

## v0.2.0-research · 2026-12-19

First frozen review snapshot of the P2 implementation at 965ca5e5a49e9d60cdf51a62110b976d06b73fdb.

* Added a research paper, wire specification and machine-readable parameter sets.
* Added deterministic compatibility examples for all three formats with byte comparisons and parameter checks.
* Aligned five workspace package versions and documented archive verification and change control.
* Preserved the existing algorithms, wire formats, locked third-party dependency versions and measurement records.

Research use only. The Leech variants are experimental. Independent validation remains outstanding.
