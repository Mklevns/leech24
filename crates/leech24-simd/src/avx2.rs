//! AVX2 `u32x8` Leech lattice decoder (`x86_64`).
//!
//! Combines:
//! - O(1) branchless 4-single-flip `precompute_columns` (in `scalar_u32.rs`).
//! - 8-wide parallel hexacodeword sweep (`u32x8`) with 12-bit packed backpointers.
//! - Exact in-lane lexicographic tie-breaking: within one column the four candidate
//!   residual 4-vectors (one per `(b0, hc)`) are pairwise distinct, so each is given a
//!   rank `0..4` in lexicographic order. A path's 12-bit key (column 0 most significant)
//!   then orders equal-distance paths of the same hexacodeword exactly as the reference
//!   prefix comparison does, so no scalar tie-resolution pass is needed.
//!
//! The control flow and memory addresses depend only on public loop indices: there is
//! no pruning on path metrics, no data-dependent fallback and no table lookup indexed by
//! a decoded backpointer.

use core::arch::x86_64::*;
use leech24_core::{DecodeResult, HEXACODE};

use crate::scalar_u32::{
    ct_eq_u32, ct_lt_u32, ct_lt_u64, pack_e4, precompute_1d, precompute_columns, HEX_COL_I32,
};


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

    for m in 0..2usize {
        let (col_d, col_e, col_c) = precompute_columns(&d1d, &e1d, &c1d, m);

        for p in 0..2usize {
            let target_state = (p << 1) | m;

            // Column metric and lexicographic-rank tables, one lane per hexacode symbol.
            let mut tbl = [[zero; 4]; 6];
            let mut rank_tbl = [[zero; 4]; 6];
            for col in 0..6 {
                let mut rank = [[0i32; 4]; 4]; // [t][sym]
                for sym in 0..4 {
                    let mut pk = [0u64; 4];
                    for t in 0..4 {
                        pk[t] = pack_e4(col_e[col][p][sym][t >> 1][t & 1]);
                    }
                    for t in 0..4 {
                        let mut r = 0i32;
                        for u in 0..4 {
                            r += ct_lt_u64(pk[u], pk[t]).unwrap_u8() as i32;
                        }
                        rank[t][sym] = r;
                    }
                }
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
                    rank_tbl[col][t] =
                        _mm256_setr_epi32(rank[t][0], rank[t][1], rank[t][2], rank[t][3], 0, 0, 0, 0);
                }
            }

            let mut d_out = [0u32; 64];
            let mut bp_out = [0u32; 64];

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
                let mut st_key = [
                    _mm256_permutevar8x32_epi32(rank_tbl[0][0], idx0),
                    _mm256_permutevar8x32_epi32(rank_tbl[0][1], idx0),
                    _mm256_permutevar8x32_epi32(rank_tbl[0][2], idx0),
                    _mm256_permutevar8x32_epi32(rank_tbl[0][3], idx0),
                ];

                for col in 1..6usize {
                    let shift = (col * 2) as i32;
                    let idx = _mm256_loadu_si256(HEX_COL_I32[col].as_ptr().add(w_base) as *const __m256i);
                    let cd = [
                        _mm256_permutevar8x32_epi32(tbl[col][0], idx),
                        _mm256_permutevar8x32_epi32(tbl[col][1], idx),
                        _mm256_permutevar8x32_epi32(tbl[col][2], idx),
                        _mm256_permutevar8x32_epi32(tbl[col][3], idx),
                    ];
                    let rk = [
                        _mm256_permutevar8x32_epi32(rank_tbl[col][0], idx),
                        _mm256_permutevar8x32_epi32(rank_tbl[col][1], idx),
                        _mm256_permutevar8x32_epi32(rank_tbl[col][2], idx),
                        _mm256_permutevar8x32_epi32(rank_tbl[col][3], idx),
                    ];

                    let mut nxt_d = [zero; 4];
                    let mut nxt_bp = [zero; 4];
                    let mut nxt_key = [zero; 4];

                    for ns in 0..4usize {
                        let mut cur_d = _mm256_add_epi32(st_d[ns], cd[0]);
                        let mut cur_bp = st_bp[ns];
                        let mut cur_key = _mm256_or_si256(_mm256_slli_epi32(st_key[ns], 2), rk[0]);

                        for t in 1..4usize {
                            let prev_s = ns ^ t;
                            let cand_d = _mm256_add_epi32(st_d[prev_s], cd[t]);
                            let cand_bp = _mm256_or_si256(st_bp[prev_s], _mm256_set1_epi32((t as i32) << shift));
                            let cand_key = _mm256_or_si256(_mm256_slli_epi32(st_key[prev_s], 2), rk[t]);

                            // Unsigned metrics: lt = (min == cand) && !(cand == cur).
                            let min_d = _mm256_min_epu32(cand_d, cur_d);
                            let eq = _mm256_cmpeq_epi32(cand_d, cur_d);
                            let lt = _mm256_andnot_si256(eq, _mm256_cmpeq_epi32(min_d, cand_d));
                            // Keys are < 2^12, so the signed compare is exact.
                            let key_gt = _mm256_cmpgt_epi32(cand_key, cur_key);
                            let take = _mm256_or_si256(lt, _mm256_and_si256(eq, key_gt));

                            cur_d = min_d;
                            cur_bp = _mm256_blendv_epi8(cur_bp, cand_bp, take);
                            cur_key = _mm256_blendv_epi8(cur_key, cand_key, take);
                        }

                        nxt_d[ns] = cur_d;
                        nxt_bp[ns] = cur_bp;
                        nxt_key[ns] = cur_key;
                    }

                    st_d = nxt_d;
                    st_bp = nxt_bp;
                    st_key = nxt_key;
                }

                _mm256_storeu_si256(d_out.as_mut_ptr().add(w_base) as *mut __m256i, st_d[target_state]);
                _mm256_storeu_si256(bp_out.as_mut_ptr().add(w_base) as *mut __m256i, st_bp[target_state]);
            }

            // Every hexacodeword is reconstructed and compared: no pruning on metrics.
            for w_idx in 0..64usize {
                let w = HEXACODE[w_idx];
                let bp = bp_out[w_idx];
                let mut cand_e = [0i16; 32];
                let mut cand_c = [0u8; 32];
                for col in 0..6usize {
                    let t_sel = (bp >> (col * 2)) & 3;
                    let sym = w[col] as usize;
                    let base = col * 4;
                    // The four (b0, hc) entries of this column are contiguous: 4 x [i16; 4]
                    // (32 bytes) and 4 x [u8; 4] (16 bytes). Load all four and select one
                    // with a register shuffle, so the memory access does not depend on bp.
                    let ev = _mm256_loadu_si256(col_e[col][p][sym].as_ptr() as *const __m256i);
                    let e_idx = _mm256_add_epi32(
                        _mm256_set1_epi32((t_sel * 2) as i32),
                        _mm256_setr_epi32(0, 1, 0, 1, 0, 1, 0, 1),
                    );
                    let e_sel = _mm256_permutevar8x32_epi32(ev, e_idx);
                    let e64 = _mm_cvtsi128_si64(_mm256_castsi256_si128(e_sel));
                    core::ptr::write_unaligned(cand_e.as_mut_ptr().add(base) as *mut i64, e64);

                    let cv = _mm_loadu_si128(col_c[col][p][sym].as_ptr() as *const __m128i);
                    let c_idx = _mm_add_epi8(
                        _mm_set1_epi8((t_sel * 4) as i8),
                        _mm_setr_epi8(0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3),
                    );
                    let c32 = _mm_cvtsi128_si32(_mm_shuffle_epi8(cv, c_idx));
                    core::ptr::write_unaligned(cand_c.as_mut_ptr().add(base) as *mut i32, c32);
                }

                let cand_d = d_out[w_idx];
                let lt = ct_lt_u32(cand_d, best_dist).unwrap_u8();
                let eq = ct_eq_u32(cand_d, best_dist).unwrap_u8();
                let lex = avx2_lex_gt_24(&cand_e, &best_e);
                let better = lt | (eq & lex);

                best_dist = ct_select_u32(best_dist, cand_d, better);
                avx2_select_state(&mut best_e, &cand_e, &mut best_c, &cand_c, better);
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
