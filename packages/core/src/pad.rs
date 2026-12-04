//! Length padding for the string-shaped payloads.
//!
//! crypto_secretbox is a stream cipher plus a MAC, so a ciphertext is exactly
//! as long as its plaintext plus a constant. Without padding, the stored length
//! of a form title, schema or response publishes the length of what it holds.
//!
//! This module knows nothing about encryption on purpose. It is byte
//! manipulation, so every branch is testable without a crypto round trip.

use crate::error::{Error, Result};

// Written as the first byte of the padded plaintext, INSIDE the AEAD. It is
// not a scheme selector on the wire: the seal keeps a single K2 format, and an
// unauthenticated tag choosing a parser is exactly why this byte lives under
// the MAC instead.
const FORMAT_VERSION: u8 = 0x01;
const HEADER_BYTES: usize = 5;
const FLOOR_BYTES: usize = 1024;

/// The stored length for a payload of `length` bytes.
///
/// Below the floor everything is one bucket, which is where nearly all the
/// value is. Above the floor this is Padme, from Nikitin et al., "Reducing
/// Metadata Leakage from Encrypted Files and Communication with PURBs" (PETS
/// 2019): at most about 12 percent overhead, and it leaks at most
/// log2(log2(L)) bits of the length.
pub fn padded_length(length: usize) -> usize {
    if length <= FLOOR_BYTES {
        return FLOOR_BYTES;
    }
    let exponent = length.ilog2();
    let significant = exponent.ilog2() + 1;
    let bucket = 1usize << (exponent - significant);
    length.div_ceil(bucket) * bucket
}

/// `0x01 || uint32le(content length) || content || zeros`, to a bucket length.
///
/// The length is explicit rather than delimited by a marker byte because it is
/// checkable: `unpad` verifies both that it fits and that everything after it
/// is zero, and two independent conditions are what make a malformed payload
/// fail rather than decode into something plausible.
pub fn pad(content: &[u8]) -> Vec<u8> {
    let total = padded_length(HEADER_BYTES + content.len());
    let mut padded = vec![0u8; total];
    padded[0] = FORMAT_VERSION;
    // A payload over 4 GiB cannot be represented in the length field.
    let length = u32::try_from(content.len()).expect("content fits the u32 length field");
    padded[1..HEADER_BYTES].copy_from_slice(&length.to_le_bytes());
    padded[HEADER_BYTES..HEADER_BYTES + content.len()].copy_from_slice(content);
    padded
}

/// Strict. Anything that is not this exact format is an error, never a
/// fallback to treating the bytes as unpadded.
pub fn unpad(padded: &[u8]) -> Result<Vec<u8>> {
    if padded.len() < HEADER_BYTES || padded[0] != FORMAT_VERSION {
        return Err(Error::Malformed);
    }
    let length = u32::from_le_bytes([padded[1], padded[2], padded[3], padded[4]]) as usize;
    let end = HEADER_BYTES.checked_add(length).ok_or(Error::Malformed)?;
    if end > padded.len() || padded[end..].iter().any(|&b| b != 0) {
        return Err(Error::Malformed);
    }
    Ok(padded[HEADER_BYTES..end].to_vec())
}
