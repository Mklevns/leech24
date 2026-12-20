//! Exact MOG Hexacode `H_6` ([6, 3, 4]_4) and 4x6 MOG column tables for `G_24` / `L_24`.
//!
//! Coordinates are ordered by column: `index = 4 * col + row` (`col in 0..6`, `row in 0..4`),
//! so each of the 6 MOG columns occupies a contiguous 4-element slice.

/// All 64 codewords of the `[6, 3, 4]_4` Hexacode `H_6` over `F_4 = {0, 1, 2 (w), 3 (w^2)}`.
///
/// Weight enumerator: `{0: 1, 4: 45, 6: 18}`.
pub const HEXACODE: [[u8; 6]; 64] = [
    [0, 0, 0, 0, 0, 0], [0, 0, 1, 1, 1, 1], [0, 0, 2, 2, 2, 2], [0, 0, 3, 3, 3, 3],
    [0, 1, 0, 1, 3, 2], [0, 1, 1, 0, 2, 3], [0, 1, 2, 3, 1, 0], [0, 1, 3, 2, 0, 1],
    [0, 2, 0, 2, 1, 3], [0, 2, 1, 3, 0, 2], [0, 2, 2, 0, 3, 1], [0, 2, 3, 1, 2, 0],
    [0, 3, 0, 3, 2, 1], [0, 3, 1, 2, 3, 0], [0, 3, 2, 1, 0, 3], [0, 3, 3, 0, 1, 2],
    [1, 0, 0, 1, 2, 3], [1, 0, 1, 0, 3, 2], [1, 0, 2, 3, 0, 1], [1, 0, 3, 2, 1, 0],
    [1, 1, 0, 0, 1, 1], [1, 1, 1, 1, 0, 0], [1, 1, 2, 2, 3, 3], [1, 1, 3, 3, 2, 2],
    [1, 2, 0, 3, 3, 0], [1, 2, 1, 2, 2, 1], [1, 2, 2, 1, 1, 2], [1, 2, 3, 0, 0, 3],
    [1, 3, 0, 2, 0, 2], [1, 3, 1, 3, 1, 3], [1, 3, 2, 0, 2, 0], [1, 3, 3, 1, 3, 1],
    [2, 0, 0, 2, 3, 1], [2, 0, 1, 3, 2, 0], [2, 0, 2, 0, 1, 3], [2, 0, 3, 1, 0, 2],
    [2, 1, 0, 3, 0, 3], [2, 1, 1, 2, 1, 2], [2, 1, 2, 1, 2, 1], [2, 1, 3, 0, 3, 0],
    [2, 2, 0, 0, 2, 2], [2, 2, 1, 1, 3, 3], [2, 2, 2, 2, 0, 0], [2, 2, 3, 3, 1, 1],
    [2, 3, 0, 1, 1, 0], [2, 3, 1, 0, 0, 1], [2, 3, 2, 3, 3, 2], [2, 3, 3, 2, 2, 3],
    [3, 0, 0, 3, 1, 2], [3, 0, 1, 2, 0, 3], [3, 0, 2, 1, 3, 0], [3, 0, 3, 0, 2, 1],
    [3, 1, 0, 2, 2, 0], [3, 1, 1, 3, 3, 1], [3, 1, 2, 0, 0, 2], [3, 1, 3, 1, 1, 3],
    [3, 2, 0, 1, 0, 1], [3, 2, 1, 0, 1, 0], [3, 2, 2, 3, 2, 3], [3, 2, 3, 2, 3, 2],
    [3, 3, 0, 0, 3, 3], [3, 3, 1, 1, 2, 2], [3, 3, 2, 2, 1, 1], [3, 3, 3, 3, 0, 0],
];

/// MOG 4-bit column table indexed by `(p << 3) | (sym << 1) | b0`.
pub const MOG_COL_TABLE: [[u8; 4]; 16] = [
    [0, 0, 0, 0], // p=0, sym=0, b0=0
    [1, 1, 1, 1], // p=0, sym=0, b0=1
    [0, 0, 1, 1], // p=0, sym=1, b0=0
    [1, 1, 0, 0], // p=0, sym=1, b0=1
    [0, 1, 0, 1], // p=0, sym=2, b0=0
    [1, 0, 1, 0], // p=0, sym=2, b0=1
    [0, 1, 1, 0], // p=0, sym=3, b0=0
    [1, 0, 0, 1], // p=0, sym=3, b0=1
    [0, 1, 1, 1], // p=1, sym=0, b0=0
    [1, 0, 0, 0], // p=1, sym=0, b0=1
    [0, 1, 0, 0], // p=1, sym=1, b0=0
    [1, 0, 1, 1], // p=1, sym=1, b0=1
    [0, 0, 1, 0], // p=1, sym=2, b0=0
    [1, 1, 0, 1], // p=1, sym=2, b0=1
    [0, 0, 0, 1], // p=1, sym=3, b0=0
    [1, 1, 1, 0], // p=1, sym=3, b0=1
];

/// Checks exact membership in `L_24 = sqrt(8) * Lambda_24 subset Z^24` (MOG coordinates).
///
/// Note: Intended for verification and testing (not a secret-dependent hot path).
pub fn is_in_l24(x: &[i64; 24]) -> bool {
    let m = x[0] & 1;
    let mut sum: i64 = 0;
    let mut b = [0u8; 24];

    let mut i = 0;
    while i < 24 {
        if (x[i] & 1) != m {
            return false;
        }
        sum += x[i];
        b[i] = (((x[i] - m) >> 1) & 1) as u8;
        i += 1;
    }

    if (sum & 7) != (m << 2) {
        return false;
    }

    // Check MOG Golay G_24 rules:
    // 1. All 6 columns share the same parity p.
    // 2. Top row parity equals p.
    // 3. 6-tuple of F_4 column projections is a codeword in HEXACODE.
    let p = b[0] ^ b[1] ^ b[2] ^ b[3];
    let mut top_parity = 0u8;
    let mut syms = [0u8; 6];
    let mut col = 0;
    while col < 6 {
        let base = col * 4;
        let cp = b[base] ^ b[base + 1] ^ b[base + 2] ^ b[base + 3];
        if cp != p {
            return false;
        }
        top_parity ^= b[base];
        syms[col] = (b[base + 1] * 1) ^ (b[base + 2] * 2) ^ (b[base + 3] * 3);
        col += 1;
    }
    if top_parity != p {
        return false;
    }

    let mut found = false;
    let mut idx = 0;
    while idx < 64 {
        if HEXACODE[idx] == syms {
            found = true;
        }
        idx += 1;
    }
    found
}
