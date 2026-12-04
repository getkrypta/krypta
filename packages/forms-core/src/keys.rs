//! The keys and keyed hashes that bind a form's keys to its schema, its link,
//! its members and their accounts. Built on krypta-core's derivations, so
//! this crate never holds the raw bytes of a key.

use krypta_core::{
    Result, SecretKey, canonical_email, derive_subkey, domain_digest, keyed_tag,
    seal_public_key_from_private, tags_match,
};
use zeroize::Zeroizing;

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

/// Binds a form's public key into its encrypted schema.
pub fn form_key_commitment(public_key: &str) -> Result<String> {
    domain_digest(FORM_KEY_COMMITMENT_DOMAIN, public_key)
}

/// Whether a served public key is the one a schema committed to.
pub fn matches_form_key_commitment(public_key: &str, commitment: &str) -> bool {
    form_key_commitment(public_key).is_ok_and(|expected| tags_match(&expected, commitment))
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
    derive_subkey(QUIZ_KEY_DOMAIN, form_private_key)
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
    let key = derive_subkey(MEMBER_APPROVAL_KEY_DOMAIN, form_private_key);
    keyed_tag(&key, &member_approval_message(form_id, email))
}

pub fn matches_member_approval_tag(
    tag: &str,
    form_private_key: &SecretKey,
    form_id: &str,
    email: &str,
) -> bool {
    tags_match(&member_approval_tag(form_private_key, form_id, email), tag)
}

/// A member's own record of which key a shared form seals to, keyed from their
/// account key.
pub fn form_key_pin(account_key: &SecretKey, form_id: &str, key_fingerprint: &str) -> String {
    let key = derive_subkey(FORM_KEY_PIN_KEY_DOMAIN, account_key);
    keyed_tag(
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
    tags_match(&form_key_pin(account_key, form_id, key_fingerprint), pin)
}
