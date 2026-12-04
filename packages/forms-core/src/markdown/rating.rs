//! A rating question's settings: `readRating` in
//! `apps/web/lib/form-markdown.ts`, and the range a condition can name
//! (`ratingRange` and `ratingValues` in `apps/web/lib/question-rating.ts`).

use std::collections::HashMap;

use serde_json::Value;

use super::js::{is_digits, json_number, number};
use super::{KeyLine, Problems, text};
use crate::form_format::FORMAT;

pub(crate) fn read_rating(keys: &HashMap<String, KeyLine>, problems: &mut Problems) -> Value {
    let style = keys.get("style");
    let style_name = style.map_or_else(|| "stars".to_string(), |line| line.value.to_lowercase());
    if let Some(style) = style
        && style_name != "stars"
        && style_name != "scale"
    {
        problems.report_with(
            style.line,
            "badRatingStyle",
            &[("value", text(&style.value))],
        );
    }
    let scale = style_name == "scale";
    let mut rating = if scale {
        FORMAT.default_scale.clone()
    } else {
        FORMAT.default_rating.clone()
    };

    if let Some(min) = keys.get("min") {
        if !scale {
            problems.report_with(min.line, "keyNotAllowed", &[("key", text(&min.key))]);
        } else if min.value == "0" || min.value == "1" {
            rating["min"] = Value::from(if min.value == "0" { 0 } else { 1 });
        } else {
            problems.report_with(min.line, "badRatingMin", &[("value", text(&min.value))]);
        }
    }

    if let Some(max) = keys.get("max") {
        let allowed = if scale {
            &FORMAT.scale_ends
        } else {
            &FORMAT.star_counts
        };
        let value = if is_digits(&max.value) {
            number(&max.value)
        } else {
            f64::NAN
        };
        if allowed.contains(&value) {
            rating["max"] = json_number(value);
        } else {
            problems.report_with(max.line, "badRatingMax", &[("value", text(&max.value))]);
        }
    }

    for (key, field) in [("min-label", "minLabel"), ("max-label", "maxLabel")] {
        if let Some(line) = keys.get(key) {
            if !scale {
                problems.report_with(line.line, "keyNotAllowed", &[("key", text(key))]);
            } else {
                rating[field] = text(&line.value);
            }
        }
    }
    rating
}

/// The values a rating question can be answered with, as strings, after
/// the same clamp the respondent's field applies.
pub(crate) fn rating_values(rating: Option<&Value>) -> Vec<String> {
    let setting = |field: &str| rating.and_then(|r| r.get(field));
    let whole = |field: &str| {
        setting(field)
            .and_then(Value::as_f64)
            .filter(|n| n.fract() == 0.0)
    };
    let clamped =
        |low: f64, high: f64, fallback: f64| whole("max").map_or(fallback, |n| n.clamp(low, high));
    let default_max = |default: &Value| default["max"].as_f64().unwrap_or(5.0);
    let (min, max) = if setting("style").and_then(Value::as_str) == Some("scale") {
        let min = if whole("min") == Some(0.0) { 0.0 } else { 1.0 };
        (min, clamped(2.0, 10.0, default_max(&FORMAT.default_scale)))
    } else {
        (1.0, clamped(3.0, 10.0, default_max(&FORMAT.default_rating)))
    };
    let (min, max) = (min as i64, max as i64);
    (min..=max).map(|n| n.to_string()).collect()
}
