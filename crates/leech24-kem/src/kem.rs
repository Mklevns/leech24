//! FIPS 203 ML-KEM-768 + LEECH-24-768 (experimental FO) KEM wrapper.
//!
//! All three variants share the exact same `k = 3`, `n = 256`, `q = 3329`, `eta1 = eta2 = 2`
//! Module-LWE instance and 1,184-byte public key:
//! - `MlKem768Baseline` : `(d_u = 10, d_v = 4)`, full `v_{0..255}` -> **1,088 B** ciphertext.
//! - `Leech24_768A`    : `(d_u = 9,  d_v = 5)`, truncated `v_{0..191}` (`8 x Lambda_24`) -> **984 B** (-9.6%).
//! - `Leech24_768B`    : `(d_u = 9,  d_v = 5)`, truncated `v_{0..239}` (`10 x Lambda_24`) -> **1,014 B** (-6.8%).
//!
//! Domain separation: the Leech variants append an ASCII label to the inputs of `G`
//! in key generation (`G(d || k || label)`) and encapsulation (`G(m || H(ek) || label)`),
//! and insert it into `J` (`J(z || label || c)`). The baseline label is empty, so its
//! hashes are exactly those of FIPS 203. One seed therefore gives an unrelated key pair
//! per variant, and one message gives unrelated coins and shared secrets per variant.

use leech24_core::MLKEM_Q;
use crate::q8_codec::{
    decode_256bit_10blocks_q8_simd, decode_256bit_8blocks_q8_simd, encode_256bit_10blocks_q8,
    encode_256bit_8blocks_q8,
};
use sha3::digest::{ExtendableOutput, Update, XofReader};
use sha3::{Digest, Sha3_256, Sha3_512, Shake256};
use subtle::{ConditionallySelectable, ConstantTimeEq};

use crate::ntt::{basemul, intt, ntt, poly_add_assign, poly_sub};
use crate::poly::{byte_decode_d, byte_encode_d, compress_d, decompress_d, sample_cbd2, sample_ntt};

pub const K: usize = 3;
pub const EK_BYTES: usize = 384 * K + 32; // 1,184 B
pub const DK_BYTES: usize = 384 * K + EK_BYTES + 32 + 32; // 2,400 B

/// Supported ML-KEM-768 / LEECH-24-768 parameter sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KemVariant {
    /// Standard FIPS 203 ML-KEM-768: `(d_u = 10, d_v = 4)`, 1,088 B ciphertext.
    MlKem768Baseline,
    /// LEECH-24-768-A: `(d_u = 9, d_v = 5)`, truncated `v_{0..191}` (`8 x Lambda_24`, 32 bits per
    /// block), 984 B ciphertext (-9.6%).
    Leech24_768A,
    /// LEECH-24-768-B: `(d_u = 9, d_v = 5)`, truncated `v_{0..239}` (`10 x Lambda_24`), 1,014 B ciphertext (-6.8%).
    Leech24_768B,
}

impl KemVariant {
    pub const fn name(self) -> &'static str {
        match self {
            KemVariant::MlKem768Baseline => "FIPS 203 ML-KEM-768 (Baseline)",
            KemVariant::Leech24_768A => "LEECH-24-768-A (du=9, dv=5)",
            KemVariant::Leech24_768B => "LEECH-24-768-B (du=9, dv=5)",
        }
    }

    pub const fn du(self) -> usize {
        match self {
            KemVariant::MlKem768Baseline => 10,
            KemVariant::Leech24_768A | KemVariant::Leech24_768B => 9,
        }
    }

    pub const fn dv(self) -> usize {
        match self {
            KemVariant::MlKem768Baseline => 4,
            KemVariant::Leech24_768A | KemVariant::Leech24_768B => 5,
        }
    }

    pub const fn v_coeffs(self) -> usize {
        match self {
            KemVariant::MlKem768Baseline => 256,
            KemVariant::Leech24_768A => 192,
            KemVariant::Leech24_768B => 240,
        }
    }

    pub const fn ct_bytes(self) -> usize {
        (K * 256 * self.du()) / 8 + (self.v_coeffs() * self.dv()) / 8
    }

    pub const fn pk_bytes(self) -> usize {
        EK_BYTES
    }

    /// Domain-separation label for the key-generation `G`, encapsulation `G` and `J` inputs. Empty for the FIPS 203
    /// baseline; distinct, fixed ASCII strings for the experimental variants.
    pub const fn domain_label(self) -> &'static [u8] {
        match self {
            KemVariant::MlKem768Baseline => b"",
            KemVariant::Leech24_768A => b"LEECH24-768-A",
            KemVariant::Leech24_768B => b"LEECH24-768-B",
        }
    }
}

pub(crate) fn hash_h(input: &[u8]) -> [u8; 32] {
    let mut h = Sha3_256::new();
    Digest::update(&mut h, input);
    h.finalize().into()
}

fn hash_g(a: &[u8], b: &[u8], label: &[u8]) -> ([u8; 32], [u8; 32]) {
    let mut h = Sha3_512::new();
    Digest::update(&mut h, a);
    Digest::update(&mut h, b);
    Digest::update(&mut h, label);
    let out: [u8; 64] = h.finalize().into();
    let mut k_bar = [0u8; 32];
    let mut r = [0u8; 32];
    k_bar.copy_from_slice(&out[0..32]);
    r.copy_from_slice(&out[32..64]);
    (k_bar, r)
}

fn hash_j(z: &[u8; 32], label: &[u8], ct: &[u8]) -> [u8; 32] {
    let mut hasher = Shake256::default();
    hasher.update(z);
    hasher.update(label);
    hasher.update(ct);
    let mut out = [0u8; 32];
    hasher.finalize_xof().read(&mut out);
    out
}

fn encode_polyvec_12(v: &[[i16; 256]; K], out: &mut [u8]) {
    let mut buf = [0u16; 256];
    for i in 0..K {
        for j in 0..256 {
            buf[j] = v[i][j] as u16;
        }
        byte_encode_d(&buf, 12, &mut out[i * 384..(i + 1) * 384]);
    }
}

fn decode_polyvec_12(bytes: &[u8]) -> [[i16; 256]; K] {
    let mut v = [[0i16; 256]; K];
    let mut buf = [0u16; 256];
    for i in 0..K {
        byte_decode_d(&bytes[i * 384..(i + 1) * 384], 12, &mut buf);
        for j in 0..256 {
            v[i][j] = buf[j] as i16;
        }
    }
    v
}

/// Generates a keypair `(ek, dk)` for `variant` from 64 bytes of randomness `(d, z)`.
///
/// The variant's domain label enters `G(d || k || label)`, so one seed gives unrelated
/// keys per variant. The baseline label is empty (FIPS 203 `ML-KEM.KeyGen_internal`).
pub fn keygen(variant: KemVariant, d: &[u8; 32], z: &[u8; 32]) -> ([u8; EK_BYTES], [u8; DK_BYTES]) {
    let (rho, sigma) = hash_g(d, &[K as u8], variant.domain_label());

    let mut a_hat = [[[0i16; 256]; K]; K];
    for i in 0..K {
        for j in 0..K {
            a_hat[i][j] = sample_ntt(&rho, j as u8, i as u8);
        }
    }

    let mut s_hat = [[0i16; 256]; K];
    let mut e_hat = [[0i16; 256]; K];
    let mut nonce = 0u8;
    for i in 0..K {
        s_hat[i] = sample_cbd2(&sigma, nonce);
        ntt(&mut s_hat[i]);
        nonce += 1;
    }
    for i in 0..K {
        e_hat[i] = sample_cbd2(&sigma, nonce);
        ntt(&mut e_hat[i]);
        nonce += 1;
    }

    let mut t_hat = [[0i16; 256]; K];
    for i in 0..K {
        let mut acc = e_hat[i];
        for j in 0..K {
            let prod = basemul(&a_hat[i][j], &s_hat[j]);
            poly_add_assign(&mut acc, &prod);
        }
        t_hat[i] = acc;
    }

    let mut ek = [0u8; EK_BYTES];
    encode_polyvec_12(&t_hat, &mut ek[0..384 * K]);
    ek[384 * K..EK_BYTES].copy_from_slice(&rho);

    let mut dk = [0u8; DK_BYTES];
    encode_polyvec_12(&s_hat, &mut dk[0..384 * K]);
    dk[384 * K..384 * K + EK_BYTES].copy_from_slice(&ek);
    let h_ek = hash_h(&ek);
    dk[384 * K + EK_BYTES..384 * K + EK_BYTES + 32].copy_from_slice(&h_ek);
    dk[384 * K + EK_BYTES + 32..DK_BYTES].copy_from_slice(z);

    (ek, dk)
}

/// Deterministic K-PKE encryption used inside `encaps` and `decaps` (FO re-encryption).
fn kpke_encrypt(variant: KemVariant, ek: &[u8; EK_BYTES], m: &[u8; 32], r_coins: &[u8; 32]) -> Vec<u8> {
    let t_hat = decode_polyvec_12(&ek[0..384 * K]);
    let mut rho = [0u8; 32];
    rho.copy_from_slice(&ek[384 * K..EK_BYTES]);

    let mut r_hat = [[0i16; 256]; K];
    let mut e1 = [[0i16; 256]; K];
    let mut nonce = 0u8;
    for i in 0..K {
        r_hat[i] = sample_cbd2(r_coins, nonce);
        ntt(&mut r_hat[i]);
        nonce += 1;
    }
    for i in 0..K {
        e1[i] = sample_cbd2(r_coins, nonce);
        nonce += 1;
    }
    let e2 = sample_cbd2(r_coins, nonce);

    // u = INTT(A^T * r_hat) + e1
    let mut u = [[0i16; 256]; K];
    for i in 0..K {
        let mut acc = [0i16; 256];
        for j in 0..K {
            let a_ji = sample_ntt(&rho, i as u8, j as u8);
            let prod = basemul(&a_ji, &r_hat[j]);
            poly_add_assign(&mut acc, &prod);
        }
        intt(&mut acc);
        poly_add_assign(&mut acc, &e1[i]);
        u[i] = acc;
    }

    // v = INTT(t_hat^T * r_hat) + e2 + Encode(m)
    let mut v = [0i16; 256];
    for j in 0..K {
        let prod = basemul(&t_hat[j], &r_hat[j]);
        poly_add_assign(&mut v, &prod);
    }
    intt(&mut v);
    poly_add_assign(&mut v, &e2);

    match variant {
        KemVariant::MlKem768Baseline => {
            let mut m_poly = [0i16; 256];
            for i in 0..256 {
                let bit = ((m[i >> 3] >> (i & 7)) & 1) as u16;
                m_poly[i] = decompress_d(bit, 1);
            }
            poly_add_assign(&mut v, &m_poly);
        }
        KemVariant::Leech24_768A => {
            let encoded = encode_256bit_8blocks_q8(m, MLKEM_Q);
            let mut m_poly = [0i16; 256];
            m_poly[0..192].copy_from_slice(&encoded);
            poly_add_assign(&mut v, &m_poly);
        }
        KemVariant::Leech24_768B => {
            let encoded = encode_256bit_10blocks_q8(m, MLKEM_Q);
            let mut m_poly = [0i16; 256];
            m_poly[0..240].copy_from_slice(&encoded);
            poly_add_assign(&mut v, &m_poly);
        }
    }

    // Serialize compressed u (256 coeffs * K * du bits) and v (v_coeffs * dv bits)
    let du = variant.du();
    let dv = variant.dv();
    let u_stride = (256 * du) / 8;
    let v_len = variant.v_coeffs();
    let mut ct = vec![0u8; variant.ct_bytes()];

    let mut u_comp = [0u16; 256];
    for i in 0..K {
        for j in 0..256 {
            u_comp[j] = compress_d(u[i][j], du as u32);
        }
        byte_encode_d(&u_comp, du, &mut ct[i * u_stride..(i + 1) * u_stride]);
    }

    let mut v_comp = [0u16; 256];
    for j in 0..v_len {
        v_comp[j] = compress_d(v[j], dv as u32);
    }
    byte_encode_d(&v_comp[0..v_len], dv, &mut ct[K * u_stride..]);

    ct
}

/// K-PKE decryption recovering the 32-byte message `m'`.
fn kpke_decrypt(variant: KemVariant, dk: &[u8; DK_BYTES], ct: &[u8]) -> [u8; 32] {
    let du = variant.du();
    let dv = variant.dv();
    let u_stride = (256 * du) / 8;
    let v_len = variant.v_coeffs();

    let mut u_hat = [[0i16; 256]; K];
    let mut u_comp = [0u16; 256];
    for i in 0..K {
        byte_decode_d(&ct[i * u_stride..(i + 1) * u_stride], du, &mut u_comp);
        for j in 0..256 {
            u_hat[i][j] = decompress_d(u_comp[j], du as u32);
        }
        ntt(&mut u_hat[i]);
    }

    let mut v_comp = [0u16; 256];
    byte_decode_d(&ct[K * u_stride..], dv, &mut v_comp[0..v_len]);
    let mut v = [0i16; 256];
    for j in 0..v_len {
        v[j] = decompress_d(v_comp[j], dv as u32);
    }

    let s_hat = decode_polyvec_12(&dk[0..384 * K]);
    let mut su = [0i16; 256];
    for i in 0..K {
        let prod = basemul(&s_hat[i], &u_hat[i]);
        poly_add_assign(&mut su, &prod);
    }
    intt(&mut su);

    let w = poly_sub(&v, &su);

    match variant {
        KemVariant::MlKem768Baseline => {
            let mut m = [0u8; 32];
            for i in 0..256 {
                let bit = compress_d(w[i], 1) as u8;
                m[i >> 3] |= bit << (i & 7);
            }
            m
        }
        KemVariant::Leech24_768A => {
            let mut w192 = [0i16; 192];
            w192.copy_from_slice(&w[0..192]);
            decode_256bit_8blocks_q8_simd(&w192, MLKEM_Q)
        }
        KemVariant::Leech24_768B => {
            let mut w240 = [0i16; 240];
            w240.copy_from_slice(&w[0..240]);
            decode_256bit_10blocks_q8_simd(&w240, MLKEM_Q)
        }
    }
}

/// Experimental FO Encapsulation: returns `(shared_secret, ciphertext)`.
pub fn encaps(variant: KemVariant, ek: &[u8; EK_BYTES], m: &[u8; 32]) -> ([u8; 32], Vec<u8>) {
    let h_ek = hash_h(ek);
    let (k_shared, r_coins) = hash_g(m, &h_ek, variant.domain_label());
    let ct = kpke_encrypt(variant, ek, m, &r_coins);
    (k_shared, ct)
}

/// Experimental FO Decapsulation with ciphertext comparison and implicit rejection.
pub fn decaps(variant: KemVariant, dk: &[u8; DK_BYTES], ct: &[u8]) -> [u8; 32] {

    let mut ek = [0u8; EK_BYTES];
    ek.copy_from_slice(&dk[384 * K..384 * K + EK_BYTES]);
    let mut h_ek = [0u8; 32];
    h_ek.copy_from_slice(&dk[384 * K + EK_BYTES..384 * K + EK_BYTES + 32]);
    let mut z = [0u8; 32];
    z.copy_from_slice(&dk[384 * K + EK_BYTES + 32..DK_BYTES]);

    let m_prime = kpke_decrypt(variant, dk, ct);
    let (k_prime, r_prime) = hash_g(&m_prime, &h_ek, variant.domain_label());
    let k_bar = hash_j(&z, variant.domain_label(), ct);
    let ct_prime = kpke_encrypt(variant, &ek, &m_prime, &r_prime);

    // Constant-time equality check & selection (implicit rejection on mismatch)
    let valid = ct.ct_eq(ct_prime.as_slice());
    let mut out = [0u8; 32];
    for i in 0..32 {
        out[i] = u8::conditional_select(&k_bar[i], &k_prime[i], valid);
    }
    out
}
