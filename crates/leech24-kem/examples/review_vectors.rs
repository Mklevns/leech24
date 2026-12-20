//! Public, deterministic compatibility examples for independent implementations.
use leech24_kem::{deterministic::*, KemVariant::*};
use std::fmt::Write;

fn field(out: &mut String, label: &str, bytes: &[u8]) {
    write!(out, "{label}=").unwrap();
    for b in bytes {
        write!(out, "{b:02x}").unwrap();
    }
    out.push('\n');
}

pub fn vectors() -> String {
    let mut out = String::new();
    let d = std::array::from_fn(|i| i as u8);
    let z = std::array::from_fn(|i| 32 + i as u8);
    let (ek, dk) = keygen(&d, &z);
    field(&mut out, "d", &d);
    field(&mut out, "z", &z);
    field(&mut out, "ek", &ek);
    field(&mut out, "dk", &dk);
    for (id, variant, start) in [
        ("baseline", MlKem768Baseline, 64),
        ("a", Leech24_768A, 96),
        ("b", Leech24_768B, 128),
    ] {
        let m = std::array::from_fn(|i| start + i as u8);
        let (ss, ct) = encaps(variant, &ek, &m).unwrap();
        assert_eq!(decaps(variant, &dk, &ct).unwrap(), ss);
        field(&mut out, &format!("{id}.m"), &m);
        field(&mut out, &format!("{id}.ct"), &ct);
        field(&mut out, &format!("{id}.ss"), &ss);
    }
    out
}

#[allow(dead_code)]
fn main() {
    print!("{}", vectors());
}
