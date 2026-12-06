use argon2::{Algorithm, Argon2, Params, Version};
use blake2::{
    Blake2b, Digest,
    digest::consts::{U16, U32},
};
use zeroize::Zeroizing;

use crate::encoding::{b64, is_js_whitespace, unb64};
use crate::error::{Error, Result};
use crate::secret::SecretKey;
use crate::wrap::{unwrap_key, wrap_key};

// Frozen domain-separation strings. Changing any of these invalidates every
// existing account, so they are versioned rather than edited.
const VAULT_SALT_DOMAIN: &str = "krypta-vault-salt-v1";
const RECOVERY_SALT_DOMAIN: &str = "krypta-recovery-salt-v1";
const AUTH_VERIFIER_DOMAIN: &str = "krypta-auth-verifier-v1";
const RECOVERY_VERIFIER_DOMAIN: &str = "krypta-recovery-verifier-v1";

// Argon2id at the same MODERATE cost the TypeScript uses (libsodium's
// crypto_pwhash_OPSLIMIT_MODERATE and MEMLIMIT_MODERATE): 256 MiB, 3 passes.
const ARGON2_MEMORY_KIB: u32 = 262_144;
const ARGON2_PASSES: u32 = 3;
const ARGON2_PARALLELISM: u32 = 1;

/// Equal to JavaScript's `email.trim().toLowerCase()`.
pub fn canonical_email(email: &str) -> String {
    email.trim_matches(is_js_whitespace).to_lowercase()
}

/// Salts are derived from the email rather than stored at random: a salt only
/// has to be unique per user, and a lookup endpoint would be an
/// account-enumeration oracle.
fn derive_salt(domain: &str, email: &str) -> String {
    derive_text_salt(domain, &canonical_email(email))
}

/// An Argon2id salt for `derive_unlock_key`: BLAKE2b-128 over a domain string
/// then the text's UTF-8 bytes, as base64. The text is used exactly as given;
/// a caller that wants it normalised does so first, as the account salts
/// canonicalise the email. Public so a product crate can derive a salt for its
/// own password without a hash crate of its own.
pub fn derive_text_salt(domain: &str, text: &str) -> String {
    let mut hasher = Blake2b::<U16>::new();
    hasher.update(domain.as_bytes());
    hasher.update(text.as_bytes());
    b64(&hasher.finalize())
}

pub fn derive_vault_salt(email: &str) -> String {
    derive_salt(VAULT_SALT_DOMAIN, email)
}

pub fn derive_recovery_salt(email: &str) -> String {
    derive_salt(RECOVERY_SALT_DOMAIN, email)
}

/// Argon2id over a human secret. The salt is base64url, as the derive_*_salt
/// functions return it.
pub fn derive_unlock_key(secret: &str, salt_base64: &str) -> Result<SecretKey> {
    let salt = unb64(salt_base64)?;
    // libsodium requires exactly 16 bytes; the argon2 crate would accept 8 or more.
    if salt.len() != 16 {
        return Err(Error::InvalidInput);
    }
    let params = Params::new(
        ARGON2_MEMORY_KIB,
        ARGON2_PASSES,
        ARGON2_PARALLELISM,
        Some(32),
    )
    .map_err(|_| Error::InvalidInput)?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut out = Zeroizing::new([0u8; 32]);
    argon2
        .hash_password_into(secret.as_bytes(), &salt, out.as_mut_slice())
        .map_err(|_| Error::InvalidInput)?;
    Ok(SecretKey::from_bytes(*out))
}

/// One-way: the server authenticates against this, so a logged request body
/// or a database dump yields nothing that opens a wrapper. BLAKE2b-256 over a
/// domain string then the unlock key's bytes, as base64. Public so a product
/// crate can derive a verifier under its own domain without holding the bytes
/// of the key.
pub fn derive_verifier(domain: &str, unlock_key: &SecretKey) -> String {
    let mut hasher = Blake2b::<U32>::new();
    hasher.update(domain.as_bytes());
    hasher.update(unlock_key.as_bytes());
    b64(&hasher.finalize())
}

pub fn derive_auth_verifier(unlock_key: &SecretKey) -> String {
    derive_verifier(AUTH_VERIFIER_DOMAIN, unlock_key)
}

pub fn derive_recovery_verifier(unlock_key: &SecretKey) -> String {
    derive_verifier(RECOVERY_VERIFIER_DOMAIN, unlock_key)
}

pub fn generate_account_key() -> SecretKey {
    SecretKey::generate()
}

pub fn wrap_account_key(account_key: &SecretKey, unlock_key: &SecretKey) -> String {
    wrap_key(account_key, unlock_key)
}

pub fn unwrap_account_key(wrapped: &str, unlock_key: &SecretKey) -> Result<SecretKey> {
    unwrap_key(wrapped, unlock_key)
}
