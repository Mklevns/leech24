//! Optimized AVX2 `u32x8` Leech lattice decoder (`x86_64`) — v3b.
//!
//! Combines:
//! - O(1) branchless 4-single-flip `precompute_columns` (in `scalar_u32.rs`).
//! - 8-wide parallel hexacodeword sweep (`u32x8`) with 12-bit packed backpointers + tie tracking.
//! - Exact intra-word tie resolution (`resolve_single_word_exact_avx2`) for 100% bit-exactness
//!   on deep holes and Voronoi facets.

use core::arch::x86_64::*;
use leech24_core::{DecodeResult, HEXACODE};

use crate::scalar_u32::{ct_eq_u32, ct_lt_u32, precompute_1d, precompute_columns, HEX_COL_I32};

#[target_feature(enable = "avx2")]
#[inline]
unsafe fn avx2_lex_gt_24(cand: &[i16; 32], best: &[i16; 32]) -> u8 {
    let c_lo = _mm256_loadu_si256(cand.as_ptr() as *const __m256i);
    let b_lo = _mm256_loadu_si256(best.as_ptr() as *const __m256i);
    let c_hi = _mm256_loadu_si256(cand.as_ptr().add(16) as *const __m256i);
    let b_hi = _mm256_loadu_si256(best.as_ptr().add(16) as *const __m256i);

    let m_gt_lo = (_mm256_movemask_epi8(_mm256_cmpgt_epi16(c_lo, b_lo)) as u32).reverse_bits();
    let m_lt_lo = (_mm256_movemask_epi8(_mm256_cmpgt_epi16(b_lo, c_lo)) as u32).reverse_bits();
    let m_gt_hi = (_mm256_movemask_epi8(_mm256_cmpgt_epi16(c_hi, b_hi)) as u32).reverse_bits();
    let m_lt_hi = (_mm256_movemask_epi8(_mm256_cmpgt_epi16(b_hi, c_hi)) as u32).reverse_bits();

    let gt64 = ((m_gt_lo as u64) << 32) | (m_gt_hi as u64);
    let lt64 = ((m_lt_lo as u64) << 32) | (m_lt_hi as u64);

    let sub = lt64.wrapping_sub(gt64);
    let nlt = !lt64;
    (((nlt & gt64) | ((nlt | gt64) & sub)) >> 63) as u8
}

#[target_feature(enable = "avx2")]
#[inline]
unsafe fn avx2_select_state(
    dst_e: &mut [i16; 32],
    src_e: &[i16; 32],
    dst_c: &mut [u8; 32],
    src_c: &[u8; 32],
    take_cand: u8,
) {
    let mask = _mm256_set1_epi8((take_cand as i8).wrapping_neg());

    let de_lo = _mm256_loadu_si256(dst_e.as_ptr() as *const __m256i);
    let se_lo = _mm256_loadu_si256(src_e.as_ptr() as *const __m256i);
    let de_hi = _mm256_loadu_si256(dst_e.as_ptr().add(16) as *const __m256i);
    let se_hi = _mm256_loadu_si256(src_e.as_ptr().add(16) as *const __m256i);

    _mm256_storeu_si256(dst_e.as_mut_ptr() as *mut __m256i, _mm256_blendv_epi8(de_lo, se_lo, mask));
    _mm256_storeu_si256(
        dst_e.as_mut_ptr().add(16) as *mut __m256i,
        _mm256_blendv_epi8(de_hi, se_hi, mask),
    );

    let dc = _mm256_loadu_si256(dst_c.as_ptr() as *const __m256i);
    let sc = _mm256_loadu_si256(src_c.as_ptr() as *const __m256i);
    _mm256_storeu_si256(dst_c.as_mut_ptr() as *mut __m256i, _mm256_blendv_epi8(dc, sc, mask));
}

#[inline(always)]
fn ct_select_u32(a: u32, b: u32, take_b: u8) -> u32 {
    let mask = (take_b as u32).wrapping_neg();
    (a & !mask) | (b & mask)
}

#[target_feature(enable = "avx2")]
unsafe fn resolve_single_word_exact_avx2(
    col_d: &[[[[[u32; 2]; 2]; 4]; 2]; 6],
    col_e: &[[[[[[i16; 4]; 2]; 2]; 4]; 2]; 6],
    col_c: &[[[[[[u8; 4]; 2]; 2]; 4]; 2]; 6],
    p: usize,
    m: usize,
    w_idx: usize,
) -> (u32, [i16; 32], [u8; 32]) {
    let w = HEXACODE[w_idx];
    let target_state = (p << 1) | m;

    let mut st_d = [u32::MAX; 4];
    let mut st_e = [[0i16; 32]; 4];
    let mut st_c = [[0u8; 32]; 4];

    let sym0 = w[0] as usize;
    for b0 in 0..2 {
        for hc in 0..2 {
            let s = (b0 << 1) | hc;
            st_d[s] = col_d[0][p][sym0][b0][hc];
            st_e[s][0..4].copy_from_slice(&col_e[0][p][sym0][b0][hc]);
            st_c[s][0..4].copy_from_slice(&col_c[0][p][sym0][b0][hc]);
        }
    }

    for col in 1..6 {
        let base = col * 4;
        let sym = w[col] as usize;
        let mut nxt_d = [u32::MAX; 4];
        let mut nxt_e = [[0i16; 32]; 4];
        let mut nxt_c = [[0u8; 32]; 4];

        for prev_s in 0..4 {
            let pd = st_d[prev_s];
            for b0 in 0..2 {
                for hc in 0..2 {
                    let ns = prev_s ^ ((b0 << 1) | hc);
                    let cand_d = pd + col_d[col][p][sym][b0][hc];

                    let mut cand_e = st_e[prev_s];
                    let mut cand_c = st_c[prev_s];
                    cand_e[base..base + 4].copy_from_slice(&col_e[col][p][sym][b0][hc]);
                    cand_c[base..base + 4].copy_from_slice(&col_c[col][p][sym][b0][hc]);

                    let cur_d = nxt_d[ns];
                    let lt = ct_lt_u32(cand_d, cur_d).unwrap_u8();
                    let eq = ct_eq_u32(cand_d, cur_d).unwrap_u8();
                    let lex = avx2_lex_gt_24(&cand_e, &nxt_e[ns]);
                    let better = lt | (eq & lex);

                    nxt_d[ns] = ct_select_u32(cur_d, cand_d, better);
                    avx2_select_state(&mut nxt_e[ns], &cand_e, &mut nxt_c[ns], &cand_c, better);
                }
            }
        }
        st_d = nxt_d;
        st_e = nxt_e;
        st_c = nxt_c;
    }

    (st_d[target_state], st_e[target_state], st_c[target_state])
}

/// Bit-exact AVX2 `u32x8` Vardy-Be'ery MLD decoder.
///
/// # Safety
/// Caller must ensure the CPU supports `avx2`.
#[target_feature(enable = "avx2")]
pub unsafe fn decode_l24_u32_avx2(y: &[i64; 24], q: u32) -> DecodeResult {
    let (d1d, e1d, c1d) = precompute_1d(y, q);

    let mut best_dist = u32::MAX;
    let mut best_e = [0i16; 32];
    let mut best_c = [0u8; 32];
    for k in 0..24 {
        best_e[k] = i16::MIN;
    }

    let zero = _mm256_setzero_si256();
    let ones = _mm256_set1_epi32(1);

    for m in 0..2usize {
        let (col_d, col_e, col_c) = precompute_columns(&d1d, &e1d, &c1d, m);

        for p in 0..2usize {
            let target_state = (p << 1) | m;

            let mut tbl = [[zero; 4]; 6];
            for col in 0..6 {
                for t in 0..4 {
                    let b0 = t >> 1;
                    let hc = t & 1;
                    tbl[col][t] = _mm256_setr_epi32(
                        col_d[col][p][0][b0][hc] as i32,
                        col_d[col][p][1][b0][hc] as i32,
                        col_d[col][p][2][b0][hc] as i32,
                        col_d[col][p][3][b0][hc] as i32,
                        0,
                        0,
                        0,
                        0,
                    );
                }
            }

            let mut d_out = [0u32; 64];
            let mut bp_out = [0u32; 64];
            let mut tie_out = [0u32; 64];
            let mut chunk_min = _mm256_set1_epi32(-1i32);

            for chunk in 0..8usize {
                let w_base = chunk * 8;

                let idx0 = _mm256_loadu_si256(HEX_COL_I32[0].as_ptr().add(w_base) as *const __m256i);
                let mut st_d = [
                    _mm256_permutevar8x32_epi32(tbl[0][0], idx0),
                    _mm256_permutevar8x32_epi32(tbl[0][1], idx0),
                    _mm256_permutevar8x32_epi32(tbl[0][2], idx0),
                    _mm256_permutevar8x32_epi32(tbl[0][3], idx0),
                ];
                let mut st_bp = [
                    _mm256_set1_epi32(0),
                    _mm256_set1_epi32(1),
                    _mm256_set1_epi32(2),
                    _mm256_set1_epi32(3),
                ];
                let mut st_tie = [zero; 4];

                for col in 1..6usize {
                    let shift = (col * 2) as i32;
                    let idx = _mm256_loadu_si256(HEX_COL_I32[col].as_ptr().add(w_base) as *const __m256i);
                    let cd = [
                        _mm256_permutevar8x32_epi32(tbl[col][0], idx),
                        _mm256_permutevar8x32_epi32(tbl[col][1], idx),
                        _mm256_permutevar8x32_epi32(tbl[col][2], idx),
                        _mm256_permutevar8x32_epi32(tbl[col][3], idx),
                    ];

                    let mut nxt_d = [zero; 4];
                    let mut nxt_bp = [zero; 4];
                    let mut nxt_tie = [zero; 4];

                    for ns in 0..4usize {
                        let mut cur_d = _mm256_add_epi32(st_d[ns], cd[0]);
                        let mut cur_bp = st_bp[ns];
                        let mut cur_tie = st_tie[ns];

                        for t in 1..4usize {
                            let prev_s = ns ^ t;
                            let cand_d = _mm256_add_epi32(st_d[prev_s], cd[t]);
                            let cand_bp = _mm256_or_si256(st_bp[prev_s], _mm256_set1_epi32((t as i32) << shift));
                            let cand_tie = st_tie[prev_s];

                            let min_d = _mm256_min_epu32(cand_d, cur_d);
                            let eq_both = _mm256_cmpeq_epi32(cand_d, cur_d);
                            let take_cand = _mm256_andnot_si256(eq_both, _mm256_cmpeq_epi32(min_d, cand_d));

                            cur_d = min_d;
                            cur_bp = _mm256_blendv_epi8(cur_bp, cand_bp, take_cand);
                            let merged_tie = _mm256_blendv_epi8(cur_tie, cand_tie, take_cand);
                            cur_tie = _mm256_or_si256(merged_tie, _mm256_and_si256(eq_both, ones));
                        }

                        nxt_d[ns] = cur_d;
                        nxt_bp[ns] = cur_bp;
                        nxt_tie[ns] = cur_tie;
                    }

                    st_d = nxt_d;
                    st_bp = nxt_bp;
                    st_tie = nxt_tie;
                }

                let fd = st_d[target_state];
                chunk_min = _mm256_min_epu32(chunk_min, fd);
                _mm256_storeu_si256(d_out.as_mut_ptr().add(w_base) as *mut __m256i, fd);
                _mm256_storeu_si256(bp_out.as_mut_ptr().add(w_base) as *mut __m256i, st_bp[target_state]);
                _mm256_storeu_si256(tie_out.as_mut_ptr().add(w_base) as *mut __m256i, st_tie[target_state]);
            }

            let mut lanes = [0u32; 8];
            _mm256_storeu_si256(lanes.as_mut_ptr() as *mut __m256i, chunk_min);
            let mut mp_min = u32::MAX;
            for &v in &lanes {
                mp_min = ct_select_u32(mp_min, v, ct_lt_u32(v, mp_min).unwrap_u8());
            }

            if mp_min <= best_dist {
                for w_idx in 0..64usize {
                    let cand_d = d_out[w_idx];
                    if cand_d <= best_dist {
                        let (eff_d, cand_e, cand_c) = if tie_out[w_idx] != 0 {
                            resolve_single_word_exact_avx2(&col_d, &col_e, &col_c, p, m, w_idx)
                        } else {
                            let w = HEXACODE[w_idx];
                            let bp = bp_out[w_idx];
                            let mut ce = [0i16; 32];
                            let mut cc = [0u8; 32];
                            for col in 0..6usize {
                                let t = ((bp >> (col * 2)) & 3) as usize;
                                let b0 = t >> 1;
                                let hc = t & 1;
                                let sym = w[col] as usize;
                                let base = col * 4;
                                ce[base..base + 4].copy_from_slice(&col_e[col][p][sym][b0][hc]);
                                cc[base..base + 4].copy_from_slice(&col_c[col][p][sym][b0][hc]);
                            }
                            (cand_d, ce, cc)
                        };

                        let lt = ct_lt_u32(eff_d, best_dist).unwrap_u8();
                        let eq = ct_eq_u32(eff_d, best_dist).unwrap_u8();
                        let lex = avx2_lex_gt_24(&cand_e, &best_e);
                        let better = lt | (eq & lex);

                        best_dist = ct_select_u32(best_dist, eff_d, better);
                        avx2_select_state(&mut best_e, &cand_e, &mut best_c, &cand_c, better);
                    }
                }
            }
        }
    }

    let mut out_c = [0i64; 24];
    let mut out_e = [0i64; 24];
    for i in 0..24 {
        out_c[i] = best_c[i] as i64;
        out_e[i] = best_e[i] as i64;
    }

    DecodeResult {
        lattice_point: out_c,
        residual: out_e,
        dist_sq: best_dist as i64,
    }
}
