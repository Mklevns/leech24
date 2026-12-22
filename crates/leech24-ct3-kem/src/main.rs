//! End-to-end CT3 `dudect` timing harness for `leech24_kem::deterministic::decaps`.
//!
//! Compares:
//! - Class::Left  : Valid `LEECH-24-768-A` ciphertexts (FO re-encryption matches).
//! - Class::Right : Tampered `LEECH-24-768-A` ciphertexts (FO implicit rejection triggered).
//!
//! Run pinned to Core 0:
//!   taskset -c 0 cargo run --release --manifest-path crates/leech24-ct3-kem/Cargo.toml

use dudect_bencher::{ctbench_main, BenchRng, Class, CtRunner};
use leech24_kem::{deterministic::{decaps, encaps, keygen}, KemVariant};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};

static BATCH_SEED: AtomicU64 = AtomicU64::new(0x1337_CAFE_BABE_0001);

struct LocalRng(u64);
impl LocalRng {
    fn new() -> Self {
        Self(BATCH_SEED.fetch_add(0xBF58_476D_1CE4_E5B9, Ordering::Relaxed))
    }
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

fn ct3_decaps_fo_implicit_rejection(runner: &mut CtRunner, _rng: &mut BenchRng) {
    const BATCH_SIZE: usize = 1_000;
    let mut rng = LocalRng::new();
    let mut d = [0u8; 32];
    let mut z = [0u8; 32];
    rng.fill(&mut d);
    rng.fill(&mut z);
    let (ek, dk) = keygen(KemVariant::Leech24_768A, &d, &z);

    let mut cts = Vec::with_capacity(BATCH_SIZE);
    let mut classes = Vec::with_capacity(BATCH_SIZE);

    for _ in 0..BATCH_SIZE {
        let mut m = [0u8; 32];
        rng.fill(&mut m);
        let (_ss, mut ct) = encaps(KemVariant::Leech24_768A, &ek, &m).unwrap();
        if (rng.next_u64() & 1) == 0 {
            classes.push(Class::Left);
        } else {
            // Tamper with a random byte in ct to force FO implicit rejection
            let idx = (rng.next_u64() as usize) % ct.len();
            ct[idx] ^= 0x01;
            classes.push(Class::Right);
        }
        cts.push(ct);
    }

    for (class, ct) in classes.into_iter().zip(cts.into_iter()) {
        runner.run_one(class, || {
            let ss = decaps(KemVariant::Leech24_768A, black_box(&dk), black_box(&ct)).unwrap();
            black_box(ss[0]);
        });
    }
}

ctbench_main!(ct3_decaps_fo_implicit_rejection);
