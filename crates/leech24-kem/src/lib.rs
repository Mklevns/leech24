//! `leech24-kem` — Pillar 4: Experimental FO ML-KEM-768 + LEECH-24 Wrapper (A: `v_{0..191}`, B: `v_{0..239}`).

mod kem;
mod checked;
pub use checked::*;
pub mod ntt;
pub mod poly;
pub mod q8_codec;

pub use kem::{KemVariant, DK_BYTES, EK_BYTES};
