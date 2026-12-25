//! Browser bindings for the parts of `krypta-core` only a form creator uses:
//! the markdown form reader and the request that creates a form. A second
//! module beside `krypta-core-wasm`, so the module every page loads (a
//! respondent's and sign-in's included) does not carry the parser.
//!
//! Keys cross as base64 strings and structured values (the font catalogue, a
//! parsed form, a create-form request) as JSON strings; the reader calls back
//! into JavaScript for question ids and for the creator's time zone. Every
//! binding returns a `JsError` with a fixed message, never a panic message,
//! and no message carries key material or any part of a markdown file.
//!
//! Like the core, this runs only in the user's own browser with the user's own
//! key (see "Sealing to a public key" in the root CLAUDE.md).

use std::cell::Cell;

use js_sys::{Function, Object, Reflect};
use krypta_core::{Error, SecretKey};
use krypta_forms_core::{FontCatalogEntry, ParseContext};
use wasm_bindgen::prelude::*;

// getrandom backends: see Cargo.toml. They are linked for their features only.
use getrandom_02 as _;
use getrandom_03 as _;
use getrandom_04 as _;

/// The messages `krypta-core-wasm` gives the same errors, so a caller sees one
/// vocabulary whichever module failed.
fn generic(e: Error) -> JsError {
    JsError::new(match e {
        Error::Decode => "invalid encoded value",
        Error::Open => "could not open the data",
        Error::Malformed => "malformed data",
        Error::InvalidInput => "invalid input",
        Error::NotReady => "not ready",
        Error::KeyMismatch => "key mismatch",
        Error::Unsupported => "unsupported",
    })
}

fn s(text: &str) -> JsValue {
    JsValue::from_str(text)
}

/// Reads a markdown form file: `fonts_json` is the font catalogue as a JSON
/// array (None when it could not be loaded), `new_id` returns a fresh question
/// id, and `local_to_utc` turns a local `YYYY-MM-DDTHH:MM` into a UTC ISO
/// string, or null when the creator's clock does not have that moment.
/// Returns the core's result as JSON: `{ ok: true, form }` or
/// `{ ok: false, problems }`.
///
/// The callbacks cannot fail inside the core, so a callback that throws or
/// returns the wrong type is remembered, the parse finishes on a placeholder,
/// and the binding then fails with a fixed message. Neither a thrown value nor
/// a `serde_json` message is forwarded: either could quote the file.
#[wasm_bindgen(js_name = parseFormMarkdown)]
pub fn parse_form_markdown(
    source: &str,
    fonts_json: Option<String>,
    new_id: &Function,
    local_to_utc: &Function,
) -> Result<String, JsError> {
    let fonts: Option<Vec<FontCatalogEntry>> = fonts_json
        .as_deref()
        .map(serde_json::from_str)
        .transpose()
        .map_err(|_| JsError::new("invalid font catalogue"))?;
    let callback_failed = Cell::new(false);
    let mut next_id = || match new_id
        .call0(&JsValue::NULL)
        .ok()
        .and_then(|v| v.as_string())
    {
        Some(id) => id,
        None => {
            callback_failed.set(true);
            String::new()
        }
    };
    let to_utc = |local: &str| match local_to_utc.call1(&JsValue::NULL, &s(local)) {
        Ok(value) if value.is_null() || value.is_undefined() => None,
        Ok(value) => value.as_string().or_else(|| {
            callback_failed.set(true);
            None
        }),
        Err(_) => {
            callback_failed.set(true);
            None
        }
    };
    let result = krypta_forms_core::parse_form_markdown(
        source,
        ParseContext {
            fonts: fonts.as_deref(),
            new_id: &mut next_id,
            local_to_utc: &to_utc,
        },
    );
    if callback_failed.get() {
        return Err(JsError::new("a markdown reader callback failed"));
    }
    serde_json::to_string(&result).map_err(|_| generic(Error::Malformed))
}

/// Returns `{ bodyJson, formDataKey }`: the body of `POST /forms` as JSON, and
/// the form data key its title and schema are encrypted under. `form_start`
/// is the form as JSON, exactly the shape `parseFormMarkdown` returns under
/// "form"; a missing or mistyped field is "malformed data". `form_id` is a fresh
/// v4 UUID, which the owner's wrapped keys are bound to.
#[wasm_bindgen(js_name = newFormRequest)]
pub fn new_form_request(
    form_start_json: &str,
    account_key_b64: &str,
    form_id: &str,
) -> Result<Object, JsError> {
    let account_key = SecretKey::from_base64(account_key_b64).map_err(generic)?;
    let form_start: serde_json::Value =
        serde_json::from_str(form_start_json).map_err(|_| generic(Error::Malformed))?;
    let request =
        krypta_forms_core::new_form_request(&form_start, &account_key, form_id).map_err(generic)?;
    let body = serde_json::to_string(&request.body).map_err(|_| generic(Error::Malformed))?;
    let out = Object::new();
    // Setting a property on a fresh plain object cannot fail.
    let _ = Reflect::set(&out, &s("bodyJson"), &s(&body));
    let _ = Reflect::set(
        &out,
        &s("formDataKey"),
        &s(&request.form_data_key.to_base64()),
    );
    Ok(out)
}

/// The markdown format's shared vocabulary and limits, as the core holds them.
#[wasm_bindgen(js_name = formFormatJson)]
pub fn form_format_json() -> String {
    krypta_forms_core::form_format_json().to_owned()
}
