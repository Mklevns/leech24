use leech24_kem::{
    deterministic::*, DecapsulationKey, EncapsulationKey, KemVariant::MlKem768Baseline as V,
};
fn hex(s: &str) -> Vec<u8> {
    assert_eq!(s.len() % 2, 0);
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}
#[test]
fn nist_acvp_ml_kem_768() {
    let mut counts = [0; 5];
    for line in include_str!("vectors/acvp.txt").lines() {
        let f: Vec<_> = line.split_whitespace().collect();
        let bytes = |i: usize| hex(f[i]);
        let seed = |i: usize| <[u8; 32]>::try_from(bytes(i)).unwrap();
        let id = f[1];
        let (idx, ok) = match f[0] {
            "keyGen" => {
                let (ek, dk) = keygen(V, &seed(2), &seed(3));
                (0, ek.as_slice() == bytes(4) && dk.as_slice() == bytes(5))
            }
            "encapsulation" => {
                let (ss, ct) = encaps(V, &bytes(2), &seed(3)).unwrap();
                (1, ct == bytes(4) && ss == seed(5))
            }
            "decapsulation" => (2, decaps(V, &bytes(2), &bytes(3)).unwrap() == seed(4)),
            "decapsulationKeyCheck" => (
                3,
                DecapsulationKey::from_bytes(V, &bytes(2)).is_ok() == f[3].parse::<bool>().unwrap(),
            ),
            "encapsulationKeyCheck" => (
                4,
                EncapsulationKey::from_bytes(V, &bytes(2)).is_ok() == f[3].parse::<bool>().unwrap(),
            ),
            _ => panic!("unknown ACVP group"),
        };
        assert!(ok, "{} tcId {id}", f[0]);
        counts[idx] += 1;
    }
    assert_eq!(counts, [25, 25, 10, 10, 10]);
}
