use blake2::{Blake2b, Digest, digest::consts::U32};
use zeroize::Zeroize;

use crate::error::{Error, Result};
use crate::secret::SecretKey;
use crate::wrap::{unwrap_key, wrap_key};

// Frozen domain-separation strings: changing either one locks every enrolled
// passkey out of the vault, with no migration and no recovery path except the
// password wrapper.
const PASSKEY_PRF_SALT_DOMAIN: &str = "krypta-passkey-prf-v1";
const PASSKEY_UNLOCK_KEY_DOMAIN: &str = "krypta-passkey-unlock-v1";

const MIN_PRF_OUTPUT_BYTES: usize = 32;

/// The salt the authenticator evaluates. One constant for every user and
/// credential: the per-credential PRF secret already makes outputs distinct,
/// and a discoverable login has no email to derive a salt from.
pub fn passkey_prf_salt() -> [u8; 32] {
    Blake2b::<U32>::digest(PASSKEY_PRF_SALT_DOMAIN.as_bytes()).into()
}

/// A KDF over a uniform 256-bit hardware secret, so no Argon2id: stretching
/// buys nothing here and would delay every unlock.
pub fn derive_passkey_unlock_key(prf_output: &[u8]) -> Result<SecretKey> {
    if prf_output.len() < MIN_PRF_OUTPUT_BYTES {
        return Err(Error::InvalidInput);
    }
    let mut hasher = Blake2b::<U32>::new();
    hasher.update(PASSKEY_UNLOCK_KEY_DOMAIN.as_bytes());
    hasher.update(prf_output);
    let mut digest = hasher.finalize();
    let mut bytes = [0u8; 32];
    bytes.copy_from_slice(&digest);
    digest.as_mut_slice().zeroize();
    let key = SecretKey::from_bytes(bytes);
    bytes.zeroize();
    Ok(key)
}

pub fn wrap_account_key_for_passkey(account_key: &SecretKey, unlock_key: &SecretKey) -> String {
    wrap_key(account_key, unlock_key)
}

pub fn unwrap_account_key_for_passkey(wrapped: &str, unlock_key: &SecretKey) -> Result<SecretKey> {
    unwrap_key(wrapped, unlock_key)
}
