//! Microsecond latency benchmark comparing:
//!   1. `leech24-core` CT1 `i64` scalar reference
//!   2. `leech24-simd` portable `i16`/`u32` scalar
//!   3. `leech24-simd` AVX2 / AVX-512 (`decode_l24_simd`)

use leech24_core::{decode_l24_torus_16q, MLKEM_Q};
use leech24_simd::scalar_u32::decode_l24_u32_scalar;
use leech24_simd::decode_l24_simd;
use std::hint::black_box;
use std::time::Instant;

fn main() {
    println!("Backend: {:?}", leech24_simd::selected_backend());
    let q = MLKEM_Q;
    let period = 16 * q;
    let mut inputs = Vec::with_capacity(200);
    let mut state = 0x1234_5678_9ABC_DEF0u64;
    for _ in 0..200 {
        let mut y = [0i64; 24];
        for x in y.iter_mut() {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            *x = ((state >> 32) % (period as u64)) as i64;
        }
        inputs.push(y);
    }

    let iters = 1_000usize;

    let t0 = Instant::now();
    for i in 0..iters {
        let res = decode_l24_torus_16q(black_box(&inputs[i % inputs.len()]), black_box(q));
        black_box(res.dist_sq);
    }
    let dt_i64 = t0.elapsed().as_secs_f64() * 1e6 / (iters as f64);

    let t1 = Instant::now();
    for i in 0..iters {
        let res = decode_l24_u32_scalar(black_box(&inputs[i % inputs.len()]), black_box(q as u32));
        black_box(res.dist_sq);
    }
    let dt_u32 = t1.elapsed().as_secs_f64() * 1e6 / (iters as f64);

    let t2 = Instant::now();
    for i in 0..iters {
        let res = decode_l24_simd(black_box(&inputs[i % inputs.len()]), black_box(q));
        black_box(res.dist_sq);
    }
    let dt_simd = t2.elapsed().as_secs_f64() * 1e6 / (iters as f64);

    println!("=== LEECH-24 Single-Block Latency (q = 3329, {iters} iters) ===");
    println!("  leech24-core (CT1 i64 scalar) : {dt_i64:8.2} us/block  ({:.2} us / 10 blocks)", dt_i64 * 10.0);
    println!("  leech24-simd (u32 scalar)     : {dt_u32:8.2} us/block  ({:.2} us / 10 blocks)  [{:.2}x]", dt_u32 * 10.0, dt_i64 / dt_u32);
    println!("  leech24-simd (AVX2/AVX-512)   : {dt_simd:8.2} us/block  ({:.2} us / 10 blocks)  [{:.2}x]", dt_simd * 10.0, dt_i64 / dt_simd);
}
