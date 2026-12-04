//! `nonce(24) || crypto_secretbox` under a 32-byte key. The string variants pad
//! and the byte variants do not.
//!
//! That split is the whole design, not an accident of which functions happened
//! to need it. A string payload is user content whose length is meaningful (a
//! title, a schema, a set of answers), and its ciphertext length would
//! otherwise publish it. A byte payload is a file, and a file's size is already
//! in `attachments.byte_size`, because the storage quota is counted against it.
//! Padding lives here rather than at call sites so no caller can forget it.

use crypto_secretbox::aead::Aead;
use crypto_secretbox::{KeyInit, XSalsa20Poly1305};

use crate::encoding::{b64, unb64};
use crate::error::{Error, Result};
use crate::pad::{pad, unpad};
use crate::secret::SecretKey;

pub(crate) const NONCE_BYTES: usize = 24;

/// Encrypts under a fresh random nonce and returns `nonce || ciphertext`.
pub(crate) fn secretbox_seal(message: &[u8], key: &SecretKey) -> Vec<u8> {
    let mut nonce = [0u8; NONCE_BYTES];
    getrandom::fill(&mut nonce).expect("the OS random source is available");
    let cipher = XSalsa20Poly1305::new_from_slice(key.as_bytes()).expect("key is 32 bytes");
    let ciphertext = cipher
        .encrypt((&nonce).into(), message)
        .expect("secretbox encryption does not fail");
    let mut out = Vec::with_capacity(NONCE_BYTES + ciphertext.len());
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ciphertext);
    out
}

/// Opens `nonce || ciphertext`. Any failure, including a blob too short to
/// hold a nonce, is `Error::Open`.
pub(crate) fn secretbox_open(sealed: &[u8], key: &SecretKey) -> Result<Vec<u8>> {
    if sealed.len() < NONCE_BYTES {
        return Err(Error::Open);
    }
    let (nonce, ciphertext) = sealed.split_at(NONCE_BYTES);
    let nonce: [u8; NONCE_BYTES] = nonce.try_into().map_err(|_| Error::Open)?;
    let cipher = XSalsa20Poly1305::new_from_slice(key.as_bytes()).expect("key is 32 bytes");
    cipher
        .decrypt((&nonce).into(), ciphertext)
        .map_err(|_| Error::Open)
}

pub fn encrypt_with_key(plaintext: &str, key: &SecretKey) -> String {
    b64(&secretbox_seal(&pad(plaintext.as_bytes()), key))
}

pub fn decrypt_with_key(ciphertext: &str, key: &SecretKey) -> Result<String> {
    let opened = secretbox_open(&unb64(ciphertext)?, key)?;
    String::from_utf8(unpad(&opened)?).map_err(|_| Error::Malformed)
}

pub fn encrypt_bytes_with_key(bytes: &[u8], key: &SecretKey) -> Vec<u8> {
    secretbox_seal(bytes, key)
}

pub fn decrypt_bytes_with_key(sealed: &[u8], key: &SecretKey) -> Result<Vec<u8>> {
    secretbox_open(sealed, key)
}
