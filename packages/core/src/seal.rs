//! Hybrid KEM-DEM sealing to a public key, scheme 2. Wire format:
//! `"K2" || KEM ciphertext (1120) || nonce (24) || secretbox`.
//!
//! The KEM is X-Wing (ML-KEM-768 + X25519). Hybrid only, never bare ML-KEM,
//! and never a hand-rolled combiner: the shared secret must depend on both
//! halves, so a total break of ML-KEM leaves this as safe as X25519 alone.
//! The `x-wing` crate's own combiner is the only one used here.
//!
//! Implicit rejection: `decapsulate` does not fail on a corrupted KEM
//! ciphertext, it returns a wrong-but-plausible shared secret. The secretbox
//! MAC is the only thing that rejects tampering, so reaching it says nothing
//! about the blob having been intact.
//!
//! The tag is compared in the clear and is not authenticated. Harmless with a
//! single scheme; the day a second exists, that byte selects a parser and must
//! never select a weaker scheme than the account is entitled to.
//!
//! The TypeScript library this port mirrors makes no constant-time claim for
//! decapsulation, and no claim is made for this implementation either.
//! Decapsulation must therefore only run on the user's own machine with the
//! user's own key, never on a server.

use kem::{Decapsulate, Encapsulate};
use x_wing::{DecapsulationKey, EncapsulationKey};
use zeroize::{Zeroize, Zeroizing};

use crate::encoding::{b64, unb64};
use crate::error::{Error, Result};
use crate::pad::{pad, unpad};
use crate::secret::SecretKey;
use crate::symmetric::{NONCE_BYTES, secretbox_open, secretbox_seal};

const SEAL_TAG: &[u8; 2] = b"K2";
/// ML-KEM-768's 1088 bytes plus the 32-byte X25519 half.
const KEM_CIPHERTEXT_BYTES: usize = 1120;
const PREFIX_BYTES: usize = SEAL_TAG.len() + KEM_CIPHERTEXT_BYTES + NONCE_BYTES;

/// The X-Wing shared secret is 32 bytes, which is the secretbox key size, so it
/// is used directly. Anything else is a library change and fails loudly.
fn dem_key(shared_secret: &[u8]) -> SecretKey {
    let bytes: [u8; 32] = shared_secret
        .try_into()
        .expect("the X-Wing shared secret is 32 bytes");
    SecretKey::from_bytes(bytes)
}

/// Seals to a hybrid public key. Does not pad: this is the file variant.
pub fn seal_box_bytes(bytes: &[u8], public_key: &str) -> Result<Vec<u8>> {
    let public = unb64(public_key)?;
    let encapsulation_key =
        EncapsulationKey::try_from(public.as_slice()).map_err(|_| Error::InvalidInput)?;
    let (kem_ciphertext, mut shared_secret) = encapsulation_key.encapsulate();
    let kem_ciphertext: &[u8] = kem_ciphertext.as_ref();
    assert_eq!(
        kem_ciphertext.len(),
        KEM_CIPHERTEXT_BYTES,
        "unexpected KEM ciphertext length"
    );
    let key = dem_key(shared_secret.as_ref());
    shared_secret.zeroize();
    let body = secretbox_seal(bytes, &key);

    let mut out = Vec::with_capacity(SEAL_TAG.len() + KEM_CIPHERTEXT_BYTES + body.len());
    out.extend_from_slice(SEAL_TAG);
    out.extend_from_slice(kem_ciphertext);
    out.extend_from_slice(&body);
    Ok(out)
}

pub fn unseal_box_bytes(sealed: &[u8], private_key: &SecretKey) -> Result<Vec<u8>> {
    if sealed.len() < PREFIX_BYTES {
        return Err(Error::Malformed);
    }
    if &sealed[..SEAL_TAG.len()] != SEAL_TAG {
        return Err(Error::Unsupported);
    }
    let kem_start = SEAL_TAG.len();
    let nonce_start = kem_start + KEM_CIPHERTEXT_BYTES;

    let decapsulation_key = DecapsulationKey::from(*private_key.as_bytes());
    // The slice is always exactly 1120 bytes, so this error cannot occur and is
    // not a content check.
    let mut shared_secret = decapsulation_key
        .decapsulate_slice(&sealed[kem_start..nonce_start])
        .map_err(|_| Error::Malformed)?;
    let key = dem_key(shared_secret.as_ref());
    shared_secret.zeroize();
    secretbox_open(&sealed[nonce_start..], &key)
}

/// Pads, then seals. Output is base64url.
pub fn seal_box(plaintext: &str, public_key: &str) -> Result<String> {
    let padded = Zeroizing::new(pad(plaintext.as_bytes()));
    Ok(b64(&seal_box_bytes(&padded, public_key)?))
}

pub fn unseal_box(sealed: &str, private_key: &SecretKey) -> Result<Zeroizing<String>> {
    let opened = Zeroizing::new(unseal_box_bytes(&unb64(sealed)?, private_key)?);
    let plaintext = Zeroizing::new(unpad(&opened)?);
    let text = std::str::from_utf8(&plaintext).map_err(|_| Error::Malformed)?;
    Ok(Zeroizing::new(text.to_owned()))
}
