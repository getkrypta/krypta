//! The check value a respondent's browser derives from a form's access
//! password. The server only ever receives this value and Argon2-hashes it, so
//! it never holds the password itself, as with the account's auth verifier.

use krypta_core::{Result, derive_text_salt, derive_unlock_key, derive_verifier};

// Frozen, both of them. Every password-protected form's stored hash is of a
// verifier derived under these strings: changing either one locks every
// password-protected form until its owner sets the password again.
const FORM_ACCESS_SALT_DOMAIN: &str = "krypta-form-access-salt-v1";
const FORM_ACCESS_VERIFIER_DOMAIN: &str = "krypta-form-access-verifier-v1";

/// The Argon2id salt for a form's access password: BLAKE2b-128 over the
/// domain string then the form id, as base64. Derived rather than stored, so
/// a respondent needs nothing from the server to compute it.
pub fn derive_form_access_salt(form_id: &str) -> String {
    derive_text_salt(FORM_ACCESS_SALT_DOMAIN, form_id)
}

/// Argon2id over the password exactly as typed (no trimming or case folding),
/// at the account parameters, then BLAKE2b-256 under the verifier domain.
pub fn derive_form_access_verifier(form_id: &str, password: &str) -> Result<String> {
    let key = derive_unlock_key(password, &derive_form_access_salt(form_id))?;
    Ok(derive_verifier(FORM_ACCESS_VERIFIER_DOMAIN, &key))
}
