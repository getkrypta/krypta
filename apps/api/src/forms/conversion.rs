//! Turning an email account into a private one. The routes are here rather
//! than under `accounts` because half the work is on forms: the invitations
//! that hold the address, and the ones this account sent to other people's.
//! The account's half is `accounts/auth/conversion.rs`.

use axum::{Router, extract::State, response::Response, routing::post};
use axum_extra::extract::CookieJar;
use serde::Deserialize;
use serde_json::json;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::{
    accounts::{
        auth::{conversion, extractor::SessionUser},
        billing::routes::close_open_checkout,
    },
    error::{ApiError, ApiJson, ApiResponse, ApiResult},
    forms::sharing::invitations::delete_email_invitations,
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/account/convert/start", post(start))
        .route("/api/v1/account/convert/finish", post(finish))
}

#[derive(Deserialize)]
pub struct StartBody {
    reauthentication_receipt: String,
    /// Wanted when two-factor is on and this session was never asked for it.
    totp_code: Option<String>,
}

pub async fn start(
    State(mut state): State<AppState>,
    user: SessionUser,
    jar: CookieJar,
    ApiJson(body): ApiJson<StartBody>,
) -> ApiResult<serde_json::Value> {
    let account = conversion::require_convertible(&state, user.user_id).await?;
    let mut connection = state
        .db
        .acquire()
        .await
        .map_err(|error| ApiError::Internal(error.into()))?;
    require_no_waiting_membership(&mut connection, user.user_id).await?;
    drop(connection);
    conversion::start(
        &mut state,
        &user,
        &jar,
        account,
        &body.reauthentication_receipt,
        body.totp_code.as_deref(),
    )
    .await?;
    Ok(ApiResponse::ok(json!({
        "expires_in_seconds": conversion::CODE_TTL_SECONDS,
    })))
}

#[derive(Deserialize)]
pub struct FinishBody {
    code: String,
    code_verifier: String,
    wrapped_account_key: String,
}

pub async fn finish(
    State(mut state): State<AppState>,
    user: SessionUser,
    jar: CookieJar,
    ApiJson(body): ApiJson<FinishBody>,
) -> Result<Response, ApiError> {
    let authorized = conversion::authorize(
        &mut state,
        &user,
        &jar,
        &body.code,
        &body.code_verifier,
        body.wrapped_account_key,
    )
    .await?;
    let closed_checkout = close_open_checkout(&state, user.user_id).await?;

    // An invitation or a form can appear between finding what to lock and
    // locking the account. Starting over is the only way to lock it in order.
    for _ in 0..5 {
        let mut transaction = state
            .db
            .begin()
            .await
            .map_err(|error| ApiError::Internal(error.into()))?;
        let forms = lock_and_clean_forms(&mut transaction, user.user_id).await?;
        conversion::lock_account(&mut transaction, &authorized).await?;
        let now = related_forms(&mut transaction, user.user_id).await?;
        if now.iter().any(|form_id| !forms.contains(form_id)) {
            continue;
        }
        let generation =
            conversion::convert(&mut transaction, &authorized, closed_checkout.as_deref()).await?;
        transaction
            .commit()
            .await
            .map_err(|error| ApiError::Internal(error.into()))?;
        return conversion::sign_in_again(&mut state, jar, authorized, generation).await;
    }
    Err(ApiError::Conflict)
}

/// A membership waiting for keys was approved under the address, so its owner
/// could no longer check it. The person finishes joining or leaves first.
async fn require_no_waiting_membership(
    connection: &mut sqlx::PgConnection,
    user_id: Uuid,
) -> Result<(), ApiError> {
    let waiting = sqlx::query_scalar!(
        r#"SELECT EXISTS (
               SELECT 1 FROM form_members WHERE user_id = $1 AND state = 'awaiting_keys'
           ) AS "waiting!""#,
        user_id,
    )
    .fetch_one(connection)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?;
    if waiting {
        Err(ApiError::MembershipAwaitingKeys)
    } else {
        Ok(())
    }
}

/// Every form this account is on, or that has an invitation for it.
async fn related_forms(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
) -> Result<Vec<Uuid>, ApiError> {
    sqlx::query_scalar!(
        r#"SELECT form_id AS "form_id!" FROM form_members WHERE user_id = $1
           UNION
           SELECT form_id FROM form_invitations
           WHERE kind = 'email'
             AND (recipient_user_id = $1
                  OR invited_email = (SELECT email FROM users WHERE id = $1))"#,
        user_id,
    )
    .fetch_all(&mut **transaction)
    .await
    .map_err(|error| ApiError::Internal(error.into()))
}

/// Locks those forms, then takes the address off them, and off the forms this
/// account owns the addresses it invited. Returns the forms it locked.
async fn lock_and_clean_forms(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
) -> Result<Vec<Uuid>, ApiError> {
    let internal = |error: sqlx::Error| ApiError::Internal(error.into());
    let forms = related_forms(transaction, user_id).await?;
    sqlx::query!(
        "SELECT id FROM forms WHERE id = ANY($1) ORDER BY id FOR UPDATE",
        &forms,
    )
    .fetch_all(&mut **transaction)
    .await
    .map_err(internal)?;
    require_no_waiting_membership(transaction, user_id).await?;

    sqlx::query!(
        "DELETE FROM form_invitations
         WHERE form_id = ANY($1) AND kind = 'email'
           AND (recipient_user_id = $2
                OR invited_email = (SELECT email FROM users WHERE id = $2))",
        &forms,
        user_id,
    )
    .execute(&mut **transaction)
    .await
    .map_err(internal)?;
    let owned = sqlx::query_scalar!(
        "SELECT form_id FROM form_members
         WHERE form_id = ANY($1) AND user_id = $2 AND role = 'owner'",
        &forms,
        user_id,
    )
    .fetch_all(&mut **transaction)
    .await
    .map_err(internal)?;
    delete_email_invitations(transaction, &owned).await?;
    // The approval was made from the address. Response mail has nowhere to go.
    // `updated_at` stays: it would record the moment of the conversion.
    sqlx::query!(
        "UPDATE form_members
         SET approval_tag = NULL, notify_on_response = FALSE
         WHERE form_id = ANY($1) AND user_id = $2",
        &forms,
        user_id,
    )
    .execute(&mut **transaction)
    .await
    .map_err(internal)?;
    Ok(forms)
}
