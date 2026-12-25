//! Stopping one form, without being able to read it.
//!
//! An instance admin blocks a form by its id, which every link to it already
//! contains. Nothing is decrypted and nothing is deleted: `forms.blocked_at`
//! is set, and every public route refuses until it is cleared. Suspending an
//! account refuses its forms through the same check, so there is one
//! definition of "respondents may use this form" rather than one per route.

use axum::extract::State;
use axum_extra::extract::CookieJar;
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    accounts::admin::{
        account_lifecycle::{consume_reauthentication_receipt, presented_session_token},
        guard::InstanceAdmin,
        routes::{AuditAction, AuditResult, record_audit},
    },
    accounts::auth::extractor::SessionUser,
    error::{ApiError, ApiJson, ApiPath, ApiResponse, ApiResult},
    forms::access::FormAccess,
    state::AppState,
};

/// Refuses a blocked form, and a form whose owner is suspended.
///
/// Every public route calls this, before the password gate where it has one.
/// A route that writes calls it inside its transaction, as a statement of its
/// own after the one that locked the form row: each statement sees what was
/// committed before it began, so a block that won the lock is always seen,
/// and one that arrives later waits for the write to finish.
///
/// A form that does not exist passes, so each caller keeps answering a
/// missing form as it did.
pub(crate) async fn require_available(
    executor: impl sqlx::PgExecutor<'_>,
    form_id: Uuid,
) -> Result<(), ApiError> {
    let unavailable = sqlx::query_scalar!(
        r#"SELECT (forms.blocked_at IS NOT NULL OR EXISTS (
                      SELECT 1
                      FROM form_members owner
                      JOIN users owner_user ON owner_user.id = owner.user_id
                      WHERE owner.form_id = forms.id
                        AND owner.role = 'owner'
                        AND owner.state = 'active'
                        AND owner_user.suspended_at IS NOT NULL
                  )) AS "unavailable!"
           FROM forms WHERE forms.id = $1"#,
        form_id,
    )
    .fetch_optional(executor)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?;
    if unavailable == Some(true) {
        return Err(ApiError::FormUnavailable);
    }
    Ok(())
}

/// `require_available` for the header image, the one public route the
/// workspace also reads: an active member still gets it on a form respondents
/// cannot open. Returns whether membership is what let the request through,
/// since such a response must not be cached for the next caller.
pub(crate) async fn require_available_or_member(
    db: &sqlx::PgPool,
    form_id: Uuid,
    session: Option<&SessionUser>,
) -> Result<bool, ApiError> {
    let refused = match require_available(db, form_id).await {
        Ok(()) => return Ok(false),
        Err(ApiError::FormUnavailable) => ApiError::FormUnavailable,
        Err(error) => return Err(error),
    };
    let Some(user) = session else {
        return Err(refused);
    };
    let member = FormAccess::load(db, form_id, user.user_id)
        .await
        .map_err(|error| ApiError::Internal(error.into()))?
        .is_some_and(|access| access.require_read().is_ok());
    if member { Ok(true) } else { Err(refused) }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TakedownBody {
    reauthentication_receipt: String,
}

/// `POST /admin/forms/:id/block`
pub async fn block_form(
    State(state): State<AppState>,
    ApiPath(form_id): ApiPath<Uuid>,
    jar: CookieJar,
    admin: InstanceAdmin,
    ApiJson(body): ApiJson<TakedownBody>,
) -> ApiResult<serde_json::Value> {
    set_blocked(&state, form_id, &jar, &admin, &body, true).await
}

/// `POST /admin/forms/:id/unblock`
pub async fn unblock_form(
    State(state): State<AppState>,
    ApiPath(form_id): ApiPath<Uuid>,
    jar: CookieJar,
    admin: InstanceAdmin,
    ApiJson(body): ApiJson<TakedownBody>,
) -> ApiResult<serde_json::Value> {
    set_blocked(&state, form_id, &jar, &admin, &body, false).await
}

/// Repeating either action succeeds and keeps the first block's time. The
/// answer and the audit row name the form and never its owner: an admin acts
/// on a link they were sent, and learns nothing about who made it.
async fn set_blocked(
    state: &AppState,
    form_id: Uuid,
    jar: &CookieJar,
    admin: &InstanceAdmin,
    body: &TakedownBody,
    blocked: bool,
) -> ApiResult<serde_json::Value> {
    let session_token = presented_session_token(jar)?;
    let mut redis = state.redis.clone();
    let receipt_valid = consume_reauthentication_receipt(
        &mut redis,
        admin.user_id,
        &session_token,
        &body.reauthentication_receipt,
    )
    .await
    .map_err(ApiError::Internal)?;

    let mut transaction = state
        .db
        .begin()
        .await
        .map_err(|error| ApiError::Internal(error.into()))?;
    sqlx::query_scalar!("SELECT id FROM forms WHERE id = $1 FOR UPDATE", form_id)
        .fetch_optional(&mut *transaction)
        .await
        .map_err(|error| ApiError::Internal(error.into()))?
        .ok_or(ApiError::NotFound)?;

    if receipt_valid {
        // `version` stays as it is: this is no edit, and moving it would turn
        // a member's pending save into a conflict over nothing they can see.
        sqlx::query!(
            "UPDATE forms
             SET blocked_at = CASE WHEN $2 THEN COALESCE(blocked_at, now()) END
             WHERE id = $1",
            form_id,
            blocked,
        )
        .execute(&mut *transaction)
        .await
        .map_err(|error| ApiError::Internal(error.into()))?;
    }
    // The target column has no foreign key, and these two actions are the
    // ones whose target is a form.
    record_audit(
        &mut transaction,
        admin.user_id,
        Some(form_id),
        if blocked {
            AuditAction::FormBlocked
        } else {
            AuditAction::FormUnblocked
        },
        if receipt_valid {
            AuditResult::Succeeded
        } else {
            AuditResult::Rejected
        },
    )
    .await?;
    transaction
        .commit()
        .await
        .map_err(|error| ApiError::Internal(error.into()))?;

    if !receipt_valid {
        return Err(ApiError::Unauthorized);
    }
    Ok(ApiResponse::ok(serde_json::json!({ "blocked": blocked })))
}
