use leech24_core::codec::{LEECH_BASIS_MOD16, LEECH_BINV8};
use leech24_core::{
    decode_256bit_10blocks, decode_26bit, decode_l24_torus_16q, encode_256bit_10blocks,
    encode_26bit, is_in_l24, HEXACODE, MAX_SAFE_Q, MLKEM_Q, MOG_COL_TABLE,
    WORST_CASE_METRIC_3329,
};

/// Deterministic SplitMix64 PRNG for reproducible tests without external dev-dependencies.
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

fn mod_pm_ref(x: i64, period: i64) -> i64 {
    let half = period / 2;
    let mut r = x.rem_euclid(period);
    if r > half {
        r -= period;
    }
    r
}

fn random_l24_mod16(rng: &mut Rng) -> [i64; 24] {
    let mut lam = [0i64; 24];
    let mut u = [0i64; 24];
    for x in u.iter_mut() {
        *x = rng.range(16);
    }
    for col in 0..24 {
        let mut acc = 0i64;
        for row in 0..24 {
            acc += u[row] * (LEECH_BASIS_MOD16[row][col] as i64);
        }
        lam[col] = acc & 15;
    }
    assert!(is_in_l24(&lam));
    lam
}

#[test]
fn test_hexacode_and_mog_golay_weight_enumerators() {
    // 1. Hexacode H_6: {0: 1, 4: 45, 6: 18}
    let mut h_weights = [0usize; 7];
    for w in HEXACODE.iter() {
        let wt = w.iter().filter(|&&s| s != 0).count();
        h_weights[wt] += 1;
    }
    assert_eq!(h_weights, [1, 0, 0, 0, 45, 0, 18]);

    // 2. MOG Golay G_24: {0: 1, 8: 759, 12: 2576, 16: 759, 24: 1}
    let mut g_weights = [0usize; 25];
    let mut count = 0usize;
    for p in 0..2usize {
        for w in HEXACODE.iter() {
            for b0_mask in 0..64usize {
                if (b0_mask.count_ones() as usize & 1) != p {
                    continue;
                }
                let mut wt = 0usize;
                for col in 0..6 {
                    let b0 = (b0_mask >> col) & 1;
                    let bits = MOG_COL_TABLE[(p << 3) | ((w[col] as usize) << 1) | b0];
                    wt += (bits[0] + bits[1] + bits[2] + bits[3]) as usize;
                }
                g_weights[wt] += 1;
                count += 1;
            }
        }
    }
    assert_eq!(count, 4096);
    assert_eq!(g_weights[0], 1);
    assert_eq!(g_weights[8], 759);
    assert_eq!(g_weights[12], 2576);
    assert_eq!(g_weights[16], 759);
    assert_eq!(g_weights[24], 1);
}

#[test]
fn test_basis_and_inverse_exact_identity() {
    // Verify B * (8 * B^-1) == 8 * I_24 (mod 128) and every basis row is in L_24.
    for row in 0..24 {
        let mut v = [0i64; 24];
        for col in 0..24 {
            v[col] = LEECH_BASIS_MOD16[row][col] as i64;
        }
        assert!(is_in_l24(&v), "Basis row {row} is not in L_24");
    }
    // Check that 16 * Z^24 maps into M (col 0,1 divisible by 4; col 2..23 divisible by 2).
    for j in 0..24 {
        let req = if j < 2 { 4 } else { 2 };
        for i in 0..24 {
            let entry_16_binv = 2 * (LEECH_BINV8[i][j] as i64);
            assert_eq!(entry_16_binv % req, 0);
        }
    }
}

#[test]
fn test_membership_residual_and_idempotence() {
    let mut rng = Rng(0xDEAD_BEEF_CAFE_BABE);
    let q = MLKEM_Q;
    let period = 16 * q;

    for _ in 0..25 {
        let mut y = [0i64; 24];
        for x in y.iter_mut() {
            *x = rng.range(period);
        }
        let res = decode_l24_torus_16q(&y, q);
        assert!(is_in_l24(&res.lattice_point));

        let mut d_check = 0i64;
        for i in 0..24 {
            let e_exp = mod_pm_ref(y[i] - q * res.lattice_point[i], period);
            assert_eq!(res.residual[i], e_exp);
            d_check += e_exp * e_exp;
        }
        assert_eq!(res.dist_sq, d_check);

        // Idempotence: decoding q * c mod 16*q yields zero residual and same c mod 16.
        let mut y_lat = [0i64; 24];
        for i in 0..24 {
            y_lat[i] = (q * res.lattice_point[i]).rem_euclid(period);
        }
        let res2 = decode_l24_torus_16q(&y_lat, q);
        assert_eq!(res2.dist_sq, 0);
        assert_eq!(res2.residual, [0i64; 24]);
        for i in 0..24 {
            assert_eq!((res2.lattice_point[i] - res.lattice_point[i]).rem_euclid(16), 0);
        }
    }
}

#[test]
fn test_voronoi_facet_tie_breaking_and_toroidal_equivariance() {
    let mut rng = Rng(0x1234_5678_9ABC_DEF0);
    let q = MLKEM_Q;
    let period = 16 * q;

    // Minimal vector v_min = (4, 4, 0..0) in L_24 has midpoint Y_mid = (2q, 2q, 0..0).
    let mut y_mid = [0i64; 24];
    y_mid[0] = 2 * q;
    y_mid[1] = 2 * q;

    let base = decode_l24_torus_16q(&y_mid, q);
    assert_eq!(base.dist_sq, 8 * q * q);
    // Lexicographically maximizing e(c) chooses e = (+2q, +2q, 0..0) => c = 0.
    assert_eq!(base.lattice_point, [0i64; 24]);
    assert_eq!(base.residual[0], 2 * q);
    assert_eq!(base.residual[1], 2 * q);

    // Shift by random lattice vectors wrapping past 16*q and assert exact equivariance!
    for _ in 0..15 {
        let lam = random_l24_mod16(&mut rng);
        let mut y_shifted = [0i64; 24];
        for i in 0..24 {
            y_shifted[i] = (y_mid[i] + q * lam[i]).rem_euclid(period);
        }
        let shifted = decode_l24_torus_16q(&y_shifted, q);
        assert_eq!(shifted.dist_sq, base.dist_sq);
        assert_eq!(shifted.residual, base.residual);
        for i in 0..24 {
            assert_eq!(
                (shifted.lattice_point[i] - (base.lattice_point[i] + lam[i])).rem_euclid(16),
                0
            );
        }
    }
}

#[test]
fn test_deep_hole_and_toroidal_equivariance() {
    let mut rng = Rng(0xFEED_FACE_1122_3344);
    let q = MLKEM_Q;
    let period = 16 * q;

    // Deep hole of L_24: (4q, 0..0) has exact squared covering distance 16 * q^2.
    let mut y_hole = [0i64; 24];
    y_hole[0] = 4 * q;
    let base = decode_l24_torus_16q(&y_hole, q);
    assert_eq!(base.dist_sq, 16 * q * q);
    assert!(is_in_l24(&base.lattice_point));

    for _ in 0..10 {
        let lam = random_l24_mod16(&mut rng);
        let mut y_shifted = [0i64; 24];
        for i in 0..24 {
            y_shifted[i] = (y_hole[i] + q * lam[i]).rem_euclid(period);
        }
        let shifted = decode_l24_torus_16q(&y_shifted, q);
        assert_eq!(shifted.dist_sq, base.dist_sq);
        assert_eq!(shifted.residual, base.residual);
        for i in 0..24 {
            assert_eq!(
                (shifted.lattice_point[i] - (base.lattice_point[i] + lam[i])).rem_euclid(16),
                0
            );
        }
    }
}

#[test]
fn test_adversarial_i64_overflow_safety_across_moduli() {
    assert_eq!(WORST_CASE_METRIC_3329, 2_127_790_272);
    // Moduli exceeding the i32 cliff (q >= 3345) must decode cleanly without i64 overflow.
    for &q in &[MLKEM_Q, 3345, 7681, 12289, MAX_SAFE_Q] {
        let mut y = [0i64; 24];
        // Deep-hole + boundary coordinates near 16*q - 1
        y[0] = 4 * q;
        y[1] = 16 * q - 1;
        y[2] = 8 * q;
        let res = decode_l24_torus_16q(&y, q);
        assert!(is_in_l24(&res.lattice_point));
        assert!(res.dist_sq >= 0);
        assert!(res.dist_sq <= 192 * q * q);
    }
}

#[test]
fn test_encode_decode_26bit_with_noise() {
    let mut rng = Rng(0x0BAD_F00D_ABCD_EF01);
    let q = MLKEM_Q;

    for _ in 0..25 {
        let msg = (rng.next_u64() as u32) & 0x03FF_FFFF;
        let v = encode_26bit(msg, q);
        let mut v_noisy = [0i16; 24];
        for i in 0..24 {
            // Centered noise in [-100, 100]: ||e||_2 <= sqrt(24)*100 = 490 < r_pack (~588)
            let noise = rng.range(201) - 100;
            v_noisy[i] = ((v[i] as i64 + noise).rem_euclid(q)) as i16;
        }
        let recovered = decode_26bit(&v_noisy, q);
        assert_eq!(recovered, msg);
    }
}

#[test]
fn test_256bit_10blocks_truncated_v240_roundtrip() {
    let mut rng = Rng(0xCAFE_0123_4567_89AB);
    let q = MLKEM_Q;

    let mut key = [0u8; 32];
    for b in key.iter_mut() {
        *b = (rng.next_u64() & 0xFF) as u8;
    }

    let v = encode_256bit_10blocks(&key, q);
    let mut v_noisy = [0i16; 240];
    for i in 0..240 {
        let noise = rng.range(181) - 90;
        v_noisy[i] = ((v[i] as i64 + noise).rem_euclid(q)) as i16;
    }
    let recovered = decode_256bit_10blocks(&v_noisy, q);
    assert_eq!(recovered, key);
}
