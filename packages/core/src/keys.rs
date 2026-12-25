//! Key generation, and the derivations and keyed hashes a product builds its
//! own keys from (the forms ones are in krypta-forms-core's keys.rs).

use blake2::{
    Blake2b, Blake2bMac, Digest,
    digest::{KeyInit, Mac, consts::U32},
};
use kem::{Decapsulator, KeyExport};
use subtle::ConstantTimeEq;
use x_wing::DecapsulationKey;

use crate::encoding::{b64, unb64};
use crate::error::Result;
use crate::secret::SecretKey;

/// A hybrid X-Wing keypair. The private half is the 32-byte root seed.
pub struct SealKeyPair {
    pub public_key: String,
    pub private_key: SecretKey,
}

pub fn generate_symmetric_key() -> SecretKey {
    SecretKey::generate()
}

pub fn generate_seal_key_pair() -> SealKeyPair {
    let private_key = SecretKey::generate();
    SealKeyPair {
        public_key: seal_public_key_from_private(&private_key),
        private_key,
    }
}

/// The public half of a seal keypair, recomputed from its private half, so a
/// member can know the true key without trusting the copy the server serves.
pub fn seal_public_key_from_private(private_key: &SecretKey) -> String {
    let decapsulation_key = DecapsulationKey::from(*private_key.as_bytes());
    b64(decapsulation_key.encapsulation_key().to_bytes().as_ref())
}

/// A key derived from another under a domain string: BLAKE2b-256 over the
/// domain then the key's bytes. Public so a product crate can derive its own
/// keys without ever holding the bytes of the key it derives from.
pub fn derive_subkey(domain: &str, key: &SecretKey) -> SecretKey {
    domain_hash(domain, key.as_bytes())
}

/// BLAKE2b-256 over a domain string and a secret, the one-hash derivation.
pub(crate) fn domain_hash(domain: &str, secret: &[u8]) -> SecretKey {
    let mut hasher = Blake2b::<U32>::new();
    hasher.update(domain.as_bytes());
    hasher.update(secret);
    SecretKey::from_bytes(hasher.finalize().into())
}

/// Keyed BLAKE2b-256, equal to libsodium's `crypto_generichash(32, message, key)`,
/// as base64.
pub fn keyed_tag(key: &SecretKey, message: &str) -> String {
    let mut mac = <Blake2bMac<U32> as KeyInit>::new_from_slice(key.as_bytes())
        .expect("a 32-byte key is valid for BLAKE2b");
    mac.update(message.as_bytes());
    b64(&mac.finalize().into_bytes())
}

/// Unkeyed BLAKE2b-256 over a domain string then base64-decoded data, as
/// base64: a commitment to public data.
pub fn domain_digest(domain: &str, data: &str) -> Result<String> {
    let data = unb64(data)?;
    let mut hasher = Blake2b::<U32>::new();
    hasher.update(domain.as_bytes());
    hasher.update(&data);
    Ok(b64(&hasher.finalize()))
}

/// Constant-time comparison of an expected base64 value against a stored one.
/// Anything that does not decode matches nothing.
pub fn tags_match(expected: &str, stored: &str) -> bool {
    let (Ok(expected), Ok(stored)) = (unb64(expected), unb64(stored)) else {
        return false;
    };
    expected.len() == stored.len() && bool::from(expected.ct_eq(&stored))
}
