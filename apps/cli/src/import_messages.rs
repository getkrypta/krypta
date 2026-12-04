//! The English text for a problem `parse_form_markdown` reports, and for a
//! create the server refuses at the account's limit, taken from the web app's
//! own catalogue (`formImport.problems` and `newForm.limitReached` in
//! `apps/web/messages/en.json`) so the two clients say the same thing. A code
//! with no message there fails the tests below rather than printing a
//! fallback at run time.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde_json::Value;

use crate::forms::sanitize;

const EN: &str = include_str!("../../web/messages/en.json");

fn catalogue() -> &'static Value {
    static CATALOGUE: OnceLock<Value> = OnceLock::new();
    // The catalogue is compiled in, so a broken one is a broken build, which
    // the tests below catch; it is never read as "no messages".
    CATALOGUE.get_or_init(|| {
        serde_json::from_str(EN).expect("apps/web/messages/en.json is not valid JSON")
    })
}

/// What the web's New form page says when the server refuses a create with
/// `rate_limited`: the account's form limit or its daily cap, which the
/// server does not tell apart.
pub fn limit_reached() -> &'static str {
    catalogue()["newForm"]["limitReached"]
        .as_str()
        .expect("apps/web/messages/en.json has no newForm.limitReached")
}

fn messages() -> &'static HashMap<String, String> {
    static MESSAGES: OnceLock<HashMap<String, String>> = OnceLock::new();
    MESSAGES.get_or_init(|| {
        catalogue()["formImport"]["problems"]
            .as_object()
            .expect("apps/web/messages/en.json has no formImport.problems")
            .iter()
            .map(|(code, text)| {
                let text = text
                    .as_str()
                    .unwrap_or_else(|| panic!("formImport.problems.{code} is not a string"));
                (code.clone(), text.to_string())
            })
            .collect()
    })
}

/// One problem as the CLI prints it: `line N: message`, or the message alone
/// for line 0 (the file as a whole).
pub fn problem_line(problem: &Value) -> String {
    let code = problem["code"].as_str().unwrap_or_default();
    let message = problem_message(code, problem.get("params"));
    match problem["line"].as_u64().unwrap_or(0) {
        0 => message,
        line => format!("line {line}: {message}"),
    }
}

/// The message for `code`, with each `{name}` filled from `params`. A
/// placeholder with no matching param is left as written. Param text comes
/// from the file, so it is sanitised before it reaches a terminal.
pub fn problem_message(code: &str, params: Option<&Value>) -> String {
    let Some(template) = messages().get(code) else {
        // Unreachable: `every_problem_code_has_an_english_message` fails the
        // build for any code the parser can report that has no message. This
        // is not a supported fallback.
        return code.to_string();
    };
    let mut filled = String::with_capacity(template.len());
    let mut rest = template.as_str();
    while let Some(open) = rest.find('{') {
        filled.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let value = after.find('}').and_then(|close| {
            let name = &after[..close];
            let value = params.and_then(|params| params.get(name))?;
            Some((close, param_text(value)?))
        });
        match value {
            Some((close, value)) => {
                filled.push_str(&value);
                rest = &after[close + 1..];
            }
            None => {
                filled.push('{');
                rest = after;
            }
        }
    }
    filled.push_str(rest);
    filled
}

/// A param as next-intl prints a bare `{name}` placeholder: a string as
/// written (sanitised, since it comes from the file), and a number as
/// JavaScript's `String(n)` gives it, so `2000` and `1.5`, never grouped.
fn param_text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(sanitize(text)),
        Value::Number(number) => Some(match (number.as_i64(), number.as_f64()) {
            (Some(whole), _) => whole.to_string(),
            // `2.0` is "2" in JavaScript; Rust would print "2.0".
            (None, Some(float)) if float.fract() == 0.0 && float.abs() < 1e15 => {
                format!("{float:.0}")
            }
            _ => number.to_string(),
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{limit_reached, messages, param_text, problem_line, problem_message};

    #[test]
    fn the_limit_sentence_is_the_webs() {
        assert_eq!(
            limit_reached(),
            "This account is at its limit of open forms. Close another form, then publish this one."
        );
    }

    #[test]
    fn every_problem_code_has_an_english_message() {
        let format: Value = serde_json::from_str(krypta_forms_core::form_format_json()).unwrap();
        let codes = format["importProblemCodes"].as_array().unwrap();
        assert!(!codes.is_empty());
        for code in codes {
            let code = code.as_str().unwrap();
            assert!(
                messages().contains_key(code),
                "no English message for {code}"
            );
        }
    }

    #[test]
    fn placeholders_are_filled_from_params() {
        assert_eq!(
            problem_message("duplicateKey", Some(&json!({"key": "type"}))),
            "\"type\" is given twice. Keep one of the two lines."
        );
        assert_eq!(
            problem_message(
                "badFontStyle",
                Some(&json!({"font": "Lora", "value": "900"}))
            ),
            "Lora has no \"900\" style. Use one the font picker lists for it, such as regular or 700."
        );
        assert_eq!(
            problem_message("descriptionTooLong", Some(&json!({"max": 2000}))),
            "The description is longer than 2000 characters. Shorten it."
        );
    }

    #[test]
    fn an_unknown_placeholder_is_left_as_written() {
        assert_eq!(
            problem_message("duplicateKey", None),
            "\"{key}\" is given twice. Keep one of the two lines."
        );
        assert_eq!(
            problem_message("duplicateKey", Some(&json!({"other": "x"}))),
            "\"{key}\" is given twice. Keep one of the two lines."
        );
    }

    /// No problem code carries a non-integer today (`max` is the only number);
    /// this pins the formatting for the day one does.
    #[test]
    fn numbers_print_as_javascript_prints_them() {
        assert_eq!(param_text(&json!(2000)).as_deref(), Some("2000"));
        assert_eq!(param_text(&json!(1.5)).as_deref(), Some("1.5"));
        assert_eq!(param_text(&json!(2.0)).as_deref(), Some("2"));
    }

    #[test]
    fn param_text_is_sanitised() {
        assert_eq!(
            problem_message("duplicateKey", Some(&json!({"key": "a\u{1b}[2J\u{202e}b"}))),
            "\"a[2Jb\" is given twice. Keep one of the two lines."
        );
    }

    #[test]
    fn line_zero_is_the_message_alone() {
        assert_eq!(
            problem_line(&json!({"line": 0, "code": "noTitle"})),
            "The file has no title. Start it with a line like \"# Event feedback\"."
        );
        assert_eq!(
            problem_line(&json!({"line": 4, "code": "emptyTitle"})),
            "line 4: The title is empty. Write the form's title after the \"# \"."
        );
    }
}
