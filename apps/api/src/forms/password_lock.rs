//! The password a form may ask for before it opens, and the one gate every
//! public route goes through.
//!
//! This is access control, not encryption. The form's content is protected by
//! the link key exactly as it was before; the lock adds a second thing a
//! respondent must hold, and the server is what enforces it. The server never
//! receives the password: the browser derives a 32-byte check value from it
//! (Argon2id, then BLAKE2b, salted by the form id) and `forms.access_password_hash`
//! holds the Argon2 hash of that value, the way the login verifier is stored.
//!
//! A correct check value at `POST /forms/:id/unlock` buys a pass: 32 random
//! bytes the browser keeps in the tab's sessionStorage and sends back in the
//! `X-Form-Pass` header. Only its SHA-256 is kept, in Redis, mapped to the form
//! and the `access_generation` it was issued under, so a Redis dump yields no
//! usable pass and changing or removing the password ends every pass at once.
//!
//! Four routes call `check` and nothing else decides: the public fetch,
//! submission, attachment upload and the header image. Editing a submitted
//! response is deliberately not gated: the edit token already proves the
//! caller got in once.

use axum::extract::State;
use axum::http::HeaderMap;
use redis::AsyncCommands;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{
    accounts::auth::extractor::SessionUser,
    client_ip::ClientIp,
    error::{ApiError, ApiJson, ApiPath, ApiResponse, ApiResult},
    forms::access::FormAccess,
    state::AppState,
};

/// The header a pass travels in. Not a cookie: the privacy page lists every
/// cookie the site sets, and the pass lives only as long as the tab.
pub const FORM_PASS_HEADER: &str = "x-form-pass";
const RESPONSE_TOKEN_HEADER: &str = "x-response-token";
/// How long a pass lasts. Long enough to fill in a long form with breaks, and
/// short enough that a pass copied out of a tab does not outlive the day.
const FORM_PASS_TTL_SECS: u64 = 12 * 60 * 60;
const FORM_PASS_BYTES: usize = 32;
/// Password guesses one source may make against one form. Every guess costs
/// an Argon2 verification here, so this is also what bounds the work a caller
/// can make the server do.
const UNLOCKS_PER_SOURCE_PER_FORM_PER_MINUTE: u32 = 10;
/// Guesses against one form from every source together. The per-source limit
/// runs first, so one caller refused there does not spend this shared budget.
const UNLOCKS_PER_FORM_PER_MINUTE: u32 = 100;

fn sha256_hex(value: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(value.as_bytes());
    format!("{:x}", hasher.finalize())
}

fn pass_key(pass: &str) -> String {
    format!("form_pass:{}", sha256_hex(pass))
}

fn pass_value(form_id: Uuid, generation: i32) -> String {
    format!("{form_id}:{generation}")
}

/// A pass is exactly what `unlock_form` mints; anything else is not one, and
/// is ignored rather than looked up.
fn well_formed_pass(raw: &str) -> bool {
    base64::Engine::decode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, raw)
        .is_ok_and(|bytes| bytes.len() == FORM_PASS_BYTES)
}

/// What the gate decided about one request.
pub(crate) struct Gate {
    /// Whether the form has a password at all.
    pub locked: bool,
    /// Whether this request may go on.
    pub admitted: bool,
}

/// The single gate for a locked form.
///
/// Whether a response's edit token may stand in for a pass. The edit page
/// sends one to read the form, its header image and to upload a replacement
/// file, so those routes accept it. Submitting a new response does not: an
/// edit link exists to revise one answer, not to keep taking new ones
/// without the password.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum EditToken {
    Admits,
    Ignored,
}

/// A form with no password always admits. A locked one admits a request that
/// carries any of three things: the session of an active member of the form
/// (any role, so the dashboard is unaffected), a pass for this form's current
/// generation, or the edit token of a response to this form (whoever holds one
/// already got in). A form that does not exist admits too, so each caller
/// keeps answering a missing form exactly as it did before.
///
/// Read through the pool, outside any transaction the caller holds. A password
/// set a moment after this read lets one in-flight request through, which is
/// the same window as a request that arrived a moment earlier.
pub(crate) async fn check(
    state: &mut AppState,
    form_id: Uuid,
    session: Option<&SessionUser>,
    headers: &HeaderMap,
    edit_token: EditToken,
) -> Result<Gate, ApiError> {
    let row = sqlx::query!(
        r#"SELECT access_password_hash IS NOT NULL AS "locked!", access_generation
           FROM forms WHERE id = $1"#,
        form_id,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?;
    let Some(row) = row else {
        return Ok(Gate {
            locked: false,
            admitted: true,
        });
    };
    if !row.locked {
        return Ok(Gate {
            locked: false,
            admitted: true,
        });
    }
    let admitted = admits(
        state,
        form_id,
        row.access_generation,
        session,
        headers,
        edit_token,
    )
    .await?;
    Ok(Gate {
        locked: true,
        admitted,
    })
}

/// `check`, refusing with `form_locked` when the request does not get through.
pub(crate) async fn require(
    state: &mut AppState,
    form_id: Uuid,
    session: Option<&SessionUser>,
    headers: &HeaderMap,
    edit_token: EditToken,
) -> Result<Gate, ApiError> {
    let gate = check(state, form_id, session, headers, edit_token).await?;
    if !gate.admitted {
        return Err(ApiError::FormLocked);
    }
    Ok(gate)
}

/// The gate's decision for a form the caller has already read and found
/// locked, at the generation that read returned. For a route that reads the
/// form row anyway and should not read it twice.
pub(crate) async fn admits(
    state: &mut AppState,
    form_id: Uuid,
    generation: i32,
    session: Option<&SessionUser>,
    headers: &HeaderMap,
    edit_token: EditToken,
) -> Result<bool, ApiError> {
    // Cheapest first: one Redis read.
    if let Some(pass) = headers
        .get(FORM_PASS_HEADER)
        .and_then(|value| value.to_str().ok())
        .filter(|pass| well_formed_pass(pass))
    {
        let stored: Option<String> = state
            .redis
            .get(pass_key(pass))
            .await
            .map_err(|error| ApiError::Internal(error.into()))?;
        if stored.as_deref() == Some(pass_value(form_id, generation).as_str()) {
            return Ok(true);
        }
    }

    if let Some(token) = (edit_token == EditToken::Admits)
        .then(|| headers.get(RESPONSE_TOKEN_HEADER))
        .flatten()
        .and_then(|value| value.to_str().ok())
        .filter(|token| !token.is_empty())
    {
        // The same hash `submit_response` stores and `update_response` looks
        // up, so a token is valid here exactly when it would open the edit.
        let holds_response = sqlx::query_scalar!(
            r#"SELECT EXISTS(
                   SELECT 1 FROM responses WHERE form_id = $1 AND edit_token_hash = $2
               ) AS "exists!""#,
            form_id,
            sha256_hex(token),
        )
        .fetch_one(&state.db)
        .await
        .map_err(|error| ApiError::Internal(error.into()))?;
        if holds_response {
            return Ok(true);
        }
    }

    if let Some(user) = session {
        let member = FormAccess::load(&state.db, form_id, user.user_id)
            .await
            .map_err(|error| ApiError::Internal(error.into()))?
            .is_some_and(|access| access.require_read().is_ok());
        if member {
            return Ok(true);
        }
    }

    Ok(false)
}

#[derive(Deserialize)]
pub struct UnlockBody {
    verifier: String,
}

/// `POST /forms/:id/unlock`: trades the password's check value for a pass.
///
/// Order matters. The shape check runs first so a garbage body spends no
/// budget; both limits run before the form is read, so a refused guess costs a
/// Redis call and no Argon2 work. A missing form, one being deleted and one
/// with no password all answer `404`; a wrong check value answers
/// `form_locked`, the same refusal the gated routes give.
pub async fn unlock_form(
    State(mut state): State<AppState>,
    ClientIp(client_ip): ClientIp,
    ApiPath(form_id): ApiPath<Uuid>,
    ApiJson(body): ApiJson<UnlockBody>,
) -> ApiResult<serde_json::Value> {
    crate::accounts::auth::routes::validate_verifier(&body.verifier)?;

    for (key, limit) in [
        (
            format!("form_unlock:{form_id}:source:{client_ip}"),
            UNLOCKS_PER_SOURCE_PER_FORM_PER_MINUTE,
        ),
        (
            format!("form_unlock:{form_id}"),
            UNLOCKS_PER_FORM_PER_MINUTE,
        ),
    ] {
        let allowed = crate::rate_limit::check_rate_limit(&mut state.redis, &key, limit, 60)
            .await
            .map_err(ApiError::Internal)?;
        if !allowed {
            return Err(ApiError::RateLimited);
        }
    }
    crate::forms::takedown::require_available(&state.db, form_id).await?;

    let row = sqlx::query!(
        "SELECT access_password_hash, access_generation
         FROM forms WHERE id = $1 AND deletion_started_at IS NULL",
        form_id,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?
    .ok_or(ApiError::NotFound)?;
    let Some(stored_hash) = row.access_password_hash else {
        return Err(ApiError::NotFound);
    };

    let correct = crate::accounts::password::verify_auth_verifier(&body.verifier, &stored_hash)
        .map_err(ApiError::Internal)?;
    if !correct {
        return Err(ApiError::FormLocked);
    }

    let mut pass_bytes = [0u8; FORM_PASS_BYTES];
    rand::fill(&mut pass_bytes);
    let pass = base64::Engine::encode(
        &base64::engine::general_purpose::URL_SAFE_NO_PAD,
        pass_bytes,
    );
    let _: () = state
        .redis
        .set_ex(
            pass_key(&pass),
            pass_value(form_id, row.access_generation),
            FORM_PASS_TTL_SECS,
        )
        .await
        .map_err(|error| ApiError::Internal(error.into()))?;

    Ok(ApiResponse::ok(serde_json::json!({ "pass": pass })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_minted_shape_counts_as_a_pass() {
        let minted = base64::Engine::encode(
            &base64::engine::general_purpose::URL_SAFE_NO_PAD,
            [7u8; FORM_PASS_BYTES],
        );
        assert!(well_formed_pass(&minted));
        assert!(!well_formed_pass(""));
        assert!(!well_formed_pass("not a pass"));
        assert!(!well_formed_pass(&minted[..minted.len() - 2]));
    }

    #[test]
    fn a_pass_is_bound_to_its_form_and_generation() {
        let form = Uuid::new_v4();
        assert_ne!(pass_value(form, 0), pass_value(form, 1));
        assert_ne!(pass_value(form, 0), pass_value(Uuid::new_v4(), 0));
    }
}
