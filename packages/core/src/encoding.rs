use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

use crate::error::{Error, Result};

/// Base64url without padding, libsodium's default variant.
pub(crate) fn b64(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

pub(crate) fn unb64(s: &str) -> Result<Vec<u8>> {
    URL_SAFE_NO_PAD.decode(s).map_err(|_| Error::Decode)
}

/// The characters JavaScript treats as whitespace, which is what `trim()` and
/// the regex class `\s` strip. Rust's `char::is_whitespace` differs (it also
/// matches U+0085 and misses U+FEFF), so every place that must agree with the
/// TypeScript uses this instead.
pub(crate) fn is_js_whitespace(c: char) -> bool {
    matches!(
        c,
        '\u{0009}'..='\u{000D}'
            | '\u{0020}'
            | '\u{00A0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200A}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202F}'
            | '\u{205F}'
            | '\u{3000}'
            | '\u{FEFF}'
    )
}

#[cfg(test)]
mod tests {
    use super::is_js_whitespace;

    #[test]
    fn matches_the_javascript_set() {
        for c in [
            '\t', '\n', '\u{b}', '\u{c}', '\r', ' ', '\u{a0}', '\u{1680}', '\u{2000}', '\u{200a}',
            '\u{2028}', '\u{2029}', '\u{202f}', '\u{205f}', '\u{3000}', '\u{feff}',
        ] {
            assert!(is_js_whitespace(c), "{:?}", c);
        }
        for c in ['\u{85}', '\u{200b}', '\u{180e}', 'a', '-'] {
            assert!(!is_js_whitespace(c), "{:?}", c);
        }
    }
}
