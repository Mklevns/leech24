//! q/8 MOG-direct codec for Leech A and B.
//!
//! A block of 24 coefficients carries a point of `(q / 8) * L_24` modulo `q`. Its
//! coordinates are `c_i = s + 2 g_i + 4 h_i` with `s` one bit, `g` a Golay codeword (12
//! bits) and `h` an even- or odd-weight word (parity `s`), so a block can carry up to
//! 1 + 12 + 23 = 36 bits. The decoder always finds the nearest point of the full
//! lattice, so its error rate does not depend on how many of those bits are used.
//!
//! - B uses ten 26-bit words (13 free `h` bits) in 240 coefficients.
//! - A uses eight 32-bit words (19 free `h` bits) in 192 coefficients. The 48 freed
//!   coefficients pay for `dv = 5` at A's original 984-byte size.

use leech24_core::{HEXACODE, MOG_COL_TABLE};
use leech24_simd::decode_l24_simd;

/// Encodes 26 message bits into 24 coefficients `v[i] in [0, q)` using `(q / 8) * L_24`.
#[inline]
pub fn encode_26bit_q8(msg: u32, q: i64) -> [i16; 24] {
    encode_word_q8(msg, 13, q)
}

/// Encodes 32 message bits into 24 coefficients `v[i] in [0, q)` using `(q / 8) * L_24`.
#[inline]
pub fn encode_32bit_q8(msg: u32, q: i64) -> [i16; 24] {
    encode_word_q8(msg, 19, q)
}

/// Encodes `13 + h_bits` message bits: `s` (bit 0), the Golay index (bits 1..13) and
/// `h_0..h_{h_bits}` (bits 13..). `h_{h_bits}..h_22` are zero and `h_23` sets the parity.
#[inline]
fn encode_word_q8(msg: u32, h_bits: usize, q: i64) -> [i16; 24] {
    debug_assert!(h_bits <= 19);
    let m = (msg & 1) as usize;
    let golay12 = (msg >> 1) & 0x0FFF;
    let h_word = (msg >> 13) & ((1u32 << h_bits) - 1);

    // 12-bit MOG Golay codeword g in G_24
    let p = (golay12 & 1) as usize;
    let w_idx = ((golay12 >> 1) & 63) as usize;
    let w = HEXACODE[w_idx];
    let mut b0s = [0usize; 6];
    let mut b0_par = p;
    let mut col = 0;
    while col < 5 {
        b0s[col] = ((golay12 >> (7 + col)) & 1) as usize;
        b0_par ^= b0s[col];
        col += 1;
    }
    b0s[5] = b0_par;

    let mut g = [0usize; 24];
    col = 0;
    while col < 6 {
        let bits = MOG_COL_TABLE[(p << 3) | ((w[col] as usize) << 1) | b0s[col]];
        let base = col * 4;
        g[base] = bits[0] as usize;
        g[base + 1] = bits[1] as usize;
        g[base + 2] = bits[2] as usize;
        g[base + 3] = bits[3] as usize;
        col += 1;
    }

    // h_bits message bits in h_0.., the rest of h_0..h_22 zero, h_23 = parity ^ m
    let mut h = [0usize; 24];
    let mut h_par = m;
    let mut i = 0;
    while i < h_bits {
        let bit = ((h_word >> i) & 1) as usize;
        h[i] = bit;
        h_par ^= bit;
        i += 1;
    }
    h[23] = h_par;

    // c_i = m + 2*g_i + 4*h_i in 0..7; v_i = round(c_i * q / 8)
    let mut v = [0i16; 24];
    i = 0;
    while i < 24 {
        let c = (m + (g[i] << 1) + (h[i] << 2)) as i64;
        v[i] = (((c * q) + 4) >> 3) as i16;
        i += 1;
    }
    v
}

/// Decodes 24 noisy coefficients `v[i] in [0, q)` to 26 bits using `(q / 8) * L_24` via SIMD.
#[inline]
pub fn decode_26bit_q8_simd(v: &[i16; 24], q: i64) -> u32 {
    decode_word_q8_simd(v, 13, q)
}

/// Decodes 24 noisy coefficients `v[i] in [0, q)` to 32 bits using `(q / 8) * L_24` via SIMD.
#[inline]
pub fn decode_32bit_q8_simd(v: &[i16; 24], q: i64) -> u32 {
    decode_word_q8_simd(v, 19, q)
}

/// Nearest point of the full lattice, then reads `s`, the Golay index and `h_0..h_{h_bits}`.
#[inline]
fn decode_word_q8_simd(v: &[i16; 24], h_bits: usize, q: i64) -> u32 {
    let mut y = [0i64; 24];
    let mut i = 0;
    while i < 24 {
        y[i] = (v[i] as i64) << 3;
        i += 1;
    }
    let c = decode_l24_simd(&y, q).lattice_point;

    let m = (c[0] & 1) as u32;
    let mut g = [0u32; 24];
    i = 0;
    while i < 24 {
        g[i] = ((c[i] >> 1) & 1) as u32;
        i += 1;
    }

    // Extract 12-bit MOG Golay index in O(1)
    let p = g[0] ^ g[1] ^ g[2] ^ g[3];
    let a = g[1] ^ (g[2] << 1) ^ (g[3] * 3);
    let b = g[5] ^ (g[6] << 1) ^ (g[7] * 3);
    let c_sym = g[9] ^ (g[10] << 1) ^ (g[11] * 3);
    let w_idx = (a << 4) | (b << 2) | c_sym;
    let mut golay12 = p | (w_idx << 1);
    let mut col = 0;
    while col < 5 {
        golay12 |= g[col * 4] << (7 + col);
        col += 1;
    }

    // Extract h_0..h_{h_bits}
    let mut h_word = 0u32;
    i = 0;
    while i < h_bits {
        h_word |= (((c[i] >> 2) & 1) as u32) << i;
        i += 1;
    }

    m | (golay12 << 1) | (h_word << 13)
}

/// Encodes a 256-bit secret into 240 coefficients (`10 x 26 = 260 >= 256` bits) at `q / 8`.
pub fn encode_256bit_10blocks_q8(key: &[u8; 32], q: i64) -> [i16; 240] {
    let mut out = [0i16; 240];
    let mut blk = 0usize;
    while blk < 10 {
        let mut msg = 0u32;
        let mut bit = 0usize;
        while bit < 26 {
            let global_bit = blk * 26 + bit;
            if global_bit < 256 {
                let b = ((key[global_bit >> 3] >> (global_bit & 7)) & 1) as u32;
                msg |= b << bit;
            }
            bit += 1;
        }
        let encoded = encode_26bit_q8(msg, q);
        out[blk * 24..(blk + 1) * 24].copy_from_slice(&encoded);
        blk += 1;
    }
    out
}

/// Decodes 240 noisy coefficients into a 256-bit secret at `q / 8` using the SIMD decoder.
pub fn decode_256bit_10blocks_q8_simd(v: &[i16; 240], q: i64) -> [u8; 32] {
    let mut key = [0u8; 32];
    let mut blk = 0usize;
    while blk < 10 {
        let mut block = [0i16; 24];
        block.copy_from_slice(&v[blk * 24..(blk + 1) * 24]);
        let msg = decode_26bit_q8_simd(&block, q);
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

/// Encodes a 256-bit secret into 192 coefficients (`8 x 32 = 256` bits) at `q / 8`.
pub fn encode_256bit_8blocks_q8(key: &[u8; 32], q: i64) -> [i16; 192] {
    let mut out = [0i16; 192];
    let mut blk = 0usize;
    while blk < 8 {
        let mut word = [0u8; 4];
        word.copy_from_slice(&key[blk * 4..blk * 4 + 4]);
        let encoded = encode_32bit_q8(u32::from_le_bytes(word), q);
        out[blk * 24..(blk + 1) * 24].copy_from_slice(&encoded);
        blk += 1;
    }
    out
}

/// Decodes 192 noisy coefficients into a 256-bit secret at `q / 8` using the SIMD decoder.
pub fn decode_256bit_8blocks_q8_simd(v: &[i16; 192], q: i64) -> [u8; 32] {
    let mut key = [0u8; 32];
    let mut blk = 0usize;
    while blk < 8 {
        let mut block = [0i16; 24];
        block.copy_from_slice(&v[blk * 24..(blk + 1) * 24]);
        let msg = decode_32bit_q8_simd(&block, q);
        key[blk * 4..blk * 4 + 4].copy_from_slice(&msg.to_le_bytes());
        blk += 1;
    }
    key
}
