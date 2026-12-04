//! A question's quiz lines, as `readQuiz` in `apps/web/lib/form-markdown.ts`
//! reads them into an answer key entry (`apps/web/lib/quiz.ts`).

use serde_json::{Map, Value, json};

use super::js::{is_digits, json_number, number};
use super::{KeyLine, Problems, Question, text};
use crate::form_format::FORMAT;

/// The answer key entry of one question.
pub(crate) struct AnswerKeyEntry {
    points: f64,
    /// Multiple choice and dropdown: exactly one. Checkboxes: one or more.
    correct: Option<Vec<String>>,
    /// Short text: matched ignoring case and extra spaces.
    accepted: Option<Vec<String>>,
    /// Number: matched exactly.
    value: Option<f64>,
}

impl AnswerKeyEntry {
    pub(crate) fn to_json(&self) -> Value {
        let mut entry = Map::new();
        entry.insert("points".into(), json_number(self.points));
        if let Some(correct) = &self.correct {
            entry.insert("correct".into(), json!(correct));
        }
        if let Some(accepted) = &self.accepted {
            entry.insert("accepted".into(), json!(accepted));
        }
        if let Some(value) = self.value {
            entry.insert("value".into(), json_number(value));
        }
        Value::Object(entry)
    }
}

/// The question's answer key entry from its quiz lines (`points`, `answer`,
/// and `[x]` under checkboxes), or None when it has none. An answer with no
/// `points` line is worth 1, as the builder makes it when an answer is marked
/// on a question worth nothing.
pub(crate) fn read_quiz(
    question: &Question,
    options: Vec<(&str, bool)>,
    points_line: Option<&KeyLine>,
    answers: &[KeyLine],
    problems: &mut Problems,
) -> Option<AnswerKeyEntry> {
    let mut points = None;
    if let Some(points_line) = points_line {
        let value = if is_digits(&points_line.value) {
            number(&points_line.value)
        } else {
            f64::NAN
        };
        if value <= FORMAT.max_quiz_points {
            points = Some(value);
        } else {
            problems.report_with(
                points_line.line,
                "badPoints",
                &[("value", text(&points_line.value))],
            );
        }
    }

    let mut correct = None;
    let mut accepted = None;
    let mut exact = None;
    let first = answers.first();
    let second = answers.get(1);
    let kind = question.kind.as_str();
    if kind == "checkboxes" {
        // There is no preselected option in krypta, so a checked box under
        // checkboxes can only be a quiz mark.
        let ticked: Vec<String> = options
            .iter()
            .filter(|(_, checked)| *checked)
            .map(|(text, _)| text.to_string())
            .collect();
        if !ticked.is_empty() {
            correct = Some(ticked);
        }
        if let Some(first) = first {
            problems.report(first.line, "useBoxes");
        }
    } else if kind == "short_text" {
        if first.is_some() {
            accepted = Some(answers.iter().map(|line| line.value.clone()).collect());
        }
    } else if kind == "multiple_choice" || kind == "dropdown" {
        if let Some(second) = second {
            problems.report(second.line, "oneAnswerOnly");
        } else if let Some(first) = first {
            let listed = question
                .options
                .as_ref()
                .is_some_and(|options| options.contains(&first.value));
            if listed {
                correct = Some(vec![first.value.clone()]);
            } else {
                problems.report_with(first.line, "badAnswer", &[("value", text(&first.value))]);
            }
        }
    } else if kind == "number" {
        if let Some(second) = second {
            problems.report(second.line, "oneAnswerOnly");
        } else if let Some(first) = first {
            if is_exact_number(&first.value) {
                exact = Some(number(&first.value));
            } else {
                problems.report_with(first.line, "badNumber", &[("value", text(&first.value))]);
            }
        }
    } else if let Some(first) = first {
        problems.report_with(first.line, "keyNotAllowed", &[("key", text(&first.key))]);
    }

    let answered = correct.is_some() || accepted.is_some() || exact.is_some();
    if points_line.is_none() && !answered {
        return None;
    }
    Some(AnswerKeyEntry {
        points: points.unwrap_or(1.0),
        correct,
        accepted,
        value: exact,
    })
}

/// The most significant digits a number answer may have.
const MAX_SIGNIFICANT_DIGITS: usize = 15;

/// Whether a number answer is plain digits that a JavaScript number holds
/// exactly as written. Fifteen significant digits always survive the round
/// trip; more would be rounded, and enough of them become Infinity, which the
/// sealed answer key stores as null and then refuses whole on load.
fn is_exact_number(value: &str) -> bool {
    // `^-?\d+(\.\d+)?$`
    let unsigned = value.strip_prefix('-').unwrap_or(value);
    let shaped = match unsigned.split_once('.') {
        Some((whole, fraction)) => is_digits(whole) && is_digits(fraction),
        None => is_digits(unsigned),
    };
    if !shaped {
        return false;
    }
    let digits: String = value.chars().filter(|c| *c != '-' && *c != '.').collect();
    let significant = digits.trim_start_matches('0');
    significant.len() <= MAX_SIGNIFICANT_DIGITS && number(value).is_finite()
}
