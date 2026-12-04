use zeroize::Zeroizing;

use crate::encoding::{b64, unb64};
use crate::error::{Error, Result};
use crate::secret::SecretKey;
use crate::symmetric::{secretbox_open, secretbox_seal};

/// `nonce(24) || secretbox(raw key)` under the master key, base64url.
pub fn wrap_key(raw: &SecretKey, master: &SecretKey) -> String {
    b64(&secretbox_seal(raw.as_bytes(), master))
}

pub fn unwrap_key(wrapped: &str, master: &SecretKey) -> Result<SecretKey> {
    let opened = Zeroizing::new(secretbox_open(&unb64(wrapped)?, master)?);
    let bytes: [u8; 32] = opened.as_slice().try_into().map_err(|_| Error::Malformed)?;
    Ok(SecretKey::from_bytes(bytes))
}
