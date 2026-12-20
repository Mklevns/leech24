use leech24_kem::{deterministic::{decaps, encaps, keygen}, KemVariant, EK_BYTES};
use sha3::digest::{ExtendableOutput, Update, XofReader};
use sha3::Shake256;

fn fill_deterministic(seed: u64, dst: &mut [u8]) {
    let mut s = seed;
    for b in dst.iter_mut() {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        *b = (s >> 56) as u8;
    }
}

#[test]
fn test_exact_wire_sizes() {
    assert_eq!(EK_BYTES, 1184);
    assert_eq!(KemVariant::MlKem768Baseline.ct_bytes(), 1088);
    assert_eq!(KemVariant::Leech24_768A.ct_bytes(), 984);
    assert_eq!(KemVariant::Leech24_768B.ct_bytes(), 1014);
}

#[test]
fn test_roundtrip_all_variants() {
    for &variant in &[
        KemVariant::MlKem768Baseline,
        KemVariant::Leech24_768A,
        KemVariant::Leech24_768B,
    ] {
        for trial in 0..20u64 {
            let mut d = [0u8; 32];
            let mut z = [0u8; 32];
            let mut m = [0u8; 32];
            fill_deterministic(0x1000 + trial * 3, &mut d);
            fill_deterministic(0x2000 + trial * 3 + 1, &mut z);
            fill_deterministic(0x3000 + trial * 3 + 2, &mut m);

            let (ek, dk) = keygen(&d, &z);
            let (ss_enc, ct) = encaps(variant, &ek, &m).unwrap();
            assert_eq!(ct.len(), variant.ct_bytes());

            let ss_dec = decaps(variant, &dk, &ct).unwrap();
            assert_eq!(ss_dec, ss_enc, "Roundtrip failed for {:?} trial #{trial}", variant);
        }
    }
}

#[test]
fn test_fo_implicit_rejection_on_tampered_ciphertext() {
    for &variant in &[
        KemVariant::MlKem768Baseline,
        KemVariant::Leech24_768A,
        KemVariant::Leech24_768B,
    ] {
        let mut d = [0u8; 32];
        let mut z = [0u8; 32];
        let mut m = [0u8; 32];
        fill_deterministic(0xABCD_0001, &mut d);
        fill_deterministic(0xABCD_0002, &mut z);
        fill_deterministic(0xABCD_0003, &mut m);

        let (ek, dk) = keygen(&d, &z);
        let (ss_enc, mut ct) = encaps(variant, &ek, &m).unwrap();

        // Flip a single bit in the ciphertext
        ct[17] ^= 0x01;
        let ss_rej = decaps(variant, &dk, &ct).unwrap();
        assert_ne!(ss_rej, ss_enc, "Tampered ciphertext must not recover shared secret");

        // Verify ss_rej == SHAKE256(z || ct)
        let mut hasher = Shake256::default();
        hasher.update(&z);
        hasher.update(&ct);
        let mut expected = [0u8; 32];
        hasher.finalize_xof().read(&mut expected);
        assert_eq!(ss_rej, expected, "Implicit rejection key mismatch for {:?}", variant);
    }
}
