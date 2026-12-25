//! Invitations that travel as a link the owner copies, naming nobody.
//!
//! The link holds a secret made from the owner's account key. The API is given
//! a token derived from it, keeps only that token's hash, and so can neither
//! open the link nor make the accept tag in which a recipient vouches for
//! their own sharing key. Accepting creates a member with no keys: the owner's
//! browser checks the tag and asks the owner first (`put_member_grant`).

use axum::extract::State;
use sha2::{Digest, Sha256};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::{
    accounts::{auth::extractor::SessionUser, sharing_key::SHARING_KEY_VERSION},
    error::{ApiError, ApiJson, ApiPath, ApiResponse, ApiResult},
    forms::sharing::{
        access::{lock_and_require_owner, require_owner},
        invitations::{check_sender_limits, is_blake2b_tag, lock_accepting_account},
        models::{
            AcceptLinkInvitationBody, FormRole, InvitationAcceptanceResponse, LinkInvitationBody,
            LinkInvitationPreview, LinkInvitationResponse, LinkInvitationToken,
        },
    },
    rate_limit::check_rate_limit,
    state::AppState,
};

fn token_hash(token: &str) -> String {
    format!("{:x}", Sha256::digest(token.as_bytes()))
}

fn invalid_request() -> ApiError {
    ApiError::BadRequest("Invalid request".into())
}

/// `POST /forms/:id/invitations/link`
pub async fn create(
    State(mut state): State<AppState>,
    ApiPath(form_id): ApiPath<Uuid>,
    user: SessionUser,
    ApiJson(body): ApiJson<LinkInvitationBody>,
) -> ApiResult<LinkInvitationResponse> {
    // The nonce is 32 random bytes and the token a 32-byte hash, which the
    // same encoding and length describe.
    if matches!(body.role, FormRole::Owner)
        || !is_blake2b_tag(&body.link_nonce)
        || !is_blake2b_tag(&body.token)
    {
        return Err(invalid_request());
    }
    require_owner(&state.db, form_id, user.user_id).await?;
    check_sender_limits(&mut state, user.user_id).await?;

    let mut transaction = state
        .db
        .begin()
        .await
        .map_err(|error| ApiError::Internal(error.into()))?;
    lock_and_require_owner(&mut transaction, form_id, user.user_id).await?;
    let invitation = sqlx::query!(
        r#"INSERT INTO form_invitations (
               id, form_id, kind, link_nonce, role, status, token_hash, expires_at
           ) VALUES ($1, $2, 'link', $3, $4, 'pending', $5, now() + interval '7 days')
           ON CONFLICT DO NOTHING
           RETURNING id, expires_at AS "expires_at!""#,
        Uuid::now_v7(),
        form_id,
        body.link_nonce,
        body.role.as_str(),
        token_hash(&body.token),
    )
    .fetch_optional(&mut *transaction)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?
    .ok_or(ApiError::Conflict)?;
    transaction
        .commit()
        .await
        .map_err(|error| ApiError::Internal(error.into()))?;

    Ok(ApiResponse::ok(LinkInvitationResponse {
        id: invitation.id,
        expires_at: invitation.expires_at,
    }))
}

/// Tokens are 256 bits, so this is about load and not guessing.
async fn check_recipient_limit(state: &mut AppState, user_id: Uuid) -> Result<(), ApiError> {
    let allowed = check_rate_limit(
        &mut state.redis,
        &format!("invite_link_user_hour:{user_id}"),
        state.config.invite_continuation_rate_limit_per_hour,
        60 * 60,
    )
    .await
    .map_err(ApiError::Internal)?;
    if allowed {
        Ok(())
    } else {
        Err(ApiError::RateLimited)
    }
}

/// `POST /invitations/link/preview`
///
/// Only the role: the page already holds the form id, and who made the link is
/// for the person who sent it to say.
pub async fn preview(
    State(mut state): State<AppState>,
    user: SessionUser,
    ApiJson(body): ApiJson<LinkInvitationToken>,
) -> ApiResult<LinkInvitationPreview> {
    if !is_blake2b_tag(&body.token) {
        return Err(invalid_request());
    }
    check_recipient_limit(&mut state, user.user_id).await?;
    let role = sqlx::query_scalar!(
        "SELECT invitation.role
         FROM form_invitations invitation
         JOIN forms ON forms.id = invitation.form_id AND forms.deletion_started_at IS NULL
         WHERE invitation.token_hash = $1 AND invitation.form_id = $2
           AND invitation.kind = 'link' AND invitation.status = 'pending'
           AND invitation.expires_at > now()",
        token_hash(&body.token),
        body.form_id,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?
    .ok_or(ApiError::NotFound)?;
    Ok(ApiResponse::ok(LinkInvitationPreview {
        role: FormRole::try_from(role.as_str()).map_err(ApiError::Internal)?,
    }))
}

/// `POST /invitations/link/accept`
pub async fn accept(
    State(mut state): State<AppState>,
    user: SessionUser,
    ApiJson(body): ApiJson<AcceptLinkInvitationBody>,
) -> ApiResult<InvitationAcceptanceResponse> {
    // Both tags are checked in browsers: the pin in this member's, the accept
    // tag in the owner's. Here only their shape is.
    if ![&body.token, &body.key_pin, &body.accept_tag]
        .into_iter()
        .all(|value| is_blake2b_tag(value))
    {
        return Err(invalid_request());
    }
    check_recipient_limit(&mut state, user.user_id).await?;

    let mut transaction = state
        .db
        .begin()
        .await
        .map_err(|error| ApiError::Internal(error.into()))?;
    // Form, invitation, member, account: the order every path here takes. The
    // form lock is also what lets only one of two simultaneous accepts find
    // the invitation still pending. A form whose owner is being deleted is
    // about to go too, so it takes nobody new.
    sqlx::query_scalar!(
        "SELECT id FROM forms
         WHERE id = $1 AND deletion_started_at IS NULL
           AND NOT EXISTS (
               SELECT 1 FROM form_members owner
               JOIN users ON users.id = owner.user_id
               WHERE owner.form_id = forms.id AND owner.role = 'owner'
                 AND users.deletion_started_at IS NOT NULL
           )
         FOR UPDATE",
        body.form_id,
    )
    .fetch_optional(&mut *transaction)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?
    .ok_or(ApiError::NotFound)?;
    let invitation = sqlx::query!(
        r#"SELECT id, role, link_nonce AS "link_nonce!"
           FROM form_invitations
           WHERE token_hash = $1 AND form_id = $2
             AND kind = 'link' AND status = 'pending' AND expires_at > now()
           FOR UPDATE"#,
        token_hash(&body.token),
        body.form_id,
    )
    .fetch_optional(&mut *transaction)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?
    .ok_or(ApiError::NotFound)?;

    let already_member = sqlx::query_scalar!(
        "SELECT id FROM form_members
         WHERE form_id = $1 AND user_id = $2
         FOR UPDATE",
        body.form_id,
        user.user_id,
    )
    .fetch_optional(&mut *transaction)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?
    .is_some();
    if already_member {
        // The link stays good for the person it was meant for.
        return Err(ApiError::Conflict);
    }
    let account = lock_accepting_account(&mut transaction, user.user_id).await?;
    if account.sharing_key_version != Some(SHARING_KEY_VERSION) {
        // The tag vouches for a sharing key, so there has to be one on record.
        return Err(invalid_request());
    }

    sqlx::query!(
        "INSERT INTO form_members (
             id, form_id, user_id, role, state, key_pin, link_nonce, accept_tag
         ) VALUES ($1, $2, $3, $4, 'awaiting_keys', $5, $6, $7)",
        Uuid::now_v7(),
        body.form_id,
        user.user_id,
        invitation.role,
        body.key_pin,
        invitation.link_nonce,
        body.accept_tag,
    )
    .execute(&mut *transaction)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?;
    // `recipient_user_id` stays empty. The membership says who accepted, for
    // as long as it lasts, and an account that was removed or deleted is then
    // not still named by a used link.
    sqlx::query!(
        "UPDATE form_invitations
         SET status = 'accepted', token_hash = NULL, accepted_at = now(), updated_at = now()
         WHERE id = $1",
        invitation.id,
    )
    .execute(&mut *transaction)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?;
    transaction
        .commit()
        .await
        .map_err(|error| ApiError::Internal(error.into()))?;

    Ok(ApiResponse::ok(InvitationAcceptanceResponse {
        form_id: body.form_id,
        membership_state: "awaiting_keys",
    }))
}

/// Ends every link invitation when a form changes hands.
///
/// The secret behind a link comes from the account key of the owner who made
/// it. The new owner can neither work it out nor check a tag made with it, so
/// a member still waiting on one could never be confirmed: they are removed
/// and can be invited again. The caller holds the form and its members.
pub(crate) async fn end_for_transfer(
    transaction: &mut Transaction<'_, Postgres>,
    form_id: Uuid,
) -> Result<(), ApiError> {
    sqlx::query!(
        "UPDATE form_invitations
         SET status = 'revoked', token_hash = NULL, updated_at = now()
         WHERE form_id = $1 AND kind = 'link' AND status = 'pending'",
        form_id,
    )
    .execute(&mut **transaction)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?;
    sqlx::query!(
        "DELETE FROM form_members
         WHERE form_id = $1 AND state = 'awaiting_keys' AND accept_tag IS NOT NULL",
        form_id,
    )
    .execute(&mut **transaction)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?;
    Ok(())
}
