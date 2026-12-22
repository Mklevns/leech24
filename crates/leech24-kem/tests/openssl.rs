//! All files use a public test seed. Requires OpenSSL 3.5+ with ML-KEM enabled.
use leech24_kem::{deterministic::*, KemVariant::MlKem768Baseline as V};
use std::{fs, process::Command};

#[test]
#[ignore = "requires openssl with ML-KEM support, run by scripts/verify.sh"]
fn openssl_both_directions() {
    let dir = std::env::temp_dir().join(format!("leech24-{:x}", getrandom::u64().unwrap()));
    fs::create_dir(&dir).unwrap();
    let run = |args: &str| {
        let result = Command::new("openssl")
            .current_dir(&dir)
            .args(args.split_whitespace())
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "openssl {args}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        result.stdout
    };
    // PKCS#8 with id-alg-ml-kem-768 and the seed-only [0] encoding.
    let mut der = vec![
        0x30, 0x54, 2, 1, 0, 0x30, 0x0b, 6, 9, 0x60, 0x86, 0x48, 1, 0x65, 3, 4, 4, 2, 4, 0x42,
        0x80, 0x40,
    ];
    der.extend(0..64);
    fs::write(dir.join("key.der"), der).unwrap();
    let (ek, dk) = keygen(
        V,
        &std::array::from_fn(|i| i as u8),
        &std::array::from_fn(|i| 32 + i as u8),
    );
    let pk = run("pkey -in key.der -pubout -outform DER");
    assert!(pk.ends_with(&ek));
    fs::write(dir.join("pub.der"), pk).unwrap();
    let ct = run("pkeyutl -encap -inkey pub.der -pubin -secret ss");
    assert!(decaps(V, &dk, &ct).unwrap().as_slice() == fs::read(dir.join("ss")).unwrap());
    let (ss, ct) = encaps(V, &ek, &[77; 32]).unwrap();
    fs::write(dir.join("rust.ct"), ct).unwrap();
    assert!(ss.as_slice() == run("pkeyutl -decap -inkey key.der -in rust.ct"));
    fs::remove_dir_all(dir).unwrap();
}
