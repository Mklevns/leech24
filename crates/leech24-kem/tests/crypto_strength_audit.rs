//! Empirical regression checks for `leech24-kem`:
//!   1. High-volume empirical DFR stress test (500 round-trips/variant).
//!   2. FO implicit-rejection fault injection (every byte of `ct`).
//!   3. Sample statistics: Shannon entropy, Chi-squared byte uniformity,
//!      and strict 1-bit message avalanche test (~50% ciphertext bit flip).

use leech24_kem::{deterministic::{decaps, encaps, keygen}, KemVariant};
use sha3::digest::{ExtendableOutput, Update, XofReader};
use sha3::Shake256;

struct Rng(u64);
impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn fill(&mut self, dst: &mut [u8]) {
        for b in dst.iter_mut() {
            *b = (self.next_u64() >> 56) as u8;
        }
    }
}

fn expected_implicit_rejection(variant: KemVariant, z: &[u8; 32], ct: &[u8]) -> [u8; 32] {
    let mut hasher = Shake256::default();
    hasher.update(z);
    hasher.update(variant.domain_label());
    hasher.update(ct);
    let mut out = [0u8; 32];
    hasher.finalize_xof().read(&mut out);
    out
}

#[test]
fn audit_1_high_volume_empirical_dfr_stress() {
    let mut rng = Rng(0xA0D1_0001_CAFE_BABE);
    const TRIALS: usize = 500;

    for &variant in &[
        KemVariant::MlKem768Baseline,
        KemVariant::Leech24_768A,
        KemVariant::Leech24_768B,
    ] {
        let mut d = [0u8; 32];
        let mut z = [0u8; 32];
        rng.fill(&mut d);
        rng.fill(&mut z);
        let (ek, dk) = keygen(variant, &d, &z);

        let mut failures = 0usize;
        for _ in 0..TRIALS {
            let mut m = [0u8; 32];
            rng.fill(&mut m);
            let (ss_enc, ct) = encaps(variant, &ek, &m).unwrap();
            let ss_dec = decaps(variant, &dk, &ct).unwrap();
            if ss_dec != ss_enc {
                failures += 1;
            }
        }
        assert_eq!(
            failures, 0,
            "Empirical decryption failure detected for {:?}: {failures}/{TRIALS}",
            variant
        );
    }
}

#[test]
fn audit_2_fo_implicit_rejection_per_byte() {
    let mut rng = Rng(0xA0D1_0002_DEAD_BEEF);

    for &variant in &[
        KemVariant::MlKem768Baseline,
        KemVariant::Leech24_768A,
        KemVariant::Leech24_768B,
    ] {
        let mut d = [0u8; 32];
        let mut z = [0u8; 32];
        let mut m = [0u8; 32];
        rng.fill(&mut d);
        rng.fill(&mut z);
        rng.fill(&mut m);

        let (ek, dk) = keygen(variant, &d, &z);
        let (ss_enc, ct) = encaps(variant, &ek, &m).unwrap();

        // Flip a bit in EVERY byte of the ciphertext (both u and v regions)
        for byte_idx in 0..ct.len() {
            let mut tampered = ct.clone();
            tampered[byte_idx] ^= 1u8 << (byte_idx & 7);
            let ss_dec = decaps(variant, &dk, &tampered).unwrap();

            assert_ne!(
                ss_dec, ss_enc,
                "Unexpected result: tampered byte {byte_idx} recovered shared secret for {:?}",
                variant
            );
            let expected = expected_implicit_rejection(variant, &z, &tampered);
            assert_eq!(
                ss_dec, expected,
                "FO implicit rejection mismatch at byte {byte_idx} for {:?}",
                variant
            );
        }
    }
}

#[test]
fn audit_3_ciphertext_entropy_uniformity_and_avalanche() {
    let mut rng = Rng(0xA0D1_0003_1234_5678);

    for &variant in &[KemVariant::Leech24_768A, KemVariant::Leech24_768B] {
        let mut d = [0u8; 32];
        let mut z = [0u8; 32];
        rng.fill(&mut d);
        rng.fill(&mut z);
        let (ek, _dk) = keygen(variant, &d, &z);

        // 3A. Byte-level Shannon entropy & Chi-squared uniformity over 200 ciphertexts
        let mut counts = [0u64; 256];
        let mut total_bytes = 0u64;
        for _ in 0..200 {
            let mut m = [0u8; 32];
            rng.fill(&mut m);
            let (_ss, ct) = encaps(variant, &ek, &m).unwrap();
            for &b in &ct {
                counts[b as usize] += 1;
            }
            total_bytes += ct.len() as u64;
        }

        let expected = (total_bytes as f64) / 256.0;
        let mut chi2 = 0.0f64;
        let mut entropy = 0.0f64;
        for &c in &counts {
            let diff = (c as f64) - expected;
            chi2 += (diff * diff) / expected;
            if c > 0 {
                let p = (c as f64) / (total_bytes as f64);
                entropy -= p * p.log2();
            }
        }

        // For df = 255, 99.9% critical value is ~330.5; Shannon entropy should be > 7.98 bits/byte
        assert!(
            entropy > 7.98,
            "{:?} ciphertext Shannon entropy too low: {:.4} bits/byte",
            variant,
            entropy
        );
        assert!(
            chi2 < 360.0,
            "{:?} ciphertext Chi-squared uniformity failed: chi2 = {:.2} (expected ~255)",
            variant,
            chi2
        );

        // 3B. Strict 1-bit message avalanche test (flipping 1 bit of m must flip ~50% of ct bits)
        let mut m0 = [0u8; 32];
        rng.fill(&mut m0);
        let (_ss0, ct0) = encaps(variant, &ek, &m0).unwrap();
        let mut total_flipped = 0usize;
        let mut total_bits = 0usize;
        for bit_idx in 0..64 {
            let mut m1 = m0;
            m1[bit_idx >> 3] ^= 1u8 << (bit_idx & 7);
            let (_ss1, ct1) = encaps(variant, &ek, &m1).unwrap();
            for (&a, &b) in ct0.iter().zip(ct1.iter()) {
                total_flipped += (a ^ b).count_ones() as usize;
            }
            total_bits += ct0.len() * 8;
        }
        let flip_ratio = (total_flipped as f64) / (total_bits as f64);
        assert!(
            (0.48..=0.52).contains(&flip_ratio),
            "{:?} avalanche ratio out of [0.48, 0.52]: {:.4}",
            variant,
            flip_ratio
        );
    }
}
