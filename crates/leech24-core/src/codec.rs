//! Division-free Index-`2^26` SNF Quotient Codec (`encode_26bit` / `decode_26bit`)
//! and 10-block truncated `v_{0..239}` 256-bit key reconciliation helpers.
//!
//! Algebraic structure:
//! - `B` is an exact HNF basis of `L_24 = sqrt(8) * Lambda_24` in MOG coordinates (`det(B) = 2^36`).
//! - `D = diag(4, 4, 2, 2, ..., 2)` defines the sublattice `M = span(D * B)` of index `[L_24 : M] = 2^26`.
//! - Every column of `16 * B^(-1)` is divisible by `D_j`, so `16 * Z^24 subset M subset 2*L_24 subset L_24`.
//! - Consequently, toroidal wrap-around modulo `16*q` leaves the 26-bit coset invariant, and
//!   all encoding/decoding arithmetic uses only multiply-adds, shifts, and bitmasks (zero divisions).

use subtle::ConditionallySelectable;

use crate::ct::ct_lt_i64;
use crate::decoder::decode_l24_torus_16q;

/// HNF basis `B` of `L_24` reduced modulo 16 (`B mod 16`, rows are basis vectors).
pub const LEECH_BASIS_MOD16: [[i8; 24]; 24] = [
    [  1,   1,   1,   1,   1,   1,   1,   1,   1,   1,   1,   1,   1,   1,   1,   1,   1,   1,   1,   1,   1,   1,   1,   5],
    [  0,   2,   0,   0,   0,   0,   0,   2,   0,   0,   0,   2,   0,   2,   0,   0,   0,   0,   0,   2,   2,   0,   2,   2],
    [  0,   0,   2,   0,   0,   0,   0,   2,   0,   0,   0,   2,   0,   0,   2,   0,   0,   0,   2,   0,   2,   2,   2,   0],
    [  0,   0,   0,   2,   0,   0,   0,   2,   0,   0,   0,   2,   0,   0,   0,   2,   0,   2,   2,   2,   2,   0,   0,   0],
    [  0,   0,   0,   0,   2,   0,   0,   2,   0,   0,   0,   0,   0,   2,   2,   0,   0,   2,   0,   2,   2,   2,   0,   0],
    [  0,   0,   0,   0,   0,   2,   0,   2,   0,   0,   0,   0,   0,   2,   0,   2,   0,   0,   2,   2,   0,   2,   2,   0],
    [  0,   0,   0,   0,   0,   0,   2,   2,   0,   0,   0,   0,   0,   0,   2,   2,   0,   2,   2,   0,   0,   2,   0,   2],
    [  0,   0,   0,   0,   0,   0,   0,   4,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   4],
    [  0,   0,   0,   0,   0,   0,   0,   0,   2,   0,   0,   2,   0,   2,   2,   0,   0,   2,   2,   0,   2,   0,   0,   2],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   2,   0,   2,   0,   2,   0,   2,   0,   2,   0,   2,   0,   2,   0,   2],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   2,   2,   0,   0,   2,   2,   0,   0,   2,   2,   0,   0,   2,   2],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   4,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   4],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   2,   2,   2,   2,   0,   0,   0,   0,   2,   2,   2,   2],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   4,   0,   0,   0,   0,   0,   0,   0,   0,   0,   4],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   4,   0,   0,   0,   0,   0,   0,   0,   0,   4],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   4,   0,   0,   0,   0,   0,   0,   0,   4],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   2,   2,   2,   2,   2,   2,   2,   2],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   4,   0,   0,   0,   0,   0,   4],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   4,   0,   0,   0,   0,   4],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   4,   0,   0,   0,   4],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   4,   0,   0,   4],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   4,   0,   4],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   4,   4],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   8],
];

/// Exact integer inverse matrix `8 * B^(-1)` (all entries fit in `i8`, max abs = 57).
pub const LEECH_BINV8: [[i8; 24]; 24] = [
    [  8,  -4,  -4,  -4,  -4,  -4,  -4,  10,  -4,  -4,  -4,  10,  -4,  10,  10,  10,  -4,  10,  12,  12,  12,  12,  10, -57],
    [  0,   4,   0,   0,   0,   0,   0,  -2,   0,   0,   0,  -2,   0,  -2,   0,   0,   0,   0,   0,  -2,  -2,   0,  -2,   5],
    [  0,   0,   4,   0,   0,   0,   0,  -2,   0,   0,   0,  -2,   0,   0,  -2,   0,   0,   0,  -2,   0,  -2,  -2,  -2,   7],
    [  0,   0,   0,   4,   0,   0,   0,  -2,   0,   0,   0,  -2,   0,   0,   0,  -2,   0,  -2,  -2,  -2,  -2,   0,   0,   7],
    [  0,   0,   0,   0,   4,   0,   0,  -2,   0,   0,   0,   0,   0,  -2,  -2,   0,   0,  -2,   0,  -2,  -2,  -2,   0,   7],
    [  0,   0,   0,   0,   0,   4,   0,  -2,   0,   0,   0,   0,   0,  -2,   0,  -2,   0,   0,  -2,  -2,   0,  -2,  -2,   7],
    [  0,   0,   0,   0,   0,   0,   4,  -2,   0,   0,   0,   0,   0,   0,  -2,  -2,   0,  -2,  -2,   0,   0,  -2,   0,   5],
    [  0,   0,   0,   0,   0,   0,   0,   2,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,  -1],
    [  0,   0,   0,   0,   0,   0,   0,   0,   4,   0,   0,  -2,   0,  -2,  -2,   0,   0,  -2,  -2,   0,  -2,   0,   0,   5],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   4,   0,  -2,   0,  -2,   0,  -2,   0,  -2,   0,  -2,   0,  -2,   0,   5],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   4,  -2,   0,   0,  -2,  -2,   0,   0,  -2,  -2,   0,   0,  -2,   5],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   2,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,  -1],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   4,  -2,  -2,  -2,   0,   0,   0,   0,  -2,  -2,  -2,   5],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   2,   0,   0,   0,   0,   0,   0,   0,   0,   0,  -1],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   2,   0,   0,   0,   0,   0,   0,   0,   0,  -1],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   2,   0,   0,   0,   0,   0,   0,   0,  -1],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   4,  -2,  -2,  -2,  -2,  -2,  -2,   5],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   2,   0,   0,   0,   0,   0,  -1],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   2,   0,   0,   0,   0,  -1],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   2,   0,   0,   0,  -1],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   2,   0,   0,  -1],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   2,   0,  -1],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   2,  -1],
    [  0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   0,   1],
];

/// Division-free encoding of a 26-bit message (`msg & 0x03FF_FFFF`) into 24 coefficients in `[0, q)`.
pub fn encode_26bit(msg: u32, q: i64) -> [i16; 24] {
    let mut u = [0i64; 24];
    u[0] = (msg & 3) as i64;
    u[1] = ((msg >> 2) & 3) as i64;
    let mut j = 2usize;
    while j < 24 {
        u[j] = ((msg >> (j + 2)) & 1) as i64;
        j += 1;
    }

    let mut out = [0i16; 24];
    let mut col = 0usize;
    while col < 24 {
        let mut acc: i64 = 0;
        let mut row = 0usize;
        while row < 24 {
            acc += u[row] * (LEECH_BASIS_MOD16[row][col] as i64);
            row += 1;
        }
        let c_mod16 = acc & 15;
        // Division-free rounding: ((q * c_mod16 + 8) >> 4), conditionally reduced mod q.
        let t = (q * c_mod16 + 8) >> 4;
        let ge_q = !ct_lt_i64(t, q);
        let reduced = i64::conditional_select(&t, &(t - q), ge_q);
        out[col] = reduced as i16;
        col += 1;
    }
    out
}

/// Division-free constant-time decoding of 24 noisy coefficients `v[i] in [0, q)` to a 26-bit message.
pub fn decode_26bit(v: &[i16; 24], q: i64) -> u32 {
    let mut y = [0i64; 24];
    let mut i = 0usize;
    while i < 24 {
        // Scale canonical v[i] in [0, q) to Y[i] = 16 * v[i] in [0, 16*q).
        y[i] = (v[i] as i64) << 4;
        i += 1;
    }

    let res = decode_l24_torus_16q(&y, q);
    let c = res.lattice_point;

    // Extract SNF coset coordinates: u_j = ((c . col_j(8 * B^-1)) >> 3) mod D_j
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

/// Encodes a 256-bit shared secret (`[u8; 32]`) across 10 identical `Lambda_24` blocks
/// for the truncated `v_{0..239}` ML-KEM layout (260 bits capacity, 4 high bits zero-padded).
pub fn encode_256bit_10blocks(key: &[u8; 32], q: i64) -> [i16; 240] {
    let mut out = [0i16; 240];
    let mut blk = 0usize;
    while blk < 10 {
        let mut msg: u32 = 0;
        let mut bit = 0usize;
        while bit < 26 {
            let global_bit = blk * 26 + bit;
            if global_bit < 256 {
                let byte_val = key[global_bit >> 3];
                let b = ((byte_val >> (global_bit & 7)) & 1) as u32;
                msg |= b << bit;
            }
            bit += 1;
        }
        let block_coeffs = encode_26bit(msg, q);
        let base = blk * 24;
        let mut i = 0usize;
        while i < 24 {
            out[base + i] = block_coeffs[i];
            i += 1;
        }
        blk += 1;
    }
    out
}

/// Decodes 240 noisy coefficients (`v_{0..239}`) into a 256-bit shared secret (`[u8; 32]`).
pub fn decode_256bit_10blocks(v: &[i16; 240], q: i64) -> [u8; 32] {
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
        let msg = decode_26bit(&block, q);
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
