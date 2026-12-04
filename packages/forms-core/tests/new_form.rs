//! The request that creates a form, built from forms the markdown reader
//! parsed (`tests/markdown/fixtures.json`), opened again with the keys it
//! returns and wraps.

use krypta_core::{
    SecretKey, decrypt_with_key, generate_symmetric_key, seal_public_key_from_private, unwrap_key,
};
use krypta_forms_core::{
    derive_quiz_key, matches_form_key_commitment, new_form_request, reconcile_answer_key,
};
use serde_json::{Value, json};

const FIXTURES: &str = include_str!("markdown/fixtures.json");

/// Every form the reader parsed successfully.
fn parsed_forms() -> Vec<Value> {
    let cases: Vec<Value> = serde_json::from_str(FIXTURES).unwrap();
    cases
        .into_iter()
        .filter(|case| case["result"]["ok"] == true)
        .map(|case| case["result"]["form"].clone())
        .collect()
}

fn first_form(matches: impl Fn(&Value) -> bool) -> Value {
    parsed_forms()
        .into_iter()
        .find(|form| matches(form))
        .expect("a fixture case matches")
}

/// A quiz with more than one correct option, so the sealed answer key holds
/// more than a single value.
fn quiz_form() -> Value {
    first_form(|form| {
        form["answerKey"].is_object()
            && form["answerKey"]["questions"]
                .as_object()
                .is_some_and(|questions| {
                    questions
                        .values()
                        .any(|entry| entry["correct"].as_array().is_some_and(|c| c.len() > 1))
                })
    })
}

fn open_schema(body: &Value, key: &SecretKey) -> Value {
    let schema = decrypt_with_key(body["schema_ciphertext"].as_str().unwrap(), key).unwrap();
    serde_json::from_str(&schema).unwrap()
}

#[test]
fn the_title_and_schema_open_with_the_returned_key() {
    let form = quiz_form();
    let account_key = generate_symmetric_key();
    let request = new_form_request(&form, &account_key).unwrap();

    let title = decrypt_with_key(
        request.body["title_ciphertext"].as_str().unwrap(),
        &request.form_data_key,
    )
    .unwrap();
    assert_eq!(title, form["title"].as_str().unwrap());

    let schema = open_schema(&request.body, &request.form_data_key);
    assert_eq!(schema["questions"], form["questions"]);
    assert_eq!(schema["theme"], form["theme"]);
    assert_eq!(schema["settings"], form["settings"]);
    let mut fields: Vec<&str> = schema
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    fields.sort_unstable();
    assert_eq!(
        fields,
        ["publicKeyCommitment", "questions", "settings", "theme"]
    );
}

#[test]
fn a_description_is_carried_in_the_schema() {
    let form = first_form(|form| form["description"].is_string());
    let request = new_form_request(&form, &generate_symmetric_key()).unwrap();
    let schema = open_schema(&request.body, &request.form_data_key);
    assert_eq!(schema["description"], form["description"]);
}

#[test]
fn a_blank_description_is_left_out() {
    let mut form = quiz_form();
    form["description"] = json!(" \n\u{feff} ");
    let request = new_form_request(&form, &generate_symmetric_key()).unwrap();
    let schema = open_schema(&request.body, &request.form_data_key);
    assert!(schema.get("description").is_none());
}

#[test]
fn both_keys_unwrap_with_the_account_key() {
    let account_key = generate_symmetric_key();
    let request = new_form_request(&quiz_form(), &account_key).unwrap();

    let data_key = unwrap_key(
        request.body["wrapped_form_data_key"].as_str().unwrap(),
        &account_key,
    )
    .unwrap();
    assert_eq!(*data_key.to_base64(), *request.form_data_key.to_base64());
    unwrap_key(
        request.body["wrapped_form_private_key"].as_str().unwrap(),
        &account_key,
    )
    .unwrap();

    let other = generate_symmetric_key();
    assert!(
        unwrap_key(
            request.body["wrapped_form_data_key"].as_str().unwrap(),
            &other
        )
        .is_err()
    );
}

#[test]
fn the_schema_commits_to_the_public_key() {
    let account_key = generate_symmetric_key();
    let request = new_form_request(&quiz_form(), &account_key).unwrap();
    let public_key = request.body["form_public_key"].as_str().unwrap();

    let schema = open_schema(&request.body, &request.form_data_key);
    assert!(matches_form_key_commitment(
        public_key,
        schema["publicKeyCommitment"].as_str().unwrap()
    ));

    let private_key = unwrap_key(
        request.body["wrapped_form_private_key"].as_str().unwrap(),
        &account_key,
    )
    .unwrap();
    assert_eq!(seal_public_key_from_private(&private_key), public_key);
}

#[test]
fn every_form_has_fresh_keys() {
    let form = quiz_form();
    let account_key = generate_symmetric_key();
    let first = new_form_request(&form, &account_key).unwrap();
    let second = new_form_request(&form, &account_key).unwrap();
    assert_ne!(
        first.body["form_public_key"],
        second.body["form_public_key"]
    );
    assert_ne!(
        *first.form_data_key.to_base64(),
        *second.form_data_key.to_base64()
    );
}

#[test]
fn the_answer_key_opens_under_the_quiz_key() {
    let form = quiz_form();
    let account_key = generate_symmetric_key();
    let request = new_form_request(&form, &account_key).unwrap();
    let private_key = unwrap_key(
        request.body["wrapped_form_private_key"].as_str().unwrap(),
        &account_key,
    )
    .unwrap();

    let opened = decrypt_with_key(
        request.body["answer_key_ciphertext"].as_str().unwrap(),
        &derive_quiz_key(&private_key),
    )
    .unwrap();
    let opened: Value = serde_json::from_str(&opened).unwrap();
    let reconciled = reconcile_answer_key(&form["questions"], &form["answerKey"]).unwrap();
    assert_eq!(opened, reconciled);
    // Never under the form data key, which goes into the link.
    assert!(
        decrypt_with_key(
            request.body["answer_key_ciphertext"].as_str().unwrap(),
            &request.form_data_key,
        )
        .is_err()
    );
}

#[test]
fn the_answer_key_is_reconciled_before_it_is_sealed() {
    let mut form = quiz_form();
    form["answerKey"]["questions"]["gone"] = json!({ "points": 2 });
    let account_key = generate_symmetric_key();
    let request = new_form_request(&form, &account_key).unwrap();
    let private_key = unwrap_key(
        request.body["wrapped_form_private_key"].as_str().unwrap(),
        &account_key,
    )
    .unwrap();
    let opened = decrypt_with_key(
        request.body["answer_key_ciphertext"].as_str().unwrap(),
        &derive_quiz_key(&private_key),
    )
    .unwrap();
    let opened: Value = serde_json::from_str(&opened).unwrap();
    assert!(opened["questions"].get("gone").is_none());
    assert_eq!(opened, quiz_form()["answerKey"]);
}

#[test]
fn a_form_without_a_quiz_sends_no_answer_key() {
    let form = first_form(|form| form["answerKey"].is_null());
    let request = new_form_request(&form, &generate_symmetric_key()).unwrap();
    assert!(request.body.get("answer_key_ciphertext").is_none());
}

#[test]
fn settings_are_carried_as_plaintext_fields() {
    let limited =
        first_form(|form| form["closesAt"].is_string() && form["maxResponses"].is_number());
    let request = new_form_request(&limited, &generate_symmetric_key()).unwrap();
    assert_eq!(request.body["closes_at"], limited["closesAt"]);
    assert_eq!(request.body["max_responses"], limited["maxResponses"]);

    let switched = first_form(|form| {
        form["allowResponseEditing"] == true
            && form["acceptingResponses"] == false
            && form["notifyOnResponse"] == false
    });
    let request = new_form_request(&switched, &generate_symmetric_key()).unwrap();
    assert_eq!(request.body["allow_response_editing"], true);
    assert_eq!(request.body["accepting_responses"], false);
    assert_eq!(request.body["notify_on_response"], false);
    // Absent limits are sent as null, not left out.
    assert_eq!(request.body.get("closes_at"), Some(&Value::Null));
    assert_eq!(request.body.get("max_responses"), Some(&Value::Null));
}

#[test]
fn the_body_has_exactly_the_create_fields() {
    let request = new_form_request(&quiz_form(), &generate_symmetric_key()).unwrap();
    let mut fields: Vec<&str> = request
        .body
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    fields.sort_unstable();
    assert_eq!(
        fields,
        [
            "accepting_responses",
            "allow_response_editing",
            "answer_key_ciphertext",
            "closes_at",
            "form_public_key",
            "max_responses",
            "notify_on_response",
            "schema_ciphertext",
            "title_ciphertext",
            "wrapped_form_data_key",
            "wrapped_form_private_key",
        ]
    );
}

#[test]
fn a_form_that_is_not_a_parsed_form_is_refused() {
    let account_key = generate_symmetric_key();
    assert!(new_form_request(&json!(null), &account_key).is_err());
    let mut form = quiz_form();
    form.as_object_mut().unwrap().remove("questions");
    assert!(new_form_request(&form, &account_key).is_err());
}

#[test]
fn the_readers_answer_keys_are_already_reconciled() {
    let mut quizzes = 0;
    for form in parsed_forms() {
        if form["answerKey"].is_null() {
            continue;
        }
        quizzes += 1;
        let reconciled = reconcile_answer_key(&form["questions"], &form["answerKey"]).unwrap();
        assert_eq!(reconciled, form["answerKey"]);
    }
    assert!(quizzes > 0);
}
