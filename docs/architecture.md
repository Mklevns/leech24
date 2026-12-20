# Architecture and maintenance guide

## Dependency graph

```text
leech24-ct3                         leech24-ct3-kem
    |                                      |
    |                                leech24-kem
    |                                 |        |
    |                                 |   leech24-simd
    |                                 |        |
    +---------------------------> leech24-core <+
```

The root manifest controls shared dependencies and the release profile. The two CT3 executables depend on the libraries they measure. The benchmark binaries live inside the SIMD and KEM packages. The decoder has no dependency on the protocol.

## Decode path

1. The scalar reference in [decoder.rs](../crates/leech24-core/src/decoder.rs) accepts 24 integer coordinates and a modulus. It uses the tables in hexacode.rs and returns the lattice point, residual and distance. The core crate uses no_std and i64 arithmetic.
2. [The SIMD dispatcher](../crates/leech24-simd/src/lib.rs) exposes the same result type. Its supported modulus range is 1 through 3,344. The caller must respect that range in release builds. The accelerated path uses narrower arithmetic.
3. On x86-64, the avx512 Cargo feature makes the AVX-512 implementation available. The runtime checks for both F and BW, then tries AVX2, then portable u32. Other architectures use portable u32. The benchmark header reports the selected backend. Selection depends on both the build and the host.
4. The [differential suite](../crates/leech24-simd/tests/differential_fuzz.rs) compares complete results with the reference. Its vector tests also call each compiled, CPU-supported backend directly. The 26-bit test exercises the dispatched codec. The input corpus is finite.

## Protocol and serialization

[checked.rs](../crates/leech24-kem/src/checked.rs) owns the checked public boundary. Key generation uses fresh OS randomness. Imported keys are checked before use. The deterministic interface accepts caller-provided inputs for tests and benchmarks. Its encapsulation and decapsulation functions validate raw keys on each call.

The [KEM implementation](../crates/leech24-kem/src/kem.rs) shares key generation, polynomial operations, packing and the re-encryption check across variants. ntt.rs implements transforms and poly.rs supplies sampling and packing. The baseline encodes its message in 256 coefficients. Both experimental variants use [q8_codec.rs](../crates/leech24-kem/src/q8_codec.rs), mapping the 256 bits into ten 24-coordinate blocks. The last block uses 22 message bits. The separate core codec is used by its own reference tests.

| Field | Formula in bytes | Baseline | A | B |
| --- | --- | ---: | ---: | ---: |
| Compressed u | 3 × 256 × du / 8 | 960 | 864 | 864 |
| Compressed v | v count × dv / 8 | 128 | 120 | 150 |
| Ciphertext | u + v | 1,088 | 984 | 1,014 |

The 1,184-byte public key contains three packed polynomials and a 32-byte seed. The 2,400-byte expanded private key contains 1,152 bytes of packed secret polynomials, the public key, its 32-byte digest and a 32-byte rejection value. The application selects the variant. There is no separate variant tag in the byte string.

Malformed lengths produce errors during import. Equal-length ciphertexts go through decapsulation and implicit rejection. The typed private key and shared secret zeroize their owned buffers on drop. See the [API example](../README.md#checked-api-and-migration-from-p0) for handling caller-owned bytes.

## Change checklist

* When changing the wire format, update the variant methods, byte-count tests and interoperability documentation together.
* When adding a decoder, implement the runtime capability check, direct reference comparison and benchmark backend label together. Keep the scalar reference independent.
* When changing benchmark columns, update the parser, fixture tests and schema version together. Keep previous results with the schema that produced them.
* The NIST and OpenSSL tests apply only to the baseline. Refer to [verification limits](../README.md#evidence-and-limitations) before interpreting timing or functional results.
