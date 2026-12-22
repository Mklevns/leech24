# Leech24

[![DOI](https://zenodo.org/badge/DOI/10.5281/zenodo.25435873.svg)](https://doi.org/10.5281/zenodo.25435873)

**[v0.2.0](https://github.com/Mklevns/leech24/releases/tag/v0.2.0)** · [Review guide](review/README.md) · [Paper](research/paper.md) · [Specification](research/specification.md) · [Parameters](research/parameters.json)

The release freezes the P2 implementation for independent review. The paper reports the observed ciphertext savings and receiver costs. The two experimental formats have no production recommendation.

This repository contains a scalar Leech lattice decoder, SIMD backends, an ML-KEM-768 baseline and two experimental KEM variants. All five crates share the root Cargo workspace, release profile and lockfile.

[Architecture](docs/architecture.md) · [Reproduction guide](docs/reproduction.md) · [P2 results](verification/README.md) · [P1 comparison](verification/changes.md)

| Crate | Role |
| --- | --- |
| leech24-core | no_std scalar i64 reference and codec |
| leech24-simd | Portable u32, AVX2 and optional AVX-512 backends |
| leech24-kem | Baseline, variants A and B, and latency benchmark |
| leech24-ct3 | Decoder timing harness |
| leech24-ct3-kem | Timing harness for variant A |

## Wire format

All three use 1,184-byte public keys. Leech A encodes 192 coefficients of v in eight Leech blocks of 32 bits each. Leech B encodes 240 coefficients in ten blocks of 26 bits. Their wire formats differ from ML-KEM-768.

| Variant | du | dv | Ciphertext bytes | Savings vs baseline |
| --- | ---: | ---: | ---: | ---: |
| ML-KEM-768 baseline | 10 | 4 | 1,088 | 0 |
| Leech A | 9 | 5 | 984 | 104 bytes (9.56%) |
| Leech B | 9 | 5 | 1,014 | 74 bytes (6.80%) |

## Evidence and limitations

**Measured results.** See [verification](verification/README.md) for the test matrix, benchmark environment and raw output. Round trips and differential tests check the cases exercised. The empirical tests in crypto_strength_audit.rs check sampled behavior, including implicit rejection and byte statistics. These checks cannot establish indistinguishability or certify a failure probability.

**Estimates.** scripts/dfr_estimator.py produces model-dependent numerical estimates. Its assumptions and numerical bounds have not been independently validated here. No failure rate is asserted for deployed implementations.

**Security status.** Neither experimental variant has an established IND-CCA2 guarantee in this repository. Shared parameters and the FO construction alone do not establish equivalent security. There is no static or ephemeral deployment recommendation. The baseline targets FIPS 203 and has no conformance certification in this package.

## Assembly check

Run from the repository root with Bash, Python 3.9+ and a Rust toolchain supporting x86_64-unknown-linux-gnu.

```bash
python3 -B scripts/test_ct2.py
bash scripts/ct2_audit.sh
```

The wrapper requests a fresh assembly file directly from Cargo. The scanner requires exactly one complete body each for decode_l24_torus_16q, decode_26bit and encode_26bit. It fails on missing, duplicate, empty or unterminated bodies, mismatched size directives and recognized integer division instructions. It reports jumps for manual review.

CT1 denotes source design intent. CT2 scans ordinary rustc assembly mnemonics in those three bodies only. It does not follow calls, decode raw bytes, analyze memory access or classify branches by data dependence. CT3 timing measurements depend on the specific binary, CPU and input classes. None of these checks proves constant-time execution.

## Checked API and migration from P0

The root-level deterministic functions have moved to `leech24_kem::deterministic`. The internal kem module is private. Existing tests can import keygen, encaps and decaps from deterministic and propagate errors from encaps and decaps with `?`. Use the typed interface for fresh randomness.

```rust
use leech24_kem::{generate_keypair, Ciphertext, Error, KemVariant};

fn example() -> Result<(), Error> {
    let variant = KemVariant::MlKem768Baseline;
    let (public, private) = generate_keypair(variant)?;
    let (sent, ciphertext) = public.encapsulate()?;
    let received = Ciphertext::from_bytes(variant, ciphertext.as_bytes())?;
    let recovered = private.decapsulate(&received)?;
    assert!(sent.as_bytes() == recovered.as_bytes());
    Ok(())
}
```

* Each key belongs to one variant. Key generation is domain-separated, so one seed gives a different key pair per variant. generate_keypair takes the variant, encapsulate uses the key's variant, and decapsulate returns Error::VariantMismatch for a ciphertext imported for another variant. Key bytes do not record a variant, so both from_bytes functions take it from the caller.
* EncapsulationKey::from_bytes checks length and canonical encoding. DecapsulationKey::from_bytes checks the expanded key length, polynomial encodings, embedded public key and its stored hash. These checks do not establish ownership or key provenance.
* Select the expected variant in the calling protocol. Ciphertext::from_bytes checks its length and retains that variant. Same-length invalid ciphertexts follow implicit rejection.
* generate_keypair and encapsulate use getrandom. OS randomness errors propagate to the caller. The typed private key, shared secret and random input buffers use zeroize on drop. Caller-owned copies, deterministic test buffers and all internal arithmetic temporaries are outside this guarantee.
* The wire formats are unchanged. The deterministic benchmark includes validation on each raw key operation. Typed keys validate on import.

## Reproduction

On Linux x86-64, use Rust stable with AVX-512 support, Python 3.9+, Bash, taskset and OpenSSL 3.5+ with ML-KEM enabled. The [ACVP sample data](crates/leech24-kem/tests/vectors/README.md) is included. No NIST download is required to run tests.

```bash
cargo test --workspace --locked
bash scripts/verify.sh --tests-only
CPU=0 bash scripts/verify.sh
```

The first command runs ordinary Rust tests. The second runs the Linux checks including the scanner, release builds and the explicitly selected OpenSSL integration test. The last adds SIMD, KEM and CT3 benchmarks. Set CPU to an allowed logical processor and RESULTS to a new output directory if desired. CPU support determines the runtime SIMD path. Tests for ML-KEM-768 interoperability apply to the baseline only.

## Citation

Michael Evans ([ORCID](https://orcid.org/0009-0000-6115-4423)). 2026. *Leech24: SIMD Leech lattice decoding and experimental key encapsulation in Rust* (version 0.2.0) [Computer software]. Zenodo. [https://doi.org/10.5281/zenodo.25435873](https://doi.org/10.5281/zenodo.25435873)

Use [CITATION.cff](CITATION.cff) for citation managers. The [Zenodo metadata](.zenodo.json) describes the same software record.

## License

You may use the original project software under either the [MIT License](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE), at your choice. Dependencies and third-party materials retain their own terms. See the [NIST vector provenance](crates/leech24-kem/tests/vectors/README.md).
