//! FIPS 203 ML-KEM sampling (`SampleNTT`, `SamplePolyCBD_2`), division-free `Compress_d`/
//! `Decompress_d`, and general `ByteEncode_d` / `ByteDecode_d` for 256-coeff and truncated
//! 192- and 240-coeff (`v_{0..191}`, `v_{0..239}`) polynomials.

use sha3::digest::{ExtendableOutput, Update, XofReader};
use sha3::{Shake128, Shake256};

use crate::ntt::{barrett_mod_q, Q};

/// Exact division-free multiplier `ceil(2^32 / 3329)` for `Compress_d` (`d <= 10`).
const M_3329: u64 = 1290168;

/// Division-free FIPS 203 `Compress_d(x)` for `x in [0, 3329)` and `1 <= d <= 10`.
#[inline(always)]
pub fn compress_d(x: i16, d: u32) -> u16 {
    let num = ((x as u64) << d) + 1664;
    (((num * M_3329) >> 32) & ((1u64 << d) - 1)) as u16
}

/// Division-free FIPS 203 `Decompress_d(y)` for `y in [0, 2^d)`.
#[inline(always)]
pub fn decompress_d(y: u16, d: u32) -> i16 {
    ((((y as u32) * (Q as u32)) + (1u32 << (d - 1))) >> d) as i16
}

/// Packs `coeffs.len()` `d`-bit integers (LSB-first) into `out` (`coeffs.len() * d / 8` bytes).
pub fn byte_encode_d(coeffs: &[u16], d: usize, out: &mut [u8]) {
    for b in out.iter_mut() {
        *b = 0;
    }
    let mut bit_pos = 0usize;
    for &c in coeffs {
        let mut b = 0usize;
        while b < d {
            let bit = ((c >> b) & 1) as u8;
            out[bit_pos >> 3] |= bit << (bit_pos & 7);
            bit_pos += 1;
            b += 1;
        }
    }
}

/// Unpacks `out.len()` `d`-bit integers (LSB-first) from `bytes`.
pub fn byte_decode_d(bytes: &[u8], d: usize, out: &mut [u16]) {
    let mut bit_pos = 0usize;
    for c in out.iter_mut() {
        let mut val = 0u16;
        let mut b = 0usize;
        while b < d {
            let bit = ((bytes[bit_pos >> 3] >> (bit_pos & 7)) & 1) as u16;
            val |= bit << b;
            bit_pos += 1;
            b += 1;
        }
        *c = val;
    }
}

/// FIPS 203 `SampleNTT(rho || j || i)` via SHAKE128 rejection sampling.
pub fn sample_ntt(rho: &[u8; 32], j: u8, i: u8) -> [i16; 256] {
    let mut hasher = Shake128::default();
    hasher.update(rho);
    hasher.update(&[j, i]);
    let mut reader = hasher.finalize_xof();

    let mut a = [0i16; 256];
    let mut idx = 0usize;
    let mut buf = [0u8; 168];
    while idx < 256 {
        reader.read(&mut buf);
        let mut pos = 0usize;
        while pos + 3 <= buf.len() && idx < 256 {
            let d1 = (buf[pos] as u16) | (((buf[pos + 1] & 0x0F) as u16) << 8);
            let d2 = ((buf[pos + 1] >> 4) as u16) | ((buf[pos + 2] as u16) << 4);
            if (d1 as i32) < Q {
                a[idx] = d1 as i16;
                idx += 1;
            }
            if idx < 256 && (d2 as i32) < Q {
                a[idx] = d2 as i16;
                idx += 1;
            }
            pos += 3;
        }
    }
    a
}

/// FIPS 203 `SamplePolyCBD_2(PRF_2(sigma, nonce))` via SHAKE256 (`eta = 2` for ML-KEM-768).
pub fn sample_cbd2(sigma: &[u8; 32], nonce: u8) -> [i16; 256] {
    let mut hasher = Shake256::default();
    hasher.update(sigma);
    hasher.update(&[nonce]);
    let mut reader = hasher.finalize_xof();
    let mut buf = [0u8; 128]; // 64 * eta = 128 bytes
    reader.read(&mut buf);

    let mut f = [0i16; 256];
    let mut i = 0usize;
    while i < 128 {
        let byte = buf[i];
        let a0 = ((byte >> 0) & 1) + ((byte >> 1) & 1);
        let b0 = ((byte >> 2) & 1) + ((byte >> 3) & 1);
        let a1 = ((byte >> 4) & 1) + ((byte >> 5) & 1);
        let b1 = ((byte >> 6) & 1) + ((byte >> 7) & 1);
        f[2 * i] = barrett_mod_q((a0 as i32) - (b0 as i32) + Q);
        f[2 * i + 1] = barrett_mod_q((a1 as i32) - (b1 as i32) + Q);
        i += 1;
    }
    f
}
