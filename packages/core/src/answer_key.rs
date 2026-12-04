//! `reconcileAnswerKey` in `apps/web/lib/quiz.ts`: drops whatever an answer
//! key says about questions and options that do not exist, run just before
//! the key is sealed.
//!
//! The key and the questions are the JSON the markdown reader and the web
//! app write. Correct answers are stored as option text, because options have
//! no ids.

use serde_json::{Map, Value};

use crate::error::{Error, Result};

const SINGLE_CHOICE_TYPES: [&str; 2] = ["multiple_choice", "dropdown"];

fn is_choice_type(kind: &str) -> bool {
    SINGLE_CHOICE_TYPES.contains(&kind) || kind == "checkboxes"
}

fn strings(value: &Value) -> Result<Vec<&str>> {
    value
        .as_array()
        .ok_or(Error::Malformed)?
        .iter()
        .map(|entry| entry.as_str().ok_or(Error::Malformed))
        .collect()
}

/// The entry, or None when it already fits the question.
fn reconcile_entry(question: &Value, entry: &Value) -> Result<Option<Value>> {
    let entry_fields = entry.as_object().ok_or(Error::Malformed)?;
    let kind = question
        .get("type")
        .and_then(Value::as_str)
        .ok_or(Error::Malformed)?;
    let mut next = Map::new();
    next.insert(
        "points".into(),
        entry_fields
            .get("points")
            .cloned()
            .ok_or(Error::Malformed)?,
    );
    let mut changed = false;

    if let Some(correct) = entry_fields.get("correct") {
        let correct = strings(correct)?;
        let options = match question.get("options") {
            Some(options) if !options.is_null() => strings(options)?,
            _ => Vec::new(),
        };
        let kept: Vec<&str> = if is_choice_type(kind) {
            correct
                .iter()
                .copied()
                .filter(|option| options.contains(option))
                .collect()
        } else {
            Vec::new()
        };
        let too_many = SINGLE_CHOICE_TYPES.contains(&kind) && kept.len() > 1;
        if !kept.is_empty() && !too_many {
            if kept.len() != correct.len() {
                changed = true;
            }
            next.insert("correct".into(), Value::from(kept));
        } else {
            changed = true;
        }
    }
    if let Some(accepted) = entry_fields.get("accepted") {
        if kind == "short_text" {
            next.insert("accepted".into(), accepted.clone());
        } else {
            changed = true;
        }
    }
    if let Some(value) = entry_fields.get("value") {
        if kind == "number" {
            next.insert("value".into(), value.clone());
        } else {
            changed = true;
        }
    }
    Ok(changed.then_some(Value::Object(next)))
}

/// The answer key with every entry for a missing question dropped, and every
/// answer that no longer fits its question cleared. Subtractive only: it never
/// invents an answer, and it keeps points when it clears one. Returns the key
/// unchanged when it drops nothing.
pub fn reconcile_answer_key(questions: &Value, key: &Value) -> Result<Value> {
    let questions = questions.as_array().ok_or(Error::Malformed)?;
    let entries = key
        .get("questions")
        .and_then(Value::as_object)
        .ok_or(Error::Malformed)?;

    let mut changed = false;
    let mut kept = Map::new();
    for (id, entry) in entries {
        // The last question with the id, as a `Map` built from the list keeps.
        let question = questions
            .iter()
            .rfind(|question| question.get("id").and_then(Value::as_str) == Some(id));
        let Some(question) = question else {
            changed = true;
            continue;
        };
        match reconcile_entry(question, entry)? {
            Some(next) => {
                changed = true;
                kept.insert(id.clone(), next);
            }
            None => {
                kept.insert(id.clone(), entry.clone());
            }
        }
    }

    let mut reconciled = key.clone();
    if changed {
        reconciled["questions"] = Value::Object(kept);
    }
    Ok(reconciled)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn questions() -> Value {
        json!([
            { "id": "a", "type": "multiple_choice", "options": ["Yes", "No"] },
            { "id": "b", "type": "checkboxes", "options": ["1", "2", "3"] },
            { "id": "c", "type": "short_text" },
            { "id": "d", "type": "number" },
        ])
    }

    #[test]
    fn a_key_that_fits_comes_back_unchanged() {
        let key = json!({ "enabled": true, "questions": {
            "a": { "points": 1, "correct": ["Yes"] },
            "b": { "points": 2, "correct": ["1", "3"] },
            "c": { "points": 1, "accepted": ["x"] },
            "d": { "points": 1, "value": 4 },
        }});
        assert_eq!(reconcile_answer_key(&questions(), &key).unwrap(), key);
    }

    #[test]
    fn an_entry_for_a_missing_question_is_dropped() {
        let key = json!({ "enabled": false, "questions": {
            "a": { "points": 1, "correct": ["Yes"] },
            "gone": { "points": 3 },
        }});
        assert_eq!(
            reconcile_answer_key(&questions(), &key).unwrap(),
            json!({ "enabled": false, "questions": { "a": { "points": 1, "correct": ["Yes"] } } })
        );
    }

    #[test]
    fn a_correct_option_that_no_longer_exists_is_dropped() {
        let key = json!({ "enabled": true, "questions": {
            "b": { "points": 2, "correct": ["1", "4"] },
        }});
        assert_eq!(
            reconcile_answer_key(&questions(), &key).unwrap()["questions"]["b"],
            json!({ "points": 2, "correct": ["1"] })
        );
    }

    #[test]
    fn answers_that_do_not_fit_the_type_are_cleared_and_points_kept() {
        let key = json!({ "enabled": true, "questions": {
            "a": { "points": 1, "correct": ["Yes", "No"] },
            "c": { "points": 2, "value": 3 },
            "d": { "points": 4, "accepted": ["x"], "correct": ["1"] },
        }});
        assert_eq!(
            reconcile_answer_key(&questions(), &key).unwrap()["questions"],
            json!({ "a": { "points": 1 }, "c": { "points": 2 }, "d": { "points": 4 } })
        );
    }

    #[test]
    fn a_single_choice_answer_that_loses_one_of_two_options_keeps_the_other() {
        let key = json!({ "enabled": true, "questions": {
            "a": { "points": 1, "correct": ["Yes", "Gone"] },
        }});
        let reconciled = reconcile_answer_key(&questions(), &key).unwrap();
        // Counted as a change: the key that comes back is not the one given.
        assert_ne!(reconciled, key);
        assert_eq!(
            reconciled["questions"]["a"],
            json!({ "points": 1, "correct": ["Yes"] })
        );
    }

    #[test]
    fn a_single_choice_answer_naming_two_live_options_is_cleared() {
        let questions = json!([
            { "id": "a", "type": "dropdown", "options": ["Yes", "No", "Maybe"] },
            { "id": "b", "type": "checkboxes", "options": ["Yes", "No", "Maybe"] },
        ]);
        let key = json!({ "enabled": true, "questions": {
            "a": { "points": 2, "correct": ["Yes", "No", "Gone"] },
            "b": { "points": 3, "correct": ["Yes", "No"] },
        }});
        // Too many for a dropdown, even after the missing option is dropped;
        // a checkboxes question may have several.
        assert_eq!(
            reconcile_answer_key(&questions, &key).unwrap()["questions"],
            json!({
                "a": { "points": 2 },
                "b": { "points": 3, "correct": ["Yes", "No"] },
            })
        );
    }

    #[test]
    fn a_key_that_is_not_an_answer_key_is_refused() {
        assert_eq!(
            reconcile_answer_key(&questions(), &json!({ "enabled": true })),
            Err(Error::Malformed)
        );
        assert_eq!(
            reconcile_answer_key(
                &questions(),
                &json!({ "enabled": true, "questions": { "a": { "points": 1, "correct": "Yes" } } })
            ),
            Err(Error::Malformed)
        );
    }
}
