//! The request that creates a form, built from forms the markdown reader
//! parsed (`tests/markdown/fixtures.json`), opened again with the keys it
//! returns and wraps.

use krypta_core::{
    Error, FormKeys, SecretKey, decrypt_with_key, generate_symmetric_key,
    seal_public_key_from_private,
};
use krypta_forms_core::{
    MemberGrant, derive_quiz_key, matches_form_key_commitment, new_form_request, open_member_grant,
    reconcile_answer_key,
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

const FORM_ID: &str = "8f14e45f-ceea-4e7a-9b1d-2c6f0a3b5d71";

fn open_grant(body: &Value, account_key: &SecretKey, form_id: &str) -> Result<FormKeys, Error> {
    let field = |name: &str| body[name].as_str().map(str::to_owned);
    open_member_grant(
        &MemberGrant {
            membership_state: "active".into(),
            key_scheme: Some("master_wrap_v1".into()),
            encrypted_form_data_key: field("wrapped_form_data_key"),
            encrypted_form_private_key: field("wrapped_form_private_key"),
            key_pin: None,
        },
        account_key,
        None,
        form_id,
    )
}

fn open_keys(body: &Value, account_key: &SecretKey) -> FormKeys {
    open_grant(body, account_key, FORM_ID).unwrap()
}

fn open_schema(body: &Value, key: &SecretKey) -> Value {
    let schema = decrypt_with_key(body["schema_ciphertext"].as_str().unwrap(), key).unwrap();
    serde_json::from_str(&schema).unwrap()
}

#[test]
fn the_title_and_schema_open_with_the_returned_key() {
    let form = quiz_form();
    let account_key = generate_symmetric_key();
    let request = new_form_request(&form, &account_key, FORM_ID).unwrap();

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
    let request = new_form_request(&form, &generate_symmetric_key(), FORM_ID).unwrap();
    let schema = open_schema(&request.body, &request.form_data_key);
    assert_eq!(schema["description"], form["description"]);
}

#[test]
fn a_blank_description_is_left_out() {
    let mut form = quiz_form();
    form["description"] = json!(" \n\u{feff} ");
    let request = new_form_request(&form, &generate_symmetric_key(), FORM_ID).unwrap();
    let schema = open_schema(&request.body, &request.form_data_key);
    assert!(schema.get("description").is_none());
}

#[test]
fn both_keys_open_for_the_account_and_the_form_alone() {
    let account_key = generate_symmetric_key();
    let request = new_form_request(&quiz_form(), &account_key, FORM_ID).unwrap();
    assert_eq!(request.body["id"], FORM_ID);

    let keys = open_keys(&request.body, &account_key);
    assert_eq!(
        *keys.form_data_key.to_base64(),
        *request.form_data_key.to_base64()
    );

    let refused = |account_key: &SecretKey, form_id: &str| {
        open_grant(&request.body, account_key, form_id).err()
    };
    assert_eq!(
        refused(&generate_symmetric_key(), FORM_ID),
        Some(Error::KeyMismatch)
    );
    assert_eq!(
        refused(&account_key, "0e5b1a52-3f0c-4c9e-8a64-7d1f2b9c4e10"),
        Some(Error::KeyMismatch)
    );
}

#[test]
fn swapped_key_columns_do_not_open() {
    let account_key = generate_symmetric_key();
    let mut body = new_form_request(&quiz_form(), &account_key, FORM_ID)
        .unwrap()
        .body;
    let data = body["wrapped_form_data_key"].take();
    let private = body["wrapped_form_private_key"].take();
    body["wrapped_form_data_key"] = private;
    body["wrapped_form_private_key"] = data;
    assert_eq!(
        open_grant(&body, &account_key, FORM_ID).err(),
        Some(Error::KeyMismatch)
    );
}

#[test]
fn a_form_id_that_cannot_name_one_form_is_refused() {
    for form_id in ["", "a\0b"] {
        assert!(new_form_request(&quiz_form(), &generate_symmetric_key(), form_id).is_err());
    }
}

#[test]
fn the_schema_commits_to_the_public_key() {
    let account_key = generate_symmetric_key();
    let request = new_form_request(&quiz_form(), &account_key, FORM_ID).unwrap();
    let public_key = request.body["form_public_key"].as_str().unwrap();

    let schema = open_schema(&request.body, &request.form_data_key);
    assert!(matches_form_key_commitment(
        public_key,
        schema["publicKeyCommitment"].as_str().unwrap()
    ));

    let private_key = open_keys(&request.body, &account_key).form_private_key;
    assert_eq!(seal_public_key_from_private(&private_key), public_key);
}

#[test]
fn every_form_has_fresh_keys() {
    let form = quiz_form();
    let account_key = generate_symmetric_key();
    let first = new_form_request(&form, &account_key, FORM_ID).unwrap();
    let second = new_form_request(&form, &account_key, FORM_ID).unwrap();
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
    let request = new_form_request(&form, &account_key, FORM_ID).unwrap();
    let private_key = open_keys(&request.body, &account_key).form_private_key;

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
    let request = new_form_request(&form, &account_key, FORM_ID).unwrap();
    let private_key = open_keys(&request.body, &account_key).form_private_key;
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
    let request = new_form_request(&form, &generate_symmetric_key(), FORM_ID).unwrap();
    assert!(request.body.get("answer_key_ciphertext").is_none());
}

#[test]
fn settings_are_carried_as_plaintext_fields() {
    let limited =
        first_form(|form| form["closesAt"].is_string() && form["maxResponses"].is_number());
    let request = new_form_request(&limited, &generate_symmetric_key(), FORM_ID).unwrap();
    assert_eq!(request.body["closes_at"], limited["closesAt"]);
    assert_eq!(request.body["max_responses"], limited["maxResponses"]);

    let switched = first_form(|form| {
        form["allowResponseEditing"] == true
            && form["acceptingResponses"] == false
            && form["notifyOnResponse"] == false
    });
    let request = new_form_request(&switched, &generate_symmetric_key(), FORM_ID).unwrap();
    assert_eq!(request.body["allow_response_editing"], true);
    assert_eq!(request.body["accepting_responses"], false);
    assert_eq!(request.body["notify_on_response"], false);
    // Absent limits are sent as null, not left out.
    assert_eq!(request.body.get("closes_at"), Some(&Value::Null));
    assert_eq!(request.body.get("max_responses"), Some(&Value::Null));
}

#[test]
fn the_body_has_exactly_the_create_fields() {
    let request = new_form_request(&quiz_form(), &generate_symmetric_key(), FORM_ID).unwrap();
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
            "id",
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
    assert!(new_form_request(&json!(null), &account_key, FORM_ID).is_err());
    let mut form = quiz_form();
    form.as_object_mut().unwrap().remove("questions");
    assert!(new_form_request(&form, &account_key, FORM_ID).is_err());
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
