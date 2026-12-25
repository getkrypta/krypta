//! `createForm` in `apps/web/lib/create-form.ts`, without the request itself:
//! the body that creates a form with brand-new keys, built from a parsed form.
//! The caller sends it; this crate only computes.

use serde_json::{Map, Value, json};

use krypta_core::{
    Error, Result, SecretKey, encrypt_with_key, generate_seal_key_pair, generate_symmetric_key,
    is_js_whitespace,
};

use crate::answer_key::reconcile_answer_key;
use crate::grants::seal_owner_grant;
use crate::keys::{derive_quiz_key, form_key_commitment};

/// The body of `POST /forms`, and the form data key its title and schema are
/// encrypted under, which the caller needs for the form's links.
pub struct NewFormRequest {
    pub body: Value,
    pub form_data_key: SecretKey,
}

/// `normalizeFormDescription` in `apps/web/lib/form-description.ts`: the text
/// exactly as written, or None when it is missing or blank (by JavaScript's
/// `trim()`), so a form with no description serialises without the field.
fn normalize_form_description(value: Option<&Value>) -> Option<&str> {
    value
        .and_then(Value::as_str)
        .filter(|text| !text.trim_matches(is_js_whitespace).is_empty())
}

fn field<'a>(form: &'a Value, name: &str) -> Result<&'a Value> {
    form.get(name).ok_or(Error::Malformed)
}

fn switch(form: &Value, name: &str) -> Result<bool> {
    field(form, name)?.as_bool().ok_or(Error::Malformed)
}

/// The request that creates `form_start`, exactly the JSON
/// `parse_form_markdown` returns under "form", with keys generated here and
/// wrapped under `account_key`.
///
/// `form_id` is a fresh random UUID (v4) from the caller, lowercase and
/// hyphenated. It is chosen here rather than by the API because the owner's
/// grant is bound to it, and the grant is part of the same request.
pub fn new_form_request(
    form_start: &Value,
    account_key: &SecretKey,
    form_id: &str,
) -> Result<NewFormRequest> {
    let title = field(form_start, "title")?
        .as_str()
        .ok_or(Error::Malformed)?;
    let questions = field(form_start, "questions")?;
    if !questions.is_array() {
        return Err(Error::Malformed);
    }
    let theme = field(form_start, "theme")?;
    let settings = field(form_start, "settings")?;
    let answer_key = field(form_start, "answerKey")?;
    let closes_at = field(form_start, "closesAt")?;
    let max_responses = field(form_start, "maxResponses")?;
    let allow_response_editing = switch(form_start, "allowResponseEditing")?;
    let accepting_responses = switch(form_start, "acceptingResponses")?;
    let notify_on_response = switch(form_start, "notifyOnResponse")?;
    if !(closes_at.is_null() || closes_at.is_string())
        || !(max_responses.is_null() || max_responses.is_number())
        || !(answer_key.is_null() || answer_key.is_object())
    {
        return Err(Error::Malformed);
    }

    let form_data_key = generate_symmetric_key();
    let key_pair = generate_seal_key_pair();

    // Binds the key respondents seal to into the schema the link's key
    // authenticates, so a key swapped in the database is refused. The
    // commitment is to the key pair generated just above, never to a key
    // passed in.
    let mut schema = Map::new();
    if let Some(description) = normalize_form_description(form_start.get("description")) {
        schema.insert("description".into(), Value::from(description));
    }
    schema.insert("questions".into(), questions.clone());
    schema.insert("theme".into(), theme.clone());
    schema.insert("settings".into(), settings.clone());
    schema.insert(
        "publicKeyCommitment".into(),
        Value::from(form_key_commitment(&key_pair.public_key)?),
    );
    let schema = serde_json::to_string(&Value::Object(schema)).map_err(|_| Error::Malformed)?;

    let grant = seal_owner_grant(&form_data_key, &key_pair.private_key, account_key, form_id)?;

    let mut body = json!({
        "id": form_id,
        "title_ciphertext": encrypt_with_key(title, &form_data_key),
        "schema_ciphertext": encrypt_with_key(&schema, &form_data_key),
        "form_public_key": key_pair.public_key,
        "wrapped_form_private_key": grant.encrypted_form_private_key,
        "wrapped_form_data_key": grant.encrypted_form_data_key,
        // The confirmation message and one-response-per-person are not here:
        // they sit in `settings`, inside the encrypted schema.
        "allow_response_editing": allow_response_editing,
        "accepting_responses": accepting_responses,
        "closes_at": closes_at,
        "max_responses": max_responses,
        "notify_on_response": notify_on_response,
    });
    // Sealed under the key derived from the private key just generated, never
    // under the form data key that goes into the link. A form with no quiz
    // leaves the field out rather than sending null.
    if !answer_key.is_null() {
        let reconciled = reconcile_answer_key(questions, answer_key)?;
        let reconciled = serde_json::to_string(&reconciled).map_err(|_| Error::Malformed)?;
        body["answer_key_ciphertext"] = Value::from(encrypt_with_key(
            &reconciled,
            &derive_quiz_key(&key_pair.private_key),
        ));
    }

    Ok(NewFormRequest {
        body,
        form_data_key,
    })
}
