//! `leech24-core` — Pillar 3 CT1 Scalar Reference (`#![no_std]`).
//!
//! Implements an integer, `i64`-accumulated Vardy-Be'ery MLD
//! (4-state MOG Hexacode trellis) decoder for the 24-dimensional Leech lattice
//! `L_24 = sqrt(8) * Lambda_24 subset Z^24`, together with an Index-`2^26` SNF quotient
//! codec for truncated `v_{0..239}` (`10 x Lambda_24`) ML-KEM reconciliation.

#![no_std]

pub mod codec;
mod ct;
pub mod decoder;
pub mod hexacode;

/// Standard FIPS 203 ML-KEM prime modulus.
pub const MLKEM_Q: i64 = 3329;

/// Maximum modulus proved overflow-free in `i64` by Pillar 1 (`Pillar1Bounds.lean`, Theorem T8).
pub const MAX_SAFE_Q: i64 = 65535;

/// Exact worst-case 24D squared-distance metric at `q = 3329`: `192 * 3329^2 = 2,127,790,272`.
pub const WORST_CASE_METRIC_3329: i64 = 192 * MLKEM_Q * MLKEM_Q;

pub use codec::{decode_256bit_10blocks, decode_26bit, encode_256bit_10blocks, encode_26bit};
pub use decoder::{decode_l24_torus_16q, DecodeResult};
pub use hexacode::{is_in_l24, HEXACODE, MOG_COL_TABLE};
