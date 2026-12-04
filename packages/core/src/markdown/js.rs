//! The JavaScript string and number semantics the TypeScript reader relies
//! on, so the port reads a file exactly as the browser did.

use serde_json::{Number, Value};

use crate::encoding::is_js_whitespace;

/// JavaScript's `trim()`.
pub(crate) fn trim(text: &str) -> &str {
    text.trim_matches(is_js_whitespace)
}

/// JavaScript's `trimEnd()`.
pub(crate) fn trim_end(text: &str) -> &str {
    text.trim_end_matches(is_js_whitespace)
}

/// What a regex `.` refuses without the `s` flag: a line terminator.
fn is_line_terminator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// Whether `.*` matches the whole of `text`.
pub(crate) fn dot_all(text: &str) -> bool {
    !text.chars().any(is_line_terminator)
}

/// `(?:\s+(.*))?$` after a prefix: the text after the whitespace, an empty
/// string when nothing follows the prefix, or None when the pattern fails.
pub(crate) fn optional_spaced_rest(rest: &str) -> Option<&str> {
    if rest.is_empty() {
        return Some("");
    }
    if !rest.starts_with(is_js_whitespace) {
        return None;
    }
    let value = rest.trim_start_matches(is_js_whitespace);
    dot_all(value).then_some(value)
}

/// `^\d+$`: ASCII digits only, as `\d` is without the `u` flag.
pub(crate) fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// `Number(text)` for text already known to be `-?\d+(\.\d+)?`, which is
/// all the reader ever converts. Rust's parse rounds as JavaScript's does.
pub(crate) fn number(text: &str) -> f64 {
    text.parse().unwrap_or(f64::NAN)
}

/// The length JavaScript reports: UTF-16 code units.
pub(crate) fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

/// A JavaScript number as the JSON value `JSON.stringify` writes: a whole
/// number as an integer (negative zero as `0`) and anything else as a float.
/// serde_json holds `42` and `42.0` as different values, so this is the rule
/// that keeps the output equal to what the TypeScript produced.
pub(crate) fn json_number(value: f64) -> Value {
    const SAFE: f64 = 9_007_199_254_740_991.0;
    if value.fract() == 0.0 && value.abs() <= SAFE {
        Value::Number(Number::from(value as i64))
    } else {
        Number::from_f64(value).map_or(Value::Null, Value::Number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_serialise_as_javascript_writes_them() {
        assert_eq!(json_number(42.0).to_string(), "42");
        assert_eq!(json_number(-0.0).to_string(), "0");
        assert_eq!(json_number(-1.5).to_string(), "-1.5");
        assert_eq!(number("007"), 7.0);
    }

    #[test]
    fn a_line_terminator_inside_fails_the_rest() {
        assert_eq!(optional_spaced_rest(""), Some(""));
        assert_eq!(optional_spaced_rest("  a b"), Some("a b"));
        assert_eq!(optional_spaced_rest("a"), None);
        assert_eq!(optional_spaced_rest(" a\u{2028}b"), None);
        assert_eq!(optional_spaced_rest(" \u{2028} b"), Some("b"));
    }
}
