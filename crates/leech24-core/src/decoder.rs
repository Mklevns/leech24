//! CT1 Branchless Vardy-Be'ery MLD (4-State MOG Trellis) Decoder for `q * L_24`.
//!
//! - Exact `i64` accumulators (Theorem T8: overflow-free for all `q <= 65535`).
//! - Design goal: avoid secret-dependent branches, secret-indexed LUTs and division.
//! - Toroidal centered-residual lexicographic tie-breaking:
//!   breaks squared-distance ties by lexicographically maximizing
//!   `e(c) = (Y - q * c) mod_pm (16 * q) in (-8*q, 8*q]^24`,
//!   which preserves exact toroidal translation equivariance even when wrapping past `16*q`.

use subtle::ConditionallySelectable;

use crate::ct::{
    ct_assign_arr, ct_assign_prefix, ct_eq_i64, ct_gt_i64, ct_lex_gt, ct_lex_gt_prefix, ct_lt_i64,
    ct_mod_pm_16q,
};
use crate::hexacode::{HEXACODE, MOG_COL_TABLE};

/// Result of exact CVP decoding on the `16*q` torus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodeResult {
    /// Decoded integer lattice coordinates `c in L_24` (each coordinate in `0..16`).
    pub lattice_point: [i64; 24],
    /// Centered signed toroidal residual `e_i = (Y_i - q * c_i) mod_pm (16*q)` in `(-8*q, 8*q]`.
    pub residual: [i64; 24],
    /// Exact squared Euclidean distance `sum(e_i^2)` in `i64`.
    pub dist_sq: i64,
}

/// Finds the optimal 1D representative `c_i == r (mod 8)` in `{r, r + 8}` on the `16*q` torus.
///
/// Minimizes `e^2` and breaks exact midpoint ties (`|e_0| == |e_1| == 4*q`) by maximizing `e`
/// (equivalent to round-half-down on `c_i`).
#[inline(always)]
fn best_1d_mod8_16q(y_i: i64, r: i64, q: i64) -> (i64, i64, i64) {
    let c0 = r;
    let e0 = ct_mod_pm_16q(y_i - q * c0, q);
    let d0 = e0 * e0;

    let c1 = r + 8;
    let e1 = ct_mod_pm_16q(y_i - q * c1, q);
    let d1 = e1 * e1;

    let better = ct_lt_i64(d1, d0) | (ct_eq_i64(d1, d0) & ct_gt_i64(e1, e0));
    let d = i64::conditional_select(&d0, &d1, better);
    let e = i64::conditional_select(&e0, &e1, better);
    let c = i64::conditional_select(&c0, &c1, better);
    (d, e, c)
}

/// Exact CT1 branchless Vardy-Be'ery MLD decoder for `q * L_24` on `Z_{16*q}^{24}`.
///
/// # Preconditions
/// - `1 <= q <= 65535` (guarantees zero `i64` overflow by Pillar 1 Theorem T8).
/// - Each `y[i]` is canonical in `[0, 16 * q)`.
pub fn decode_l24_torus_16q(y: &[i64; 24], q: i64) -> DecodeResult {
    const INF: i64 = 1i64 << 62;

    // 1. Precompute optimal 1D metrics for all 24 coordinates and all 8 residue classes r = m + 2*b + 4*h.
    let mut d1d = [[0i64; 8]; 24];
    let mut e1d = [[0i64; 8]; 24];
    let mut c1d = [[0i64; 8]; 24];

    let mut i = 0;
    while i < 24 {
        let mut r = 0usize;
        while r < 8 {
            let (d, e, c) = best_1d_mod8_16q(y[i], r as i64, q);
            d1d[i][r] = d;
            e1d[i][r] = e;
            c1d[i][r] = c;
            r += 1;
        }
        i += 1;
    }

    let mut best_dist = INF;
    let mut best_e = [i64::MIN; 24];
    let mut best_c = [0i64; 24];

    // 2. Sweep both half-lattices m in {0 (even), 1 (odd)} in a fixed schedule.
    let mut m = 0usize;
    while m < 2 {
        // Precompute exact optimal 4-coordinate column metrics for each:
        //   col in 0..6, p in 0..2, sym in 0..4, b0 in 0..2, hc in 0..2
        // Indexed by public loop variables only.
        let mut col_d = [[[[[INF; 2]; 2]; 4]; 2]; 6];
        let mut col_e = [[[[[[i64::MIN; 4]; 2]; 2]; 4]; 2]; 6];
        let mut col_c = [[[[[[0i64; 4]; 2]; 2]; 4]; 2]; 6];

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
                        // Evaluate all 16 h-parity combinations within the 4-element column
                        // so both hc=0 and hc=1 achieve exact CVP + exact lexicographic tie-breaking.
                        let mut h_mask = 0usize;
                        while h_mask < 16 {
                            let h0 = (h_mask >> 0) & 1;
                            let h1 = (h_mask >> 1) & 1;
                            let h2 = (h_mask >> 2) & 1;
                            let h3 = (h_mask >> 3) & 1;
                            let hc = h0 ^ h1 ^ h2 ^ h3;

                            let r0 = m + ((bits[0] as usize) << 1) + (h0 << 2);
                            let r1 = m + ((bits[1] as usize) << 1) + (h1 << 2);
                            let r2 = m + ((bits[2] as usize) << 1) + (h2 << 2);
                            let r3 = m + ((bits[3] as usize) << 1) + (h3 << 2);

                            let dist = d1d[base][r0]
                                + d1d[base + 1][r1]
                                + d1d[base + 2][r2]
                                + d1d[base + 3][r3];
                            let ev = [
                                e1d[base][r0],
                                e1d[base + 1][r1],
                                e1d[base + 2][r2],
                                e1d[base + 3][r3],
                            ];
                            let cv = [
                                c1d[base][r0],
                                c1d[base + 1][r1],
                                c1d[base + 2][r2],
                                c1d[base + 3][r3],
                            ];

                            let cur_d = col_d[col][p][sym][b0][hc];
                            let better = ct_lt_i64(dist, cur_d)
                                | (ct_eq_i64(dist, cur_d)
                                    & ct_lex_gt(&ev, &col_e[col][p][sym][b0][hc]));

                            col_d[col][p][sym][b0][hc].conditional_assign(&dist, better);
                            ct_assign_arr(&mut col_e[col][p][sym][b0][hc], &ev, better);
                            ct_assign_arr(&mut col_c[col][p][sym][b0][hc], &cv, better);

                            h_mask += 1;
                        }
                        b0 += 1;
                    }
                    sym += 1;
                }
                p += 1;
            }
            col += 1;
        }

        // 3. Sweep all column parities p in {0, 1} and all 64 Hexacodewords via 4-state trellis.
        // State index s = (b0_parity << 1) | h_parity in 0..4.
        let mut p = 0usize;
        while p < 2 {
            let target_state = (p << 1) | m;
            let mut w_idx = 0usize;
            while w_idx < 64 {
                let w = HEXACODE[w_idx];

                let mut st_d = [INF; 4];
                let mut st_e = [[i64::MIN; 24]; 4];
                let mut st_c = [[0i64; 24]; 4];

                // Column 0 initialization
                let sym0 = w[0] as usize;
                let mut b0 = 0usize;
                while b0 < 2 {
                    let mut hc = 0usize;
                    while hc < 2 {
                        let s = (b0 << 1) | hc;
                        st_d[s] = col_d[0][p][sym0][b0][hc];
                        let ev = col_e[0][p][sym0][b0][hc];
                        let cv = col_c[0][p][sym0][b0][hc];
                        st_e[s][0] = ev[0];
                        st_e[s][1] = ev[1];
                        st_e[s][2] = ev[2];
                        st_e[s][3] = ev[3];
                        st_c[s][0] = cv[0];
                        st_c[s][1] = cv[1];
                        st_c[s][2] = cv[2];
                        st_c[s][3] = cv[3];
                        hc += 1;
                    }
                    b0 += 1;
                }

                // Columns 1..5 trellis transitions
                let mut col = 1usize;
                while col < 6 {
                    let base = col * 4;
                    let prefix_len = base + 4;
                    let sym = w[col] as usize;

                    let mut nxt_d = [INF; 4];
                    let mut nxt_e = [[i64::MIN; 24]; 4];
                    let mut nxt_c = [[0i64; 24]; 4];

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
                                let ev = col_e[col][p][sym][b0][hc];
                                let cv = col_c[col][p][sym][b0][hc];
                                cand_e[base] = ev[0];
                                cand_e[base + 1] = ev[1];
                                cand_e[base + 2] = ev[2];
                                cand_e[base + 3] = ev[3];
                                cand_c[base] = cv[0];
                                cand_c[base + 1] = cv[1];
                                cand_c[base + 2] = cv[2];
                                cand_c[base + 3] = cv[3];

                                let cur_d = nxt_d[ns];
                                let better = ct_lt_i64(cand_d, cur_d)
                                    | (ct_eq_i64(cand_d, cur_d)
                                        & ct_lex_gt_prefix(&cand_e, &nxt_e[ns], prefix_len));

                                nxt_d[ns].conditional_assign(&cand_d, better);
                                ct_assign_prefix(&mut nxt_e[ns], &cand_e, prefix_len, better);
                                ct_assign_prefix(&mut nxt_c[ns], &cand_c, prefix_len, better);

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

                // Branchless global minimum update at target parity state (p, m)
                let cand_d = st_d[target_state];
                let better = ct_lt_i64(cand_d, best_dist)
                    | (ct_eq_i64(cand_d, best_dist)
                        & ct_lex_gt(&st_e[target_state], &best_e));

                best_dist.conditional_assign(&cand_d, better);
                ct_assign_arr(&mut best_e, &st_e[target_state], better);
                ct_assign_arr(&mut best_c, &st_c[target_state], better);

                w_idx += 1;
            }
            p += 1;
        }
        m += 1;
    }

    DecodeResult {
        lattice_point: best_c,
        residual: best_e,
        dist_sq: best_dist,
    }
}
