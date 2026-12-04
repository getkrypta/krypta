use zeroize::Zeroizing;

use crate::account_key::{derive_recovery_salt, derive_unlock_key};
use crate::base32::{encode_base32, normalize_base32};
use crate::error::{Error, Result};
use crate::secret::SecretKey;

// 20 bytes is 160 bits and encodes to exactly 32 base32 characters.
const RECOVERY_CODE_BYTES: usize = 20;
const RECOVERY_CODE_LENGTH: usize = 32;
const GROUP_SIZE: usize = 4;

// Frozen domain-separation string: changing it locks every account out of
// its vault recovery code.
const RECOVERY_UNLOCK_DOMAIN: &str = "krypta-recovery-unlock-v1";

pub fn generate_recovery_code() -> Zeroizing<String> {
    let mut bytes = Zeroizing::new([0u8; RECOVERY_CODE_BYTES]);
    getrandom::fill(bytes.as_mut_slice()).expect("the OS random source is available");
    let encoded = Zeroizing::new(encode_base32(bytes.as_slice()));
    let mut grouped =
        String::with_capacity(RECOVERY_CODE_LENGTH + RECOVERY_CODE_LENGTH / GROUP_SIZE);
    for (i, c) in encoded.chars().enumerate() {
        if i > 0 && i % GROUP_SIZE == 0 {
            grouped.push('-');
        }
        grouped.push(c);
    }
    Zeroizing::new(grouped)
}

pub fn normalize_recovery_code(input: &str) -> Result<String> {
    let normalized = normalize_base32(input);
    if normalized.chars().count() != RECOVERY_CODE_LENGTH {
        return Err(Error::InvalidInput);
    }
    Ok(normalized)
}

pub fn derive_recovery_unlock_key(code: &str, email: &str) -> Result<SecretKey> {
    let normalized = Zeroizing::new(normalize_recovery_code(code)?);
    let secret = Zeroizing::new(format!("{RECOVERY_UNLOCK_DOMAIN}{}", normalized.as_str()));
    derive_unlock_key(&secret, &derive_recovery_salt(email))
}
