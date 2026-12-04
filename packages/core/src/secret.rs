use core::fmt;

use zeroize::Zeroizing;

use crate::encoding::{b64, unb64};
use crate::error::{Error, Result};

/// Every 32-byte secret: symmetric key, unlock key, account key, X-Wing seed.
/// No Display, Clone or PartialEq, and the bytes are wiped on drop.
pub struct SecretKey(Zeroizing<[u8; 32]>);

impl SecretKey {
    pub fn generate() -> Self {
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).expect("the OS random source is available");
        let key = Self::from_bytes(bytes);
        zeroize::Zeroize::zeroize(&mut bytes);
        key
    }

    pub fn from_base64(s: &str) -> Result<Self> {
        let decoded = Zeroizing::new(unb64(s)?);
        let bytes: [u8; 32] = decoded
            .as_slice()
            .try_into()
            .map_err(|_| Error::Malformed)?;
        Ok(Self::from_bytes(bytes))
    }

    pub fn to_base64(&self) -> Zeroizing<String> {
        Zeroizing::new(b64(self.0.as_slice()))
    }

    pub(crate) fn from_bytes(b: [u8; 32]) -> Self {
        Self(Zeroizing::new(b))
    }

    pub(crate) fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl fmt::Debug for SecretKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretKey(..)")
    }
}
