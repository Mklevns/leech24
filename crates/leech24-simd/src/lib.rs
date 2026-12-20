//! `leech24-simd` — Pillar 3 Step 3: Exact `i16`/`u32` SIMD Decoder (AVX2 & AVX-512).
//!
//! Targets bit-for-bit differential equivalence with `leech24-core`'s CT1 `i64`
//! reference decoder for all `1 <= q <= 3344` (including FIPS 203 ML-KEM `q = 3329`):
//! - Centered 1D residuals `e_i in (-4*q, 4*q]` fit in `i16` (`|e_i| <= 13,316` at `q = 3329`).
//! - All squared column and 24D path metrics fit in `u32` (`384 * q^2 <= 4,255,580,544 < u32::MAX`).
//! - Lexicographic tie-breaking is evaluated branchlessly in parallel across all 24 `i16` lanes
//!   using `movemask` + `reverse_bits()` (AVX2) or `cmpgt_epi16_mask` (AVX-512).

pub mod scalar_u32;

#[cfg(target_arch = "x86_64")]
pub mod avx2;

#[cfg(all(target_arch = "x86_64", feature = "avx512"))]
pub mod avx512;

use leech24_core::codec::LEECH_BINV8;
use leech24_core::DecodeResult;

/// Maximum modulus for which all unpruned 24D trellis path metrics (`384 * q^2`) fit in `u32`.
pub const MAX_U32_Q: i64 = 3344;

/// Backend selected by the current build and CPU.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Backend {
    Scalar,
    #[cfg(target_arch = "x86_64")]
    Avx2,
    #[cfg(all(target_arch = "x86_64", feature = "avx512"))]
    Avx512,
}

#[inline]
pub fn selected_backend() -> Backend {
    #[cfg(all(target_arch = "x86_64", feature = "avx512"))]
    if std::is_x86_feature_detected!("avx512f") && std::is_x86_feature_detected!("avx512bw") {
        return Backend::Avx512;
    }
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx2") {
        return Backend::Avx2;
    }
    Backend::Scalar
}

/// Runtime dispatch for 1 <= q <= MAX_U32_Q.
pub fn decode_l24_simd(y: &[i64; 24], q: i64) -> DecodeResult {
    debug_assert!((1..=MAX_U32_Q).contains(&q));
    // SAFETY: selected_backend checks all required CPU features.
    match selected_backend() {
        Backend::Scalar => scalar_u32::decode_l24_u32_scalar(y, q as u32),
        #[cfg(target_arch = "x86_64")]
        Backend::Avx2 => unsafe { avx2::decode_l24_u32_avx2(y, q as u32) },
        #[cfg(all(target_arch = "x86_64", feature = "avx512"))]
        Backend::Avx512 => unsafe { avx512::decode_l24_u32_avx512(y, q as u32) },
    }
}

/// SIMD decoding of 24 noisy coefficients `v[i] in [0, q)` to 26 bits.
pub fn decode_26bit_simd(v: &[i16; 24], q: i64) -> u32 {
    let mut y = [0i64; 24];
    let mut i = 0usize;
    while i < 24 {
        y[i] = (v[i] as i64) << 4;
        i += 1;
    }
    let res = decode_l24_simd(&y, q);
    let c = res.lattice_point;

    let mut msg: u32 = 0;
    let mut j = 0usize;
    while j < 24 {
        let mut acc: i64 = 0;
        let mut row = 0usize;
        while row < 24 {
            acc += c[row] * (LEECH_BINV8[row][j] as i64);
            row += 1;
        }
        let coord = acc >> 3;
        if j == 0 {
            msg |= (coord & 3) as u32;
        } else if j == 1 {
            msg |= ((coord & 3) as u32) << 2;
        } else {
            msg |= ((coord & 1) as u32) << (j + 2);
        }
        j += 1;
    }
    msg
}

/// Decodes 240 noisy coefficients (`v_{0..239}`) into a 256-bit shared secret using the SIMD decoder.
pub fn decode_256bit_10blocks_simd(v: &[i16; 240], q: i64) -> [u8; 32] {
    let mut key = [0u8; 32];
    let mut blk = 0usize;
    while blk < 10 {
        let base = blk * 24;
        let mut block = [0i16; 24];
        let mut i = 0usize;
        while i < 24 {
            block[i] = v[base + i];
            i += 1;
        }
        let msg = decode_26bit_simd(&block, q);
        let mut bit = 0usize;
        while bit < 26 {
            let global_bit = blk * 26 + bit;
            if global_bit < 256 {
                let b = ((msg >> bit) & 1) as u8;
                key[global_bit >> 3] |= b << (global_bit & 7);
            }
            bit += 1;
        }
        blk += 1;
    }
    key
}
