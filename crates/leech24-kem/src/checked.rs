//! Checked key import and OS-randomized operations.
use crate::{kem, KemVariant, DK_BYTES, EK_BYTES};
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Error {
    Length { expected: usize, actual: usize },
    NonCanonicalKey,
    KeyHashMismatch,
    Randomness,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Length { expected, actual } => {
                write!(f, "expected {expected} bytes, received {actual}")
            }
            Self::NonCanonicalKey => f.write_str("noncanonical key coefficient"),
            Self::KeyHashMismatch => f.write_str("embedded public key hash mismatch"),
            Self::Randomness => f.write_str("OS randomness unavailable"),
        }
    }
}
impl std::error::Error for Error {}

pub struct EncapsulationKey([u8; EK_BYTES]);
pub struct DecapsulationKey(Zeroizing<[u8; DK_BYTES]>);
pub struct SharedSecret(Zeroizing<[u8; 32]>);
pub struct Ciphertext {
    variant: KemVariant,
    bytes: Vec<u8>,
}

fn array<const N: usize>(input: &[u8]) -> Result<&[u8; N], Error> {
    input.try_into().map_err(|_| Error::Length {
        expected: N,
        actual: input.len(),
    })
}

const POLYS: usize = 384 * kem::K;
fn canonical(bytes: &[u8]) -> Result<(), Error> {
    let mut invalid = 0u16;
    for b in bytes.chunks_exact(3) {
        let lo = u16::from(b[0]) | (u16::from(b[1] & 15) << 8);
        let hi = u16::from(b[1] >> 4) | (u16::from(b[2]) << 4);
        invalid |= (lo >= crate::ntt::Q as u16) as u16 | (hi >= crate::ntt::Q as u16) as u16;
    }
    if invalid != 0 {
        return Err(Error::NonCanonicalKey);
    }
    Ok(())
}
fn public(input: &[u8]) -> Result<&[u8; EK_BYTES], Error> {
    let key = array(input)?;
    canonical(&input[..POLYS])?;
    Ok(key)
}
fn private(input: &[u8]) -> Result<&[u8; DK_BYTES], Error> {
    let key = array(input)?;
    canonical(&input[..POLYS])?;
    let ek = public(&input[POLYS..POLYS + EK_BYTES])?;
    if !bool::from(
        kem::hash_h(ek)
            .as_slice()
            .ct_eq(&input[DK_BYTES - 64..DK_BYTES - 32]),
    ) {
        return Err(Error::KeyHashMismatch);
    }
    Ok(key)
}
fn length(v: KemVariant, input: &[u8]) -> Result<(), Error> {
    if input.len() != v.ct_bytes() {
        return Err(Error::Length {
            expected: v.ct_bytes(),
            actual: input.len(),
        });
    }
    Ok(())
}
fn random() -> Result<Zeroizing<[u8; 32]>, Error> {
    let mut seed = Zeroizing::new([0; 32]);
    getrandom::fill(&mut *seed).map_err(|_| Error::Randomness)?;
    Ok(seed)
}
pub fn generate_keypair() -> Result<(EncapsulationKey, DecapsulationKey), Error> {
    let d = random()?;
    let z = random()?;
    let (ek, dk) = kem::keygen(&d, &z);
    Ok((EncapsulationKey(ek), DecapsulationKey(Zeroizing::new(dk))))
}
impl EncapsulationKey {
    pub fn from_bytes(input: &[u8]) -> Result<Self, Error> {
        Ok(Self(*public(input)?))
    }
    pub fn as_bytes(&self) -> &[u8; EK_BYTES] {
        &self.0
    }
    pub fn encapsulate(&self, variant: KemVariant) -> Result<(SharedSecret, Ciphertext), Error> {
        let m = random()?;
        let (s, bytes) = kem::encaps(variant, &self.0, &m);
        Ok((
            SharedSecret(Zeroizing::new(s)),
            Ciphertext { variant, bytes },
        ))
    }
}
impl DecapsulationKey {
    pub fn from_bytes(input: &[u8]) -> Result<Self, Error> {
        Ok(Self(Zeroizing::new(*private(input)?)))
    }
    pub fn as_bytes(&self) -> &[u8; DK_BYTES] {
        &self.0
    }
    pub fn decapsulate(&self, ct: &Ciphertext) -> SharedSecret {
        SharedSecret(Zeroizing::new(kem::decaps(ct.variant, &self.0, &ct.bytes)))
    }
}
impl Ciphertext {
    pub fn from_bytes(variant: KemVariant, input: &[u8]) -> Result<Self, Error> {
        length(variant, input)?;
        Ok(Self {
            variant,
            bytes: input.to_vec(),
        })
    }
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }
    pub fn variant(&self) -> KemVariant {
        self.variant
    }
}
impl SharedSecret {
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

/// Reproducible test and benchmark interface. Callers own and must erase raw secrets.
pub mod deterministic {
    use super::*;
    pub use crate::kem::keygen;
    pub fn encaps(v: KemVariant, ek: &[u8], m: &[u8; 32]) -> Result<([u8; 32], Vec<u8>), Error> {
        Ok(kem::encaps(v, public(ek)?, m))
    }
    pub fn decaps(v: KemVariant, dk: &[u8], ct: &[u8]) -> Result<[u8; 32], Error> {
        length(v, ct)?;
        Ok(kem::decaps(v, private(dk)?, ct))
    }
}
