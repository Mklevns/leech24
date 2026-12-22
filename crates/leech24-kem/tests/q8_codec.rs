//! Round trips for the q/8 codec words used by Leech A (32-bit) and B (26-bit).
use leech24_core::{is_in_l24, MLKEM_Q};
use leech24_kem::q8_codec::*;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

/// Recovers the integer lattice coordinates c_i in 0..8 from v_i = floor((c_i q + 4) / 8).
fn lattice_point(v: &[i16; 24]) -> [i64; 24] {
    let q = MLKEM_Q;
    let mut c = [0i64; 24];
    for i in 0..24 {
        c[i] = ((v[i] as i64 * 8) + q / 2) / q;
        assert_eq!(v[i] as i64, (c[i] * q + 4) >> 3, "v is not an encoded coordinate");
    }
    c
}

fn check_word(bits: u32, encode: fn(u32, i64) -> [i16; 24], decode: fn(&[i16; 24], i64) -> u32) {
    let q = MLKEM_Q;
    let mut rng = Rng(0x0C0D_EC00 + bits as u64);
    let mask = if bits == 32 { u32::MAX } else { (1u32 << bits) - 1 };
    for trial in 0..3000 {
        let msg = (rng.next() as u32) & mask;
        let v = encode(msg, q);
        assert!(is_in_l24(&lattice_point(&v)), "{bits}-bit word {msg:#x} is not a Leech point");
        assert_eq!(decode(&v, q), msg, "{bits}-bit noiseless round trip");

        // Uniform noise in [-200, 200]^24 has norm at most 200 * sqrt(24) = 980, inside the
        // packing radius (q / 8) * sqrt(32) / 2 = 1177, so nearest-point decoding must succeed.
        let mut noisy = [0i16; 24];
        for i in 0..24 {
            let e = (rng.next() % 401) as i64 - 200;
            noisy[i] = (v[i] as i64 + e).rem_euclid(q) as i16;
        }
        assert_eq!(decode(&noisy, q), msg, "{bits}-bit noisy round trip #{trial}");
    }
}

#[test]
fn word_32bit_roundtrip() {
    check_word(32, encode_32bit_q8, decode_32bit_q8_simd);
}

#[test]
fn word_26bit_roundtrip() {
    check_word(26, encode_26bit_q8, decode_26bit_q8_simd);
}

#[test]
fn key_8blocks_roundtrip() {
    let mut rng = Rng(0x8B10C);
    for _ in 0..200 {
        let key: [u8; 32] = std::array::from_fn(|_| rng.next() as u8);
        let v = encode_256bit_8blocks_q8(&key, MLKEM_Q);
        assert_eq!(decode_256bit_8blocks_q8_simd(&v, MLKEM_Q), key);
    }
}
