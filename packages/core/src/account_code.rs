//! The code of an account that has no email: it replaces both the password and
//! the recovery code, and is written exactly as a recovery code is.

use zeroize::Zeroizing;

use crate::error::Result;
use crate::keys::domain_hash;
use crate::recovery::{generate_recovery_code, normalize_recovery_code};
use crate::secret::SecretKey;

// Frozen domain-separation strings. Changing either locks every private
// account out: the first finds the account, the second opens its account key.
const CODE_VERIFIER_DOMAIN: &str = "krypta-code-verifier-v1";
const CODE_UNLOCK_DOMAIN: &str = "krypta-code-unlock-v1";

/// 160 random bits as 32 base32 characters in dashed groups of four.
pub fn generate_account_code() -> Zeroizing<String> {
    generate_recovery_code()
}

/// The 32 characters both derivations hash, without the grouping.
pub fn normalize_account_code(input: &str) -> Result<String> {
    normalize_recovery_code(input)
}

/// No Argon2, on purpose: it makes a guessable password expensive to guess,
/// and a uniform 160-bit code cannot be guessed at any speed.
fn hash_code(domain: &str, code: &str) -> Result<SecretKey> {
    let normalized = Zeroizing::new(normalize_account_code(code)?);
    Ok(domain_hash(domain, normalized.as_bytes()))
}

/// What the server finds and proves the account by, as base64. It opens
/// nothing.
pub fn derive_code_verifier(code: &str) -> Result<String> {
    Ok(hash_code(CODE_VERIFIER_DOMAIN, code)?
        .to_base64()
        .to_string())
}

/// The key that wraps the account key. It never leaves the client.
pub fn derive_code_unlock_key(code: &str) -> Result<SecretKey> {
    hash_code(CODE_UNLOCK_DOMAIN, code)
}
