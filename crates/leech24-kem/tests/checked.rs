use leech24_kem::*;
use KemVariant::*;
#[test]
fn typed_roundtrips() {
    for v in [MlKem768Baseline, Leech24_768A, Leech24_768B] {
        let (ek, dk) = generate_keypair(v).unwrap();
        assert_eq!((ek.variant(), dk.variant()), (v, v));
        let ek = EncapsulationKey::from_bytes(v, ek.as_bytes()).unwrap();
        let dk = DecapsulationKey::from_bytes(v, dk.as_bytes()).unwrap();
        let (s, c) = ek.encapsulate().unwrap();
        let ct = Ciphertext::from_bytes(v, c.as_bytes()).unwrap();
        assert_eq!(ct.variant(), v);
        assert!(s.as_bytes() == dk.decapsulate(&ct).unwrap().as_bytes());
        for n in [0, v.ct_bytes() - 1, v.ct_bytes() + 1] {
            let bad = vec![0; n];
            assert!(Ciphertext::from_bytes(v, &bad).is_err());
            assert!(matches!(
                deterministic::decaps(v, dk.as_bytes(), &bad),
                Err(Error::Length { .. })
            ));
        }
    }
}
#[test]
fn ciphertext_of_another_variant_is_rejected() {
    let (_, dk) = generate_keypair(Leech24_768A).unwrap();
    for v in [MlKem768Baseline, Leech24_768B] {
        let (ek, _) = generate_keypair(v).unwrap();
        let (_, ct) = ek.encapsulate().unwrap();
        assert!(matches!(
            dk.decapsulate(&ct),
            Err(Error::VariantMismatch { key: Leech24_768A, ciphertext }) if ciphertext == v
        ));
    }
}
#[test]
fn invalid_keys() {
    let v = MlKem768Baseline;
    for n in [0, EK_BYTES - 1, EK_BYTES + 1] {
        assert!(EncapsulationKey::from_bytes(v, &vec![0; n]).is_err())
    }
    for n in [0, DK_BYTES - 1, DK_BYTES + 1] {
        assert!(DecapsulationKey::from_bytes(v, &vec![0; n]).is_err())
    }
    let mut ek = [0; EK_BYTES];
    ek[..3].copy_from_slice(&[0, 13, 208]);
    assert!(EncapsulationKey::from_bytes(v, &ek).is_ok());
    for triple in [[1, 13, 208], [0, 29, 208]] {
        ek[..3].copy_from_slice(&triple);
        assert!(matches!(
            EncapsulationKey::from_bytes(v, &ek),
            Err(Error::NonCanonicalKey)
        ));
    }
    let (_, mut dk) = deterministic::keygen(v, &[1; 32], &[2; 32]);
    dk[DK_BYTES - 64] ^= 1;
    assert!(matches!(
        DecapsulationKey::from_bytes(v, &dk),
        Err(Error::KeyHashMismatch)
    ));
    dk[..3].fill(255);
    assert!(matches!(
        DecapsulationKey::from_bytes(v, &dk),
        Err(Error::NonCanonicalKey)
    ));
}
