//! Differential tests of sampled inputs across available backends.
//!   - `leech24_core::decode_l24_torus_16q` (CT1 `i64` scalar reference)
//!   - `leech24_simd::scalar_u32::decode_l24_u32_scalar`
//!   - `leech24_simd::decode_l24_simd` (AVX2 / AVX-512)

use leech24_core::codec::LEECH_BASIS_MOD16;
use leech24_core::{decode_26bit, decode_l24_torus_16q, encode_26bit, MLKEM_Q};
use leech24_simd::scalar_u32::decode_l24_u32_scalar;
use leech24_simd::{decode_26bit_simd, decode_l24_simd, MAX_U32_Q};

struct Rng(u64);
impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn range(&mut self, bound: i64) -> i64 {
        (self.next_u64() % (bound as u64)) as i64
    }
}

fn random_l24_mod16(rng: &mut Rng) -> [i64; 24] {
    let mut u = [0i64; 24];
    for x in u.iter_mut() {
        *x = rng.range(16);
    }
    let mut lam = [0i64; 24];
    for col in 0..24 {
        let mut acc = 0i64;
        for row in 0..24 {
            acc += u[row] * (LEECH_BASIS_MOD16[row][col] as i64);
        }
        lam[col] = acc & 15;
    }
    lam
}

fn assert_all_backends_match(y: &[i64; 24], q: i64, label: &str) {
    let ref_res = decode_l24_torus_16q(y, q);
    let u32_res = decode_l24_u32_scalar(y, q as u32);
    let simd_res = decode_l24_simd(y, q);

    // Exercise each supported specialization even when dispatch prefers another.
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx2") {
        // SAFETY: AVX2 was detected above.
        let result = unsafe { leech24_simd::avx2::decode_l24_u32_avx2(y, q as u32) };
        assert_eq!(result, ref_res, "AVX2 mismatch on {label}");
    }
    #[cfg(all(target_arch = "x86_64", feature = "avx512"))]
    if std::is_x86_feature_detected!("avx512f") && std::is_x86_feature_detected!("avx512bw") {
        // SAFETY: AVX-512F and BW were detected above.
        let result = unsafe { leech24_simd::avx512::decode_l24_u32_avx512(y, q as u32) };
        assert_eq!(result, ref_res, "AVX-512 mismatch on {label}");
    }

    assert_eq!(u32_res, ref_res, "scalar_u32 mismatch on {label}");
    assert_eq!(simd_res, ref_res, "simd mismatch on {label}");
}

#[test]
fn fuzz_random_vectors_bit_exact() {
    let mut rng = Rng(0x51AD_0001_CAFE_BABE);
    let q = MLKEM_Q;
    let period = 16 * q;

    for idx in 0..500 {
        let mut y = [0i64; 24];
        for x in y.iter_mut() {
            *x = rng.range(period);
        }
        assert_all_backends_match(&y, q, &format!("random#{idx}"));
    }
}

#[test]
fn fuzz_voronoi_facets_and_deep_holes_bit_exact() {
    let mut rng = Rng(0x51AD_0002_DEAD_BEEF);
    let q = MLKEM_Q;
    let period = 16 * q;

    for idx in 0..200 {
        let mut base = [0i64; 24];
        if (idx & 1) == 0 {
            // Voronoi facet midpoint of (4, 4, 0..0)
            base[0] = 2 * q;
            base[1] = 2 * q;
        } else {
            // Deep hole (4q, 0..0)
            base[0] = 4 * q;
        }
        let lam = random_l24_mod16(&mut rng);
        let mut y = [0i64; 24];
        for i in 0..24 {
            y[i] = (base[i] + q * lam[i]).rem_euclid(period);
        }
        assert_all_backends_match(&y, q, &format!("boundary#{idx}"));
    }
}

#[test]
fn fuzz_u32_max_modulus_cliff_and_extremes() {
    for &q in &[MLKEM_Q, MAX_U32_Q] {
        let period = 16 * q;
        let cases: [[i64; 24]; 3] = [
            [0; 24],
            [period - 1; 24],
            [4 * q; 24],
        ];
        for (idx, y) in cases.iter().enumerate() {
            assert_all_backends_match(y, q, &format!("extreme_q{q}#{idx}"));
        }
    }
}

#[test]
fn fuzz_decode_26bit_simd_matches_reference() {
    let mut rng = Rng(0x51AD_0003_1234_5678);
    let q = MLKEM_Q;

    for idx in 0..150 {
        let msg = (rng.next_u64() as u32) & 0x03FF_FFFF;
        let v = encode_26bit(msg, q);
        let mut v_noisy = [0i16; 24];
        for i in 0..24 {
            let noise = rng.range(401) - 200;
            v_noisy[i] = ((v[i] as i64 + noise).rem_euclid(q)) as i16;
        }
        let ref_msg = decode_26bit(&v_noisy, q);
        let simd_msg = decode_26bit_simd(&v_noisy, q);
        assert_eq!(simd_msg, ref_msg, "decode_26bit_simd mismatch on #{idx}");
    }
}

#[test]
fn backend_coverage() {
    let selected = format!("{:?}", leech24_simd::selected_backend());
    println!("Runtime backend: {selected}. Portable u32 always tested directly.");
    if let Ok(required) = std::env::var("REQUIRE_BACKEND") {
        assert_eq!(selected, required, "requested backend unavailable");
    }
}

/// Tie-dense inputs: every coordinate lies on a coarse grid (multiples of `q`, `2q` or
/// `4q`, optionally shifted by one), so many equal-distance trellis paths occur inside a
/// single hexacodeword. These exercise the in-lane lexicographic tie-breaking directly.
#[test]
fn fuzz_trellis_ties_bit_exact() {
    let mut rng = Rng(0x71E5_0003_C0FF_EE00);
    let q = MLKEM_Q;
    let period = 16 * q;

    for idx in 0..300 {
        let step = [q, 2 * q, 4 * q][idx % 3];
        let jitter = (idx / 3) % 2 == 1;
        let mut y = [0i64; 24];
        for yi in y.iter_mut() {
            let mut v = step * rng.range(period / step);
            if jitter {
                v += rng.range(3) - 1;
            }
            *yi = v.rem_euclid(period);
        }
        assert_all_backends_match(&y, q, &format!("ties#{idx}"));
    }
}
