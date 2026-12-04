//! `id` and `show-if` lines: `resolveConditions` and `parseShowIf` in
//! `apps/web/lib/form-markdown.ts`, with the source rules of
//! `apps/web/lib/form-visibility.ts` they rely on.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use serde::Serialize;

use super::js::{dot_all, length};
use super::rating::rating_values;
use super::{BuiltQuestion, Problems, Question, text};
use crate::encoding::is_js_whitespace;
use crate::form_format::FORMAT;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Condition {
    pub question_id: String,
    pub operator: String,
    pub value: String,
}

#[derive(Clone)]
struct ShowIfReading {
    operator: String,
    value: String,
}

/// Choice questions whose options a condition can match. Free text is left
/// out because exact-matching it breaks silently on case and whitespace.
const CHOICE_SOURCE_TYPES: [&str; 3] = ["multiple_choice", "dropdown", "checkboxes"];

/// The values a condition source can take, or None when the question cannot
/// be a source. The builder offers exactly these in its value picker, so the
/// editor and the evaluator cannot disagree about what a usable source is.
fn condition_values(question: &Question) -> Option<Vec<String>> {
    if question.kind == "rating" {
        return Some(rating_values(question.rating.as_ref()));
    }
    if !CHOICE_SOURCE_TYPES.contains(&question.kind.as_str()) {
        return None;
    }
    question
        .options
        .clone()
        .filter(|options| !options.is_empty())
}

fn is_range_operator(operator: &str) -> bool {
    operator == "at_most" || operator == "at_least"
}

/// Turns each question's `id` and `show-if` lines into conditions on the new
/// ids. Runs once every question exists, so a show-if naming a question below
/// it is told apart from one naming nothing.
pub(crate) fn resolve_conditions(built: &mut [BuiltQuestion], problems: &mut Problems) {
    let mut by_id: HashMap<String, usize> = HashMap::new();
    for (index, b) in built.iter().enumerate() {
        let Some(id) = b.keys.get("id") else { continue };
        let name = id.value.to_lowercase();
        let well_formed = !name.is_empty()
            && name
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-');
        if !well_formed {
            problems.report_with(id.line, "badId", &[("value", text(&id.value))]);
        } else if let Entry::Vacant(slot) = by_id.entry(name) {
            slot.insert(index);
        } else {
            problems.report_with(id.line, "duplicateId", &[("value", text(&id.value))]);
        }
    }

    for index in 0..built.len() {
        let Some(line) = built[index].keys.get("show-if") else {
            continue;
        };
        let line = line.clone();
        let Some((id, readings)) = parse_show_if(&line.value) else {
            problems.report(line.line, "badShowIf");
            continue;
        };
        let Some(&source_index) = by_id.get(&id.to_lowercase()) else {
            problems.report_with(line.line, "unknownId", &[("value", text(&id))]);
            continue;
        };
        if source_index >= index {
            problems.report_with(line.line, "laterId", &[("value", text(&id))]);
            continue;
        }
        let source = &built[source_index].question;
        let Some(values) = condition_values(source) else {
            problems.report_with(line.line, "badConditionSource", &[("value", text(&id))]);
            continue;
        };

        // "is Not sure" reads as is "Not sure" and as is not "sure". The
        // source's answers decide which was meant; when both fit, nothing
        // guesses.
        let allowed = |reading: &ShowIfReading| {
            !is_range_operator(&reading.operator) || source.kind == "rating"
        };
        let fits: Vec<&ShowIfReading> = readings
            .iter()
            .filter(|reading| allowed(reading) && values.contains(&reading.value))
            .collect();
        if fits.len() == 1 {
            let condition = Condition {
                question_id: source.id.clone(),
                operator: fits[0].operator.clone(),
                value: fits[0].value.clone(),
            };
            built[index].question.condition = Some(condition);
        } else if fits.len() > 1 {
            problems.report(line.line, "ambiguousShowIf");
        } else if !readings.iter().any(allowed) {
            problems.report(line.line, "rangeNeedsRating");
        } else {
            // The reading with the shortest operator keeps the most of what
            // was written, so the message quotes the value as the creator
            // typed it.
            let mut longest = &readings[0];
            for reading in &readings[1..] {
                if length(&reading.value) > length(&longest.value) {
                    longest = reading;
                }
            }
            problems.report_with(
                line.line,
                "badConditionValue",
                &[("value", text(&longest.value))],
            );
        }
    }
}

/// `<id> <operator> <value>`, with every operator that can be read after the
/// id; None when none can. The value decides between them, against the
/// source.
fn parse_show_if(value: &str) -> Option<(String, Vec<ShowIfReading>)> {
    // `^(\S+)\s+(.*)$`
    let id_end = value.find(is_js_whitespace)?;
    if id_end == 0 {
        return None;
    }
    let (id, rest) = value.split_at(id_end);
    let rest = rest.trim_start_matches(is_js_whitespace);
    if !dot_all(rest) {
        return None;
    }

    let readings: Vec<ShowIfReading> = FORMAT
        .show_if_operators
        .iter()
        .filter_map(|(words, operator)| {
            operator_value(rest, words).map(|value| ShowIfReading {
                operator: operator.clone(),
                value: value.to_string(),
            })
        })
        .collect();
    (!readings.is_empty()).then(|| (id.to_string(), readings))
}

/// `^<words>\s+(.+)$`, case-insensitive, where the space inside the words
/// stands for any run of whitespace. The `i` flag without `u` folds ASCII
/// letters only, which is all an operator is made of.
///
/// Every space in the words stands for whitespace here. The TypeScript built
/// its pattern with `words.replace(" ", "\\s+")`, which replaces only the
/// first space. The two agree for every operator in `form-format.json`, since
/// none has more than one space; an operator of three words would need a
/// deliberate choice between the two readings, not this loop by default.
fn operator_value<'a>(rest: &'a str, words: &str) -> Option<&'a str> {
    let mut remaining = rest;
    for (i, word) in words.split(' ').enumerate() {
        if i > 0 {
            remaining = spaced(remaining)?;
        }
        let head = remaining.get(..word.len())?;
        if !head.eq_ignore_ascii_case(word) {
            return None;
        }
        remaining = &remaining[word.len()..];
    }
    let value = spaced(remaining)?;
    // `.+` needs a character. With the value ending in whitespace it could
    // take the last character of the run, but a value is the end of a
    // trimmed line and never does.
    (!value.is_empty()).then_some(value)
}

/// The text after a run of at least one whitespace character.
fn spaced(text: &str) -> Option<&str> {
    text.starts_with(is_js_whitespace)
        .then(|| text.trim_start_matches(is_js_whitespace))
}
