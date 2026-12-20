//! Branchless, division-free constant-time `i64` arithmetic and selection primitives.
//!
//! All comparisons avoid `subtle::ConstantTimeLess` on signed types by mapping `i64`
//! order-preservingly into `u64` via sign-bit flip and evaluating unsigned borrow
//! with straight-line bitwise operations.

use subtle::{Choice, ConditionallySelectable};

/// Maps signed `i64` order-preservingly onto `u64` (`i64::MIN -> 0`, `i64::MAX -> u64::MAX`).
#[inline(always)]
fn i64_to_ordered_u64(x: i64) -> u64 {
    (x as u64) ^ (1u64 << 63)
}

/// Returns `Choice(1)` iff `a < b` (unsigned `u64`), completely branchless.
#[inline(always)]
fn ct_lt_u64(a: u64, b: u64) -> Choice {
    let sub = a.wrapping_sub(b);
    let na = !a;
    let borrow = ((na & b) | ((na | b) & sub)) >> 63;
    Choice::from(borrow as u8)
}

/// Returns `Choice(1)` iff `a < b` (`i64`), completely branchless.
#[inline(always)]
pub(crate) fn ct_lt_i64(a: i64, b: i64) -> Choice {
    ct_lt_u64(i64_to_ordered_u64(a), i64_to_ordered_u64(b))
}

/// Returns `Choice(1)` iff `a > b` (`i64`), completely branchless.
#[inline(always)]
pub(crate) fn ct_gt_i64(a: i64, b: i64) -> Choice {
    ct_lt_i64(b, a)
}

/// Returns `Choice(1)` iff `a == b` (`i64`), completely branchless.
#[inline(always)]
pub(crate) fn ct_eq_i64(a: i64, b: i64) -> Choice {
    let x = (a ^ b) as u64;
    let nz = (x | x.wrapping_neg()) >> 63;
    Choice::from((nz ^ 1) as u8)
}

/// Division-free centered reduction into `(-8*q, 8*q]` for `diff` in `(-15*q, 16*q)`.
#[inline(always)]
pub(crate) fn ct_mod_pm_16q(diff: i64, q: i64) -> i64 {
    let half = q << 3; // 8 * q
    let period = q << 4; // 16 * q

    // If diff <= -8*q (i.e. diff < -8*q + 1), add 16*q.
    let too_low = ct_lt_i64(diff, 1 - half);
    let d1 = i64::conditional_select(&diff, &(diff + period), too_low);

    // If d1 > 8*q, subtract 16*q.
    let too_high = ct_gt_i64(d1, half);
    i64::conditional_select(&d1, &(d1 - period), too_high)
}

/// Branchless lexicographic `cand >_lex best` for fixed-length `[i64; N]` arrays.
///
/// Compares from index `0` (most significant) to `N - 1` (least significant).
#[inline(always)]
pub(crate) fn ct_lex_gt<const N: usize>(cand: &[i64; N], best: &[i64; N]) -> Choice {
    let mut decided = Choice::from(0u8);
    let mut gt = Choice::from(0u8);
    let mut i = 0;
    while i < N {
        let is_gt = ct_gt_i64(cand[i], best[i]);
        let is_eq = ct_eq_i64(cand[i], best[i]);
        let not_decided = !decided;
        gt |= not_decided & is_gt;
        decided |= !is_eq;
        i += 1;
    }
    gt
}

/// Branchless lexicographic `cand >_lex best` on the active prefix `0..len` of `[i64; 24]`.
///
/// `len` is always a public loop constant (`4, 8, 12, 16, 20, 24`).
#[inline(always)]
pub(crate) fn ct_lex_gt_prefix(cand: &[i64; 24], best: &[i64; 24], len: usize) -> Choice {
    let mut decided = Choice::from(0u8);
    let mut gt = Choice::from(0u8);
    let mut i = 0;
    while i < len {
        let is_gt = ct_gt_i64(cand[i], best[i]);
        let is_eq = ct_eq_i64(cand[i], best[i]);
        let not_decided = !decided;
        gt |= not_decided & is_gt;
        decided |= !is_eq;
        i += 1;
    }
    gt
}

/// Branchless conditional assignment for fixed-length `[i64; N]` arrays.
#[inline(always)]
pub(crate) fn ct_assign_arr<const N: usize>(dst: &mut [i64; N], src: &[i64; N], choice: Choice) {
    let mut i = 0;
    while i < N {
        dst[i].conditional_assign(&src[i], choice);
        i += 1;
    }
}

/// Branchless conditional assignment for the active prefix `0..len` of `[i64; 24]`.
#[inline(always)]
pub(crate) fn ct_assign_prefix(dst: &mut [i64; 24], src: &[i64; 24], len: usize, choice: Choice) {
    let mut i = 0;
    while i < len {
        dst[i].conditional_assign(&src[i], choice);
        i += 1;
    }
}
