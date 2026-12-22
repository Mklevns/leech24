# Leech24 reference specification · v0.2.0

This document defines the byte-level behavior that an independent implementation should reproduce. The two Leech formats are experimental. Only the baseline targets [FIPS 203](https://doi.org/10.6028/NIST.FIPS.203). The [parameter file](parameters.json), [frozen examples](../crates/leech24-kem/tests/vectors/research.txt) and this document belong to the same release. Report discrepancies against the tag.

## 1. Conventions and inputs

Use zero-based indices, half-open slices and concatenation in the written order. Bit i of a byte string is bit i mod 8 of byte floor(i/8), starting at the least significant bit. Pack a sequence of d-bit integers by appending the low d bits of each integer in that order. All divisions below that specify floor operate on nonnegative integers.

Use the ring R = (Z/3329Z)[X]/(X^256 + 1), rank k = 3 and both centered binomial parameters equal to 2. Use the FIPS 203 NTT, inverse NTT, sampling, polynomial multiplication and byte encoding conventions. H is SHA3-256, G is SHA3-512 split into two 32-byte halves in order, and J is SHAKE256 with 32 output bytes. The deterministic interface takes 32-byte strings d and z for key generation and a separate 32-byte m for encapsulation. The typed interface draws fresh inputs from the operating system.

| ID | u bits | v bits | v terms | u bytes | v bytes | Total bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| baseline | 10 | 4 | 256 | 960 | 128 | 1,088 |
| a | 9 | 5 | 192 | 864 | 120 | 984 |
| b | 9 | 5 | 240 | 864 | 150 | 1,014 |

The caller supplies the format. No identifier is serialized. Each format has a domain label L, an ASCII byte string that enters the hash inputs below but never the wire format. The baseline label is empty, so its hashes are those of FIPS 203. Format a uses `LEECH24-768-A` and format b uses `LEECH24-768-B`, 13 bytes each.

For a canonical residue x and packed integer t, use

```text
Compress(x,d)   = floor((2^d * x + 1664) / 3329) mod 2^d
Decompress(t,d) = floor((3329 * t + 2^(d-1)) / 2^d)
```

## 2. Keys and encryption

Use FIPS 203 Algorithms 13 and 16 with k = 3. In particular, derive the matrix and noise seeds from G(d || 0x03 || L). With the empty baseline label this is the FIPS 203 derivation, and one seed d gives an unrelated key pair for each format. The 1,184-byte public key ek contains three 384-byte encodings of the transformed public vector followed by the 32-byte matrix seed. The 2,400-byte expanded key dk contains the 1,152-byte encoded transformed secret, ek, H(ek) and z.

For encapsulation compute (K, coins) = G(m || H(ek) || L). Follow Algorithm 14 through sampling and polynomial operations. With A the expanded matrix, t the public vector and r, e1, e2 the sampled encryption polynomials in coefficient notation, compute

```text
u = transpose(A) * r + e1
v = transpose(t) * r + e2 + Embed(m)
```

The baseline embeds each bit with Decompress(bit,1). For A and B embed the 192 or 240 outputs of section 3 followed by zeros up to 256. Compress and pack each of the three u polynomials in order, then the indicated prefix of v. Return K and the concatenated ciphertext. The remaining 64 or 16 coefficients are omitted only after the polynomial operations. The polynomial dimension remains 256.

## 3. Experimental message codec

Each format splits m into words of 13 + t bits, where t is its number of free h bits:

| ID | Words | Word bits | t | Last word | Coefficients |
| --- | ---: | ---: | ---: | --- | ---: |
| a | 8 | 32 | 19 | full | 192 |
| b | 10 | 26 | 13 | 22 bits and four zero bits | 240 |

Split m into consecutive little-endian words of that size. Each word produces 24 coordinates. Use the exact ordered HEXACODE and MOG_COL_TABLE constants in [hexacode.rs](../crates/leech24-core/src/hexacode.rs) as normative tables. A coordinate has index 4j + r for column j and row r.

For each word x, set s = x bit 0, gidx = bits 1 through 12 and hidx = the t bits from bit 13. Within gidx, take p from bit 0, the HEXACODE row index from bits 1 through 6 and five top-row bits from bits 7 through 11. The sixth top bit is p XOR the other five. For each column j, use the four binary entries of MOG_COL_TABLE[8p + 2w[j] + top[j]] as g[4j..4j+4], where w is the selected HEXACODE row.

Set h[0..t] to the low-to-high bits of hidx, h[t..23] to zero and h[23] to s XOR the first t bits of h. Any t up to 23 gives a point of the lattice; t = 23 would use all 36 bits a block can carry. For each coordinate emit floor((3329 * (s + 2g[i] + 4h[i]) + 4) / 8). For example, word zero emits only zeros. Word one emits 416 for the first 23 coordinates and 2,081 for the last.

On decoding, multiply each recovered residue by 8 and pass the resulting vector to the reference decoder. Its output c is a representative in [0,16)^24. The admissible points are those accepted by is_in_l24 in the normative table file. Minimize the sum of squared residuals with each residual y[i] − 3329c[i] centered modulo 16q in (−8q,8q]. For ties choose the lexicographically greatest residual vector. The i64 implementation defines the comparison target for the portable u32 and x86 implementations.

Read s from bit 0 of c[0], g from bit 1 of every c[i] and hidx from bit 2 of c[0..t]. Recover p by XOR of the first column. For each of the first three columns with bits b0 through b3, compute b1 XOR (2b2) XOR (3b3). These three two-bit symbols give the HEXACODE row index from most to least significant. Use g[4j] for the five stored top bits. Reassemble x, concatenate words low bit first and retain the first 256 bits. The decoder searches the whole lattice whatever t is, so t changes capacity but not the decoding error rate per block. This codec differs from the core crate’s standalone basis codec.

## 4. Import, decryption and rejection

Validate byte counts before unpacking. Reject 12-bit key coefficients outside [0,3329), including the embedded public key in dk. Check H(ek) against the stored digest. These import rules also apply to the deterministic operations. Select a variant before importing a ciphertext.

Unpack and decompress u and the transmitted part of v. Compute the full product of the secret vector with u as in FIPS 203 Algorithm 15. Subtract the corresponding coefficients from v modulo q. For the baseline apply Compress(x,1) and pack. For the experimental variants decode the first 240 residues as in section 3.

Given recovered m', compute (K', coins') = G(m' || H(ek) || L). Re-encrypt m' with coins' under the same variant. Return K' on byte equality and J(z || L || ciphertext) otherwise. Because key generation is labelled, a key pair belongs to the format it was generated for. The key encodings do not record the format, so an importer must state it. The typed interface keeps the format with each key, encapsulates under it and rejects a ciphertext imported for another format. A wrong-length input is an import error. A same-length mismatch returns a 32-byte result without an explicit validity indicator.

## 5. Conformance boundary

For the public fixture, read lowercase hex fields d and z, and the fields ek, dk, m, ct and ss prefixed by each variant ID. All three key pairs derive from the same d and z. Compare every byte in both directions. These are implementation-generated examples. Only the baseline has external [NIST ACVP sample cases](../crates/leech24-kem/tests/vectors/README.md) and OpenSSL interoperability checks. The specification defines behavior and makes no assertion of security equivalence or deployment suitability.
