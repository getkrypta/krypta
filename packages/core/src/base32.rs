// Crockford base32: no I, L, O or U. Chosen because this alphabet is
// transcribed from paper by a human; the decoder folds the confusable
// characters rather than rejecting them.
use crate::encoding::is_js_whitespace;

const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

pub fn encode_base32(bytes: &[u8]) -> String {
    let mut value: u32 = 0;
    let mut bits = 0u32;
    let mut out = String::with_capacity(bytes.len() * 8 / 5 + 1);
    for &byte in bytes {
        value = ((value << 8) | u32::from(byte)) & 0xFFF;
        bits += 8;
        while bits >= 5 {
            out.push(ALPHABET[((value >> (bits - 5)) & 31) as usize] as char);
            bits -= 5;
        }
    }
    if bits > 0 {
        out.push(ALPHABET[((value << (5 - bits)) & 31) as usize] as char);
    }
    out
}

/// Uppercases, drops grouping characters, and folds I/L to 1 and O to 0.
pub fn normalize_base32(text: &str) -> String {
    text.to_uppercase()
        .chars()
        .filter(|c| !is_js_whitespace(*c) && *c != '-')
        .map(|c| match c {
            'I' | 'L' => '1',
            'O' => '0',
            other => other,
        })
        .collect()
}
