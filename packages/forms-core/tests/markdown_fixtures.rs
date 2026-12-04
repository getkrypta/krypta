//! Replays every recorded run of the TypeScript markdown reader
//! (`tests/markdown/fixtures.json`, written by
//! `apps/web/scripts/record-markdown-fixtures.ts`) through the Rust port. The
//! ids and close-date conversions come from the recording, never from the
//! machine, so the test does not depend on the local time zone.

use std::cell::RefCell;

use krypta_forms_core::{
    FORM_MARKDOWN_MAX_BYTES, FontCatalogEntry, ParseContext, parse_form_markdown,
};
use serde_json::Value;

const FIXTURES: &str = include_str!("markdown/fixtures.json");

#[test]
fn form_format_is_embedded() {
    assert_eq!(FORM_MARKDOWN_MAX_BYTES, 102400);
}

#[test]
fn every_fixture_matches_the_typescript() {
    let cases: Vec<Value> = serde_json::from_str(FIXTURES).unwrap();
    let mut failed = Vec::new();
    for (index, case) in cases.iter().enumerate() {
        if let Err(why) = replay(case) {
            failed.push(format!("case {index}: {why}"));
        }
    }
    assert!(
        failed.is_empty(),
        "{} of {} cases failed:\n{}",
        failed.len(),
        cases.len(),
        failed.join("\n")
    );
}

fn replay(case: &Value) -> Result<(), String> {
    let source = case["source"].as_str().unwrap();
    let fonts: Option<Vec<FontCatalogEntry>> =
        serde_json::from_value(case["fonts"].clone()).unwrap();
    let ids: Vec<String> = serde_json::from_value(case["ids"].clone()).unwrap();
    let closes: Vec<(String, Option<String>)> = case["closes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                c["local"].as_str().unwrap().to_string(),
                c["utc"].as_str().map(str::to_string),
            )
        })
        .collect();

    let mut next = 0;
    let overrun = RefCell::new(false);
    let unrecorded = RefCell::new(Vec::<String>::new());
    let mut new_id = || {
        let id = ids.get(next).cloned().unwrap_or_else(|| {
            *overrun.borrow_mut() = true;
            String::new()
        });
        next += 1;
        id
    };
    let local_to_utc = |local: &str| match closes.iter().find(|(recorded, _)| recorded == local) {
        Some((_, utc)) => utc.clone(),
        None => {
            unrecorded.borrow_mut().push(local.to_string());
            None
        }
    };
    let result = parse_form_markdown(
        source,
        ParseContext {
            fonts: fonts.as_deref(),
            new_id: &mut new_id,
            local_to_utc: &local_to_utc,
        },
    );

    if *overrun.borrow() {
        return Err(format!(
            "asked for more than the {} recorded ids",
            ids.len()
        ));
    }
    if next != ids.len() {
        return Err(format!("used {next} of {} recorded ids", ids.len()));
    }
    if !unrecorded.borrow().is_empty() {
        return Err(format!("unrecorded close dates {:?}", unrecorded.borrow()));
    }
    if result != case["result"] {
        return Err(format!("expected {}\n  got {}", case["result"], result));
    }
    Ok(())
}
