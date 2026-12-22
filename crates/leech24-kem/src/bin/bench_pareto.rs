//! Pillar 4 End-to-End Pareto Benchmark:
//! Compares FIPS 203 ML-KEM-768 (1,088 B) vs. LEECH-24-768-A (984 B, -9.6%)
//! and LEECH-24-768-B (1,014 B, -6.8%) across KeyGen, Encaps, and Decaps
//! (median, P95, and P99 latencies in microseconds).

use leech24_kem::{deterministic::{decaps, encaps, keygen}, KemVariant, EK_BYTES};
use std::hint::black_box;
use std::time::Instant;

fn percentile(sorted: &[f64], p: f64) -> f64 {
    let idx = ((sorted.len() as f64) * p).min((sorted.len() - 1) as f64) as usize;
    sorted[idx]
}

fn fill_seed(seed: u64, dst: &mut [u8; 32]) {
    let mut s = seed;
    for b in dst.iter_mut() {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        *b = (s >> 56) as u8;
    }
}

fn main() {
    println!("Backend: {:?}", leech24_simd::selected_backend());
    const ITERS: usize = 300;

    let mut d = [0u8; 32];
    let mut z = [0u8; 32];
    let mut m = [0u8; 32];
    fill_seed(0xCAFE_BABE_0001, &mut d);
    fill_seed(0xCAFE_BABE_0002, &mut z);
    fill_seed(0xCAFE_BABE_0003, &mut m);

    // Key generation differs per variant only in the G label, so time it once on the
    // baseline. Each variant below uses its own key pair from the same seed.
    let mut kg_times = Vec::with_capacity(ITERS);
    for _ in 0..ITERS {
        let t = Instant::now();
        let res = keygen(KemVariant::MlKem768Baseline, black_box(&d), black_box(&z));
        black_box(res.0[0]);
        kg_times.push(t.elapsed().as_secs_f64() * 1e6);
    }
    kg_times.sort_by(|a, b| a.partial_cmp(b).unwrap());

    println!("=== Pillar 4 End-to-End ML-KEM-768 / LEECH-24 Pareto Benchmark ({ITERS} iters) ===");
    println!(
        "KeyGen (pk = {} B): median = {:7.2} us | P95 = {:7.2} us | P99 = {:7.2} us\n",
        EK_BYTES,
        percentile(&kg_times, 0.50),
        percentile(&kg_times, 0.95),
        percentile(&kg_times, 0.99)
    );

    println!(
        "{:<32} | {:>7} | {:>8} | {:>10} | {:>10} | {:>10}",
        "Variant", "ct (B)", "ct+pk(B)", "Encap med", "Decap med", "Decap P99"
    );
    println!("{}", "-".repeat(92));

    for &variant in &[
        KemVariant::MlKem768Baseline,
        KemVariant::Leech24_768A,
        KemVariant::Leech24_768B,
    ] {
        let mut enc_times = Vec::with_capacity(ITERS);
        let mut dec_times = Vec::with_capacity(ITERS);
        let (ek, dk) = keygen(variant, &d, &z);
        let (ss_ref, ct_ref) = encaps(variant, &ek, &m).unwrap();
        assert_eq!(decaps(variant, &dk, &ct_ref).unwrap(), ss_ref);

        for _ in 0..ITERS {
            let t0 = Instant::now();
            let (ss, ct) = encaps(variant, black_box(&ek), black_box(&m)).unwrap();
            black_box(ss[0]);
            enc_times.push(t0.elapsed().as_secs_f64() * 1e6);

            let t1 = Instant::now();
            let ss2 = decaps(variant, black_box(&dk), black_box(&ct)).unwrap();
            black_box(ss2[0]);
            dec_times.push(t1.elapsed().as_secs_f64() * 1e6);
        }

        enc_times.sort_by(|a, b| a.partial_cmp(b).unwrap());
        dec_times.sort_by(|a, b| a.partial_cmp(b).unwrap());

        println!(
            "{:<32} | {:>7} | {:>8} | {:>7.2} us | {:>7.2} us | {:>7.2} us",
            variant.name(),
            variant.ct_bytes(),
            variant.ct_bytes() + variant.pk_bytes(),
            percentile(&enc_times, 0.50),
            percentile(&dec_times, 0.50),
            percentile(&dec_times, 0.99),
        );
    }
}
