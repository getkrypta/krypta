//! The settings block of a markdown form: the `key: value` lines between the
//! opening `---` and the next one, turned into the form-wide state the New
//! form page holds. A port of `apps/web/lib/form-markdown-settings.ts`. Pure,
//! like the rest of the reader, and as strict: a value that is not exactly one
//! the builder offers is a problem, never a guess.
//!
//! Every key is optional, and a key left out gives what a blank new form has.

use std::collections::HashMap;

use serde_json::Value;

use super::js::{is_digits, json_number, number};
use super::{FontCatalogEntry, KeyLine, Problems, text};
use crate::form_format::FORMAT;

/// The three font roles, in the order the TypeScript visits them (the key
/// order of `formTypographySizes`).
pub(crate) const ROLES: [&str; 3] = ["header", "question", "text"];

pub(crate) struct SettingsReading {
    pub theme: Value,
    pub settings: Value,
    /// `allowResponseEditing`, `acceptingResponses` and `notifyOnResponse`.
    pub switches: Vec<(&'static str, Value)>,
    pub closes_at: Option<String>,
    pub max_responses: Option<f64>,
    /// None when the file has no `quiz` line: the questions decide.
    pub quiz: Option<bool>,
}

/// Reads the settings block from its single keys by name and its
/// `confirmation` lines in order. Unknown, repeated and empty keys were
/// already reported when the lines were collected.
pub(crate) fn read_settings(
    keys: &HashMap<String, KeyLine>,
    confirmation: &[KeyLine],
    fonts: Option<&[FontCatalogEntry]>,
    local_to_utc: &dyn Fn(&str) -> Option<String>,
    problems: &mut Problems,
) -> SettingsReading {
    // A fresh theme, typography included, so nothing here writes through to
    // the default every blank form starts from.
    let mut theme = FORMAT.default_form_theme.clone();

    if let Some(language) = keys.get("language") {
        let value = language.value.to_lowercase();
        match FORMAT.form_languages.iter().find(|code| **code == value) {
            None => problems.report_with(
                language.line,
                "badLanguage",
                &[("value", text(&language.value))],
            ),
            // English is the absence of a language, as the theme normaliser
            // keeps it.
            Some(known) if known != "en" => theme["language"] = text(known),
            Some(_) => {}
        }
    }

    if let Some(layout) = keys.get("layout") {
        let value = layout.value.to_lowercase();
        if FORMAT.form_layouts.contains(&value) {
            theme["layout"] = Value::String(value);
        } else {
            problems.report_with(layout.line, "badLayout", &[("value", text(&layout.value))]);
        }
    }

    if let Some(dark_mode) = keys.get("dark-mode") {
        theme["allowDarkMode"] = Value::Bool(read_yes_no(dark_mode, problems));
    }

    // The preset first, then any colour of its own on top of it.
    if let Some(preset) = keys.get("theme") {
        let name = preset.value.to_lowercase();
        if let Some(chosen) = FORMAT.form_theme_presets.get(&name) {
            theme["accentColor"] = text(&chosen.accent_color);
            theme["backgroundColor"] = text(&chosen.background_color);
            theme["preset"] = Value::String(name);
        } else {
            problems.report_with(preset.line, "badTheme", &[("value", text(&preset.value))]);
        }
    }
    for (key, field) in [("accent", "accentColor"), ("background", "backgroundColor")] {
        let Some(colour) = keys.get(key) else {
            continue;
        };
        if is_hex_color(&colour.value) {
            // Lower case, as the theme normaliser stores every colour.
            theme[field] = Value::String(colour.value.to_lowercase());
            theme["preset"] = text("custom");
        } else {
            problems.report_with(colour.line, "badColour", &[("value", text(&colour.value))]);
        }
    }

    read_typography(&mut theme, keys, fonts, problems);

    let mut settings = FORMAT.default_form_settings.clone();
    if let Some(one_response) = keys.get("one-response") {
        settings["allowMultipleResponses"] = Value::Bool(!read_yes_no(one_response, problems));
    }
    if !confirmation.is_empty() {
        let message = confirmation
            .iter()
            .map(|line| line.value.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        settings["confirmationMessage"] = Value::String(message);
    }

    let mut switches = Vec::new();
    for (key, field) in [
        ("edit-responses", "allowResponseEditing"),
        ("accepting", "acceptingResponses"),
        ("notify", "notifyOnResponse"),
    ] {
        let value = match keys.get(key) {
            Some(line) => Value::Bool(read_yes_no(line, problems)),
            None => FORMAT.default_form_switches[field].clone(),
        };
        switches.push((field, value));
    }

    let closes_at = read_closes(keys.get("closes"), local_to_utc, problems);
    let max_responses = read_max_responses(keys.get("max-responses"), problems);
    let quiz = keys.get("quiz").map(|line| read_yes_no(line, problems));

    SettingsReading {
        theme,
        settings,
        switches,
        closes_at,
        max_responses,
        quiz,
    }
}

/// `yes` or `no`, in any case; anything else is a problem.
pub(crate) fn read_yes_no(line: &KeyLine, problems: &mut Problems) -> bool {
    let value = line.value.to_lowercase();
    if value == "yes" {
        return true;
    }
    if value != "no" {
        problems.report_with(
            line.line,
            "badYesNo",
            &[("key", text(&line.key)), ("value", text(&line.value))],
        );
    }
    false
}

/// `^#[0-9a-f]{6}$`, ignoring case.
fn is_hex_color(value: &str) -> bool {
    value
        .strip_prefix('#')
        .is_some_and(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// The three font roles. A family is matched against the catalogue ignoring
/// case and kept as the catalogue spells it; a style is checked against the
/// family named for that role, or the role's default family when none is.
fn read_typography(
    theme: &mut Value,
    keys: &HashMap<String, KeyLine>,
    fonts: Option<&[FontCatalogEntry]>,
    problems: &mut Problems,
) {
    let mut need_catalogue: Vec<usize> = Vec::new();

    for role in ROLES {
        let typography = &mut theme["typography"][role];
        let font_line = keys.get(&format!("{role}-font"));
        let size_line = keys.get(&format!("{role}-size"));
        let style_line = keys.get(&format!("{role}-style"));

        if let Some(size_line) = size_line {
            let sizes = &FORMAT.form_typography_sizes[role];
            let size = number(&size_line.value);
            if is_digits(&size_line.value) && sizes.contains(&size) {
                typography["size"] = json_number(size);
            } else {
                problems.report_with(
                    size_line.line,
                    "badFontSize",
                    &[("value", text(&size_line.value))],
                );
            }
        }

        let Some(fonts) = fonts else {
            if let Some(font_line) = font_line {
                need_catalogue.push(font_line.line);
            }
            if let Some(style_line) = style_line {
                need_catalogue.push(style_line.line);
            }
            continue;
        };

        let family = match font_line {
            Some(font_line) => {
                let name = font_line.value.to_lowercase();
                let family = fonts
                    .iter()
                    .find(|entry| entry.family.to_lowercase() == name);
                match family {
                    Some(family) => typography["font"] = text(&family.family),
                    None => problems.report_with(
                        font_line.line,
                        "unknownFont",
                        &[("value", text(&font_line.value))],
                    ),
                }
                family
            }
            None => fonts
                .iter()
                .find(|entry| typography["font"].as_str() == Some(entry.family.as_str())),
        };

        // A family the file names wrongly says nothing about which styles fit.
        if let Some(style_line) = style_line
            && !(font_line.is_some() && family.is_none())
        {
            let variant = style_line.value.to_lowercase();
            if family.is_some_and(|family| family.variants.contains(&variant)) {
                typography["variant"] = Value::String(variant);
            } else {
                let font = typography["font"].clone();
                problems.report_with(
                    style_line.line,
                    "badFontStyle",
                    &[("value", text(&style_line.value)), ("font", font)],
                );
            }
        }
    }

    // One problem for the file rather than one per line: the fix is the same.
    if let Some(first) = need_catalogue.iter().min() {
        problems.report(*first, "fontsUnavailable");
    }
}

/// `YYYY-MM-DD HH:MM` in the creator's local time, or `YYYY-MM-DD` for 23:59
/// that day. A date the calendar does not have (30 February) or a time the
/// clock skips is refused rather than rolled over to another moment; the
/// caller's `local_to_utc` decides that, and only the shape is checked here.
fn read_closes(
    line: Option<&KeyLine>,
    local_to_utc: &dyn Fn(&str) -> Option<String>,
    problems: &mut Problems,
) -> Option<String> {
    let line = line?;
    let local = closes_local(&line.value);
    let iso = local.as_deref().and_then(local_to_utc);
    if iso.is_none() {
        problems.report_with(line.line, "badDate", &[("value", text(&line.value))]);
    }
    iso
}

/// `^(\d{4}-\d{2}-\d{2})(?: (\d{2}:\d{2}))?$` as the local `datetime-local`
/// string it names.
fn closes_local(value: &str) -> Option<String> {
    fn shaped(text: &str, pattern: &str) -> bool {
        text.len() == pattern.len()
            && text.bytes().zip(pattern.bytes()).all(|(c, p)| match p {
                b'd' => c.is_ascii_digit(),
                _ => c == p,
            })
    }
    let (date, time) = match value.split_once(' ') {
        Some((date, time)) => (date, Some(time)),
        None => (value, None),
    };
    if !shaped(date, "dddd-dd-dd") || time.is_some_and(|time| !shaped(time, "dd:dd")) {
        return None;
    }
    Some(format!("{date}T{}", time.unwrap_or("23:59")))
}

fn read_max_responses(line: Option<&KeyLine>, problems: &mut Problems) -> Option<f64> {
    let line = line?;
    let value = number(&line.value);
    if is_digits(&line.value) && is_valid_max_responses(value) {
        return Some(value);
    }
    problems.report_with(
        line.line,
        "badMaxResponses",
        &[("value", text(&line.value))],
    );
    None
}

/// Whether a response cap is one the API accepts: a whole number, 1 or more.
fn is_valid_max_responses(value: f64) -> bool {
    value.fract() == 0.0 && value >= 1.0 && value <= FORMAT.max_responses_limit
}

#[cfg(test)]
mod tests {
    use super::closes_local;

    #[test]
    fn closes_takes_a_date_and_an_optional_time() {
        assert_eq!(
            closes_local("2030-12-31").as_deref(),
            Some("2030-12-31T23:59")
        );
        assert_eq!(
            closes_local("2030-12-31 17:00").as_deref(),
            Some("2030-12-31T17:00")
        );
        assert_eq!(closes_local("2030-12-31  17:00"), None);
        assert_eq!(closes_local("2030-12-31T17:00"), None);
        assert_eq!(closes_local("30-12-31"), None);
    }
}
