//! Key generation and the keyed hashes that bind form keys to the people and
//! devices that hold them.

use blake2::{
    Blake2b, Blake2bMac, Digest,
    digest::{KeyInit, Mac, consts::U32},
};
use kem::{Decapsulator, KeyExport};
use subtle::ConstantTimeEq;
use x_wing::DecapsulationKey;
use zeroize::Zeroizing;

use crate::account_key::canonical_email;
use crate::encoding::{b64, unb64};
use crate::error::Result;
use crate::secret::SecretKey;

// Frozen. A schema written with a commitment carries a hash under this string.
const FORM_KEY_COMMITMENT_DOMAIN: &str = "krypta-form-public-key-commitment-v1";
// Frozen. Every answer key and grade blob is encrypted under a key derived
// with this string.
const QUIZ_KEY_DOMAIN: &str = "krypta:quiz-key:v1";
// Frozen, both of them: approval tags are keyed with the first and computed
// over a message beginning with the second.
const MEMBER_APPROVAL_KEY_DOMAIN: &str = "krypta:member-approval-key:v1";
const MEMBER_APPROVAL_MESSAGE_DOMAIN: &str = "krypta:member-approval:v1";
// Frozen, both of them, as above, for the pin a member's browser writes.
const FORM_KEY_PIN_KEY_DOMAIN: &str = "krypta:form-key-pin-key:v1";
const FORM_KEY_PIN_MESSAGE_DOMAIN: &str = "krypta:form-key-pin:v1";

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

/// BLAKE2b-256 over a domain string and a secret, the one-hash derivation.
fn domain_hash(domain: &str, secret: &[u8]) -> SecretKey {
    let mut hasher = Blake2b::<U32>::new();
    hasher.update(domain.as_bytes());
    hasher.update(secret);
    SecretKey::from_bytes(hasher.finalize().into())
}

/// Keyed BLAKE2b-256, equal to libsodium's `crypto_generichash(32, message, key)`.
fn keyed_hash(key: &SecretKey, message: &str) -> String {
    let mut mac = <Blake2bMac<U32> as KeyInit>::new_from_slice(key.as_bytes())
        .expect("a 32-byte key is valid for BLAKE2b");
    mac.update(message.as_bytes());
    b64(&mac.finalize().into_bytes())
}

/// Binds a form's public key into its encrypted schema.
pub fn form_key_commitment(public_key: &str) -> Result<String> {
    let public = unb64(public_key)?;
    let mut hasher = Blake2b::<U32>::new();
    hasher.update(FORM_KEY_COMMITMENT_DOMAIN.as_bytes());
    hasher.update(&public);
    Ok(b64(&hasher.finalize()))
}

/// Whether a served public key is the one a schema committed to.
pub fn matches_form_key_commitment(public_key: &str, commitment: &str) -> bool {
    matches_tag(form_key_commitment(public_key), commitment)
}

/// The fingerprint a share link carries: the commitment of the key the member's
/// own private key derives, never of the served one.
pub fn form_key_fingerprint(form_private_key: &SecretKey) -> String {
    form_key_commitment(&seal_public_key_from_private(form_private_key))
        .expect("a derived public key is valid base64")
}

/// The key a form's answer key and manual grades are encrypted under. Not the
/// form data key, which every respondent holds.
pub fn derive_quiz_key(form_private_key: &SecretKey) -> SecretKey {
    domain_hash(QUIZ_KEY_DOMAIN, form_private_key.as_bytes())
}

fn member_approval_message(form_id: &str, email: &str) -> Zeroizing<String> {
    Zeroizing::new(format!(
        "{MEMBER_APPROVAL_MESSAGE_DOMAIN}\0{form_id}\0{}",
        canonical_email(email)
    ))
}

/// The owner's statement that an address was invited to a form, keyed from the
/// form private key, which no respondent and no server holds.
pub fn member_approval_tag(form_private_key: &SecretKey, form_id: &str, email: &str) -> String {
    let key = domain_hash(MEMBER_APPROVAL_KEY_DOMAIN, form_private_key.as_bytes());
    keyed_hash(&key, &member_approval_message(form_id, email))
}

pub fn matches_member_approval_tag(
    tag: &str,
    form_private_key: &SecretKey,
    form_id: &str,
    email: &str,
) -> bool {
    matches_tag(
        Ok(member_approval_tag(form_private_key, form_id, email)),
        tag,
    )
}

/// A member's own record of which key a shared form seals to, keyed from their
/// account key.
pub fn form_key_pin(account_key: &SecretKey, form_id: &str, key_fingerprint: &str) -> String {
    let key = domain_hash(FORM_KEY_PIN_KEY_DOMAIN, account_key.as_bytes());
    keyed_hash(
        &key,
        &format!("{FORM_KEY_PIN_MESSAGE_DOMAIN}\0{form_id}\0{key_fingerprint}"),
    )
}

pub fn matches_form_key_pin(
    pin: &str,
    account_key: &SecretKey,
    form_id: &str,
    key_fingerprint: &str,
) -> bool {
    matches_tag(Ok(form_key_pin(account_key, form_id, key_fingerprint)), pin)
}

/// Constant-time comparison of an expected value against a stored one. Anything
/// that does not decode matches nothing.
fn matches_tag(expected: Result<String>, stored: &str) -> bool {
    let (Ok(expected), Ok(stored)) = (expected.and_then(|e| unb64(&e)), unb64(stored)) else {
        return false;
    };
    expected.len() == stored.len() && bool::from(expected.ct_eq(&stored))
}
