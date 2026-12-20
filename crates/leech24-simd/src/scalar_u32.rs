//! Portable `i16`/`u32` CT1 decoder and O(1) branchless column precomputation.

use leech24_core::{DecodeResult, HEXACODE, MOG_COL_TABLE};
use subtle::{Choice, ConditionallySelectable};

#[inline(always)]
pub(crate) fn ct_lt_u32(a: u32, b: u32) -> Choice {
    let sub = a.wrapping_sub(b);
    let na = !a;
    let borrow = ((na & b) | ((na | b) & sub)) >> 31;
    Choice::from(borrow as u8)
}

#[inline(always)]
pub(crate) fn ct_eq_u32(a: u32, b: u32) -> Choice {
    let x = a ^ b;
    let nz = (x | x.wrapping_neg()) >> 31;
    Choice::from((nz ^ 1) as u8)
}

#[inline(always)]
pub(crate) fn ct_lt_u64(a: u64, b: u64) -> Choice {
    let sub = a.wrapping_sub(b);
    let na = !a;
    let borrow = ((na & b) | ((na | b) & sub)) >> 63;
    Choice::from(borrow as u8)
}

#[inline(always)]
pub(crate) fn ct_lt_i32(a: i32, b: i32) -> Choice {
    ct_lt_u32((a as u32) ^ (1u32 << 31), (b as u32) ^ (1u32 << 31))
}

#[inline(always)]
pub(crate) fn ct_gt_i32(a: i32, b: i32) -> Choice {
    ct_lt_i32(b, a)
}

#[inline(always)]
pub(crate) fn ct_gt_i16(a: i16, b: i16) -> Choice {
    ct_lt_u32(
        ((b as u16) ^ 0x8000) as u32,
        ((a as u16) ^ 0x8000) as u32,
    )
}

#[inline(always)]
pub(crate) fn ct_eq_i16(a: i16, b: i16) -> Choice {
    ct_eq_u32((a as u16) as u32, (b as u16) as u32)
}

/// Packs 4 signed `i16` residuals into a single order-preserving `u64` for 1-op lexicographic compare.
#[inline(always)]
pub(crate) fn pack_e4(e: [i16; 4]) -> u64 {
    ((((e[0] as u16) ^ 0x8000) as u64) << 48)
        | ((((e[1] as u16) ^ 0x8000) as u64) << 32)
        | ((((e[2] as u16) ^ 0x8000) as u64) << 16)
        | (((e[3] as u16) ^ 0x8000) as u64)
}

/// Division-free centered reduction into `(-8*q, 8*q]` for `diff` in `(-15*q, 16*q)`.
#[inline(always)]
pub(crate) fn ct_mod_pm_16q_i32(diff: i32, q: i32) -> i32 {
    let half = q << 3;
    let period = q << 4;
    let too_low = ct_lt_i32(diff, 1 - half);
    let d1 = i32::conditional_select(&diff, &(diff + period), too_low);
    let too_high = ct_gt_i32(d1, half);
    i32::conditional_select(&d1, &(d1 - period), too_high)
}

/// Optimal 1D representative `c_i == r (mod 8)` in `{r, r + 8}` on `Z_{16*q}`.
#[inline(always)]
pub(crate) fn best_1d_mod8_u32(y_i: i32, r: i32, q: i32) -> (u32, i16, u8) {
    let c0 = r;
    let e0 = ct_mod_pm_16q_i32(y_i - q * c0, q);
    let d0 = (e0 as i64 * e0 as i64) as u32;

    let c1 = r + 8;
    let e1 = ct_mod_pm_16q_i32(y_i - q * c1, q);
    let d1 = (e1 as i64 * e1 as i64) as u32;

    let better = ct_lt_u32(d1, d0) | (ct_eq_u32(d1, d0) & ct_gt_i32(e1, e0));
    let d = u32::conditional_select(&d0, &d1, better);
    let e = i32::conditional_select(&e0, &e1, better) as i16;
    let c = i32::conditional_select(&c0, &c1, better) as u8;
    (d, e, c)
}

#[inline(always)]
fn ct_lex_gt_i16_prefix(cand: &[i16; 32], best: &[i16; 32], len: usize) -> Choice {
    let mut decided = Choice::from(0u8);
    let mut gt = Choice::from(0u8);
    let mut i = 0;
    while i < len {
        let is_gt = ct_gt_i16(cand[i], best[i]);
        let is_eq = ct_eq_i16(cand[i], best[i]);
        gt |= (!decided) & is_gt;
        decided |= !is_eq;
        i += 1;
    }
    gt
}

/// Precomputes 1D optimal `(d1d, e1d, c1d)` tables for all 24 coords x 8 residues.
#[inline(always)]
pub(crate) fn precompute_1d(y: &[i64; 24], q: u32) -> ([[u32; 8]; 24], [[i16; 8]; 24], [[u8; 8]; 24]) {
    let qi = q as i32;
    let mut d1d = [[0u32; 8]; 24];
    let mut e1d = [[0i16; 8]; 24];
    let mut c1d = [[0u8; 8]; 24];
    let mut i = 0;
    while i < 24 {
        let yi = y[i] as i32;
        let mut r = 0usize;
        while r < 8 {
            let (d, e, c) = best_1d_mod8_u32(yi, r as i32, qi);
            d1d[i][r] = d;
            e1d[i][r] = e;
            c1d[i][r] = c;
            r += 1;
        }
        i += 1;
    }
    (d1d, e1d, c1d)
}

/// O(1) branchless 4-single-flip column precomputation (100% bit-exact with 16-mask brute force).
///
/// For each `(col, p, sym, b0)`:
/// 1. Picks the optimal `h_i in {0, 1}` per coordinate (giving natural parity `hc_nat`).
/// 2. Evaluates the 4 single-coordinate flips `k in 0..4` (giving alternate parity `hc_nat ^ 1`),
///    using single-op `pack_e4` `u64` comparisons for exact lexicographic tie-breaking.
/// 3. Writes `(hc_nat, hc_nat ^ 1)` into `[0]` and `[1]` branchlessly.
pub(crate) fn precompute_columns(
    d1d: &[[u32; 8]; 24],
    e1d: &[[i16; 8]; 24],
    c1d: &[[u8; 8]; 24],
    m: usize,
) -> (
    [[[[[u32; 2]; 2]; 4]; 2]; 6],
    [[[[[[i16; 4]; 2]; 2]; 4]; 2]; 6],
    [[[[[[u8; 4]; 2]; 2]; 4]; 2]; 6],
) {
    // First, for each coordinate i in 0..24 and bit b in {0, 1}, precompute:
    //   best (db, eb, cb, hb) and alt (da, ea, ca) over h in {0, 1}.
    let mut db = [[0u32; 2]; 24];
    let mut eb = [[0i16; 2]; 24];
    let mut cb = [[0u8; 2]; 24];
    let mut hb = [[0u8; 2]; 24];
    let mut da = [[0u32; 2]; 24];
    let mut ea = [[0i16; 2]; 24];
    let mut ca = [[0u8; 2]; 24];

    let mut i = 0;
    while i < 24 {
        let mut b = 0usize;
        while b < 2 {
            let r0 = m + (b << 1);
            let r1 = r0 + 4;
            let d0 = d1d[i][r0];
            let d1 = d1d[i][r1];
            let e0 = e1d[i][r0];
            let e1 = e1d[i][r1];
            let c0 = c1d[i][r0];
            let c1 = c1d[i][r1];

            let pick1 = ct_lt_u32(d1, d0) | (ct_eq_u32(d1, d0) & ct_gt_i16(e1, e0));
            db[i][b] = u32::conditional_select(&d0, &d1, pick1);
            eb[i][b] = i16::conditional_select(&e0, &e1, pick1);
            cb[i][b] = u8::conditional_select(&c0, &c1, pick1);
            hb[i][b] = pick1.unwrap_u8();

            da[i][b] = u32::conditional_select(&d1, &d0, pick1);
            ea[i][b] = i16::conditional_select(&e1, &e0, pick1);
            ca[i][b] = u8::conditional_select(&c1, &c0, pick1);
            b += 1;
        }
        i += 1;
    }

    let mut col_d = [[[[[0u32; 2]; 2]; 4]; 2]; 6];
    let mut col_e = [[[[[[0i16; 4]; 2]; 2]; 4]; 2]; 6];
    let mut col_c = [[[[[[0u8; 4]; 2]; 2]; 4]; 2]; 6];

    let mut col = 0;
    while col < 6 {
        let base = col * 4;
        let mut p = 0usize;
        while p < 2 {
            let mut sym = 0usize;
            while sym < 4 {
                let mut b0 = 0usize;
                while b0 < 2 {
                    let bits = MOG_COL_TABLE[(p << 3) | (sym << 1) | b0];
                    let b_0 = bits[0] as usize;
                    let b_1 = bits[1] as usize;
                    let b_2 = bits[2] as usize;
                    let b_3 = bits[3] as usize;

                    let d_nat = db[base][b_0]
                        + db[base + 1][b_1]
                        + db[base + 2][b_2]
                        + db[base + 3][b_3];
                    let e_nat = [
                        eb[base][b_0],
                        eb[base + 1][b_1],
                        eb[base + 2][b_2],
                        eb[base + 3][b_3],
                    ];
                    let c_nat = [
                        cb[base][b_0],
                        cb[base + 1][b_1],
                        cb[base + 2][b_2],
                        cb[base + 3][b_3],
                    ];
                    let hc_nat = hb[base][b_0] ^ hb[base + 1][b_1] ^ hb[base + 2][b_2] ^ hb[base + 3][b_3];

                    // Flip k = 0
                    let mut d_alt = d_nat - db[base][b_0] + da[base][b_0];
                    let mut e_alt = [ea[base][b_0], e_nat[1], e_nat[2], e_nat[3]];
                    let mut c_alt = [ca[base][b_0], c_nat[1], c_nat[2], c_nat[3]];
                    let mut pk_alt = pack_e4(e_alt);

                    // Flip k = 1
                    {
                        let cd = d_nat - db[base + 1][b_1] + da[base + 1][b_1];
                        let ce = [e_nat[0], ea[base + 1][b_1], e_nat[2], e_nat[3]];
                        let cc = [c_nat[0], ca[base + 1][b_1], c_nat[2], c_nat[3]];
                        let pk = pack_e4(ce);
                        let better = ct_lt_u32(cd, d_alt) | (ct_eq_u32(cd, d_alt) & ct_lt_u64(pk_alt, pk));
                        d_alt.conditional_assign(&cd, better);
                        pk_alt.conditional_assign(&pk, better);
                        let mut k = 0;
                        while k < 4 {
                            e_alt[k].conditional_assign(&ce[k], better);
                            c_alt[k].conditional_assign(&cc[k], better);
                            k += 1;
                        }
                    }

                    // Flip k = 2
                    {
                        let cd = d_nat - db[base + 2][b_2] + da[base + 2][b_2];
                        let ce = [e_nat[0], e_nat[1], ea[base + 2][b_2], e_nat[3]];
                        let cc = [c_nat[0], c_nat[1], ca[base + 2][b_2], c_nat[3]];
                        let pk = pack_e4(ce);
                        let better = ct_lt_u32(cd, d_alt) | (ct_eq_u32(cd, d_alt) & ct_lt_u64(pk_alt, pk));
                        d_alt.conditional_assign(&cd, better);
                        pk_alt.conditional_assign(&pk, better);
                        let mut k = 0;
                        while k < 4 {
                            e_alt[k].conditional_assign(&ce[k], better);
                            c_alt[k].conditional_assign(&cc[k], better);
                            k += 1;
                        }
                    }

                    // Flip k = 3
                    {
                        let cd = d_nat - db[base + 3][b_3] + da[base + 3][b_3];
                        let ce = [e_nat[0], e_nat[1], e_nat[2], ea[base + 3][b_3]];
                        let cc = [c_nat[0], c_nat[1], c_nat[2], ca[base + 3][b_3]];
                        let pk = pack_e4(ce);
                        let better = ct_lt_u32(cd, d_alt) | (ct_eq_u32(cd, d_alt) & ct_lt_u64(pk_alt, pk));
                        d_alt.conditional_assign(&cd, better);
                        let mut k = 0;
                        while k < 4 {
                            e_alt[k].conditional_assign(&ce[k], better);
                            c_alt[k].conditional_assign(&cc[k], better);
                            k += 1;
                        }
                    }

                    // Branchless placement into hc=0 and hc=1 slots
                    let swap = Choice::from(hc_nat);
                    col_d[col][p][sym][b0][0] = u32::conditional_select(&d_nat, &d_alt, swap);
                    col_d[col][p][sym][b0][1] = u32::conditional_select(&d_alt, &d_nat, swap);
                    let mut k = 0;
                    while k < 4 {
                        col_e[col][p][sym][b0][0][k] = i16::conditional_select(&e_nat[k], &e_alt[k], swap);
                        col_e[col][p][sym][b0][1][k] = i16::conditional_select(&e_alt[k], &e_nat[k], swap);
                        col_c[col][p][sym][b0][0][k] = u8::conditional_select(&c_nat[k], &c_alt[k], swap);
                        col_c[col][p][sym][b0][1][k] = u8::conditional_select(&c_alt[k], &c_nat[k], swap);
                        k += 1;
                    }

                    b0 += 1;
                }
                sym += 1;
            }
            p += 1;
        }
        col += 1;
    }

    (col_d, col_e, col_c)
}

/// Portable CT1 `i16`/`u32` Vardy-Be'ery MLD decoder for `q * L_24` on `Z_{16*q}^{24}`.
pub fn decode_l24_u32_scalar(y: &[i64; 24], q: u32) -> DecodeResult {
    let (d1d, e1d, c1d) = precompute_1d(y, q);

    let mut best_dist = u32::MAX;
    let mut best_e = [i16::MIN; 32];
    let mut best_c = [0u8; 32];

    let mut m = 0usize;
    while m < 2 {
        let (col_d, col_e, col_c) = precompute_columns(&d1d, &e1d, &c1d, m);

        let mut p = 0usize;
        while p < 2 {
            let target_state = (p << 1) | m;
            let mut w_idx = 0usize;
            while w_idx < 64 {
                let w = HEXACODE[w_idx];

                let mut st_d = [u32::MAX; 4];
                let mut st_e = [[0i16; 32]; 4];
                let mut st_c = [[0u8; 32]; 4];

                let sym0 = w[0] as usize;
                let mut b0 = 0usize;
                while b0 < 2 {
                    let mut hc = 0usize;
                    while hc < 2 {
                        let s = (b0 << 1) | hc;
                        st_d[s] = col_d[0][p][sym0][b0][hc];
                        st_e[s][0..4].copy_from_slice(&col_e[0][p][sym0][b0][hc]);
                        st_c[s][0..4].copy_from_slice(&col_c[0][p][sym0][b0][hc]);
                        hc += 1;
                    }
                    b0 += 1;
                }

                let mut col = 1usize;
                while col < 6 {
                    let base = col * 4;
                    let prefix_len = base + 4;
                    let sym = w[col] as usize;

                    let mut nxt_d = [u32::MAX; 4];
                    let mut nxt_e = [[0i16; 32]; 4];
                    let mut nxt_c = [[0u8; 32]; 4];

                    let mut prev_s = 0usize;
                    while prev_s < 4 {
                        let pd = st_d[prev_s];
                        let mut b0 = 0usize;
                        while b0 < 2 {
                            let mut hc = 0usize;
                            while hc < 2 {
                                let ns = prev_s ^ ((b0 << 1) | hc);
                                let cand_d = pd + col_d[col][p][sym][b0][hc];

                                let mut cand_e = st_e[prev_s];
                                let mut cand_c = st_c[prev_s];
                                cand_e[base..base + 4].copy_from_slice(&col_e[col][p][sym][b0][hc]);
                                cand_c[base..base + 4].copy_from_slice(&col_c[col][p][sym][b0][hc]);

                                let cur_d = nxt_d[ns];
                                let better = ct_lt_u32(cand_d, cur_d)
                                    | (ct_eq_u32(cand_d, cur_d)
                                        & ct_lex_gt_i16_prefix(&cand_e, &nxt_e[ns], prefix_len));

                                nxt_d[ns].conditional_assign(&cand_d, better);
                                let mut k = 0;
                                while k < prefix_len {
                                    nxt_e[ns][k].conditional_assign(&cand_e[k], better);
                                    nxt_c[ns][k].conditional_assign(&cand_c[k], better);
                                    k += 1;
                                }
                                hc += 1;
                            }
                            b0 += 1;
                        }
                        prev_s += 1;
                    }
                    st_d = nxt_d;
                    st_e = nxt_e;
                    st_c = nxt_c;
                    col += 1;
                }

                let cand_d = st_d[target_state];
                let better = ct_lt_u32(cand_d, best_dist)
                    | (ct_eq_u32(cand_d, best_dist)
                        & ct_lex_gt_i16_prefix(&st_e[target_state], &best_e, 24));
                best_dist.conditional_assign(&cand_d, better);
                let mut k = 0;
                while k < 24 {
                    best_e[k].conditional_assign(&st_e[target_state][k], better);
                    best_c[k].conditional_assign(&st_c[target_state][k], better);
                    k += 1;
                }
                w_idx += 1;
            }
            p += 1;
        }
        m += 1;
    }

    let mut out_c = [0i64; 24];
    let mut out_e = [0i64; 24];
    let mut i = 0;
    while i < 24 {
        out_c[i] = best_c[i] as i64;
        out_e[i] = best_e[i] as i64;
        i += 1;
    }

    DecodeResult {
        lattice_point: out_c,
        residual: out_e,
        dist_sq: best_dist as i64,
    }
}

/// Transposed Hexacode symbol indices `HEX_COL_I32[col][w_idx] in 0..4` for SIMD permute.
pub(crate) const HEX_COL_I32: [[i32; 64]; 6] = [
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3],
    [0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3],
    [0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3],
    [0, 1, 2, 3, 1, 0, 3, 2, 2, 3, 0, 1, 3, 2, 1, 0, 1, 0, 3, 2, 0, 1, 2, 3, 3, 2, 1, 0, 2, 3, 0, 1, 2, 3, 0, 1, 3, 2, 1, 0, 0, 1, 2, 3, 1, 0, 3, 2, 3, 2, 1, 0, 2, 3, 0, 1, 1, 0, 3, 2, 0, 1, 2, 3],
    [0, 1, 2, 3, 3, 2, 1, 0, 1, 0, 3, 2, 2, 3, 0, 1, 2, 3, 0, 1, 1, 0, 3, 2, 3, 2, 1, 0, 0, 1, 2, 3, 3, 2, 1, 0, 0, 1, 2, 3, 2, 3, 0, 1, 1, 0, 3, 2, 1, 0, 3, 2, 2, 3, 0, 1, 0, 1, 2, 3, 3, 2, 1, 0],
    [0, 1, 2, 3, 2, 3, 0, 1, 3, 2, 1, 0, 1, 0, 3, 2, 3, 2, 1, 0, 1, 0, 3, 2, 0, 1, 2, 3, 2, 3, 0, 1, 1, 0, 3, 2, 3, 2, 1, 0, 2, 3, 0, 1, 0, 1, 2, 3, 2, 3, 0, 1, 0, 1, 2, 3, 1, 0, 3, 2, 3, 2, 1, 0],
];
