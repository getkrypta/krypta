use axum::{
    Router,
    extract::State,
    response::{IntoResponse, Response},
    routing::post,
};
use axum_extra::extract::CookieJar;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;
use webauthn_rs::prelude::{
    AuthenticationResult, DiscoverableAuthentication, DiscoverableKey, Passkey,
    PasskeyAuthentication, PasskeyRegistration, PublicKeyCredential, RegisterPublicKeyCredential,
};

use crate::{
    accounts::admin::account_lifecycle::{
        issue_reauthentication_receipt, presented_session_token, sha256_hex,
    },
    accounts::auth::{
        extractor::SessionUser,
        routes::{drop_presented_session, sign_in, validate_wrapped_account_key},
    },
    accounts::identity::{AccountType, account_label},
    accounts::passkey,
    accounts::session,
    client_ip::{ClientIp, SourceId},
    error::{ApiError, ApiJson, ApiPath, ApiResponse, ApiResult},
    rate_limit,
    state::AppState,
};

const REGISTER_CEREMONY: &str = "register";

/// Returned when an account with TOTP enabled tries to add a passkey from a
/// session that never presented a code. The web app matches this exact text to
/// show it translated, so rewording it means changing `api-error-text.ts`.
pub const SECOND_FACTOR_REQUIRED_MESSAGE: &str =
    "Sign in again with your authentication code to add a passkey";

#[derive(Deserialize)]
pub struct RegisterStartBody {
    reauthentication_receipt: String,
}

/// Begins enrolment.
///
/// `user_unique_id` is the krypta user id and must stay that way:
/// `identify_discoverable_authentication` returns exactly this value at login,
/// and it is the only thing that names the account. It is written onto the
/// authenticator and is readable by anyone holding the device, which is
/// acceptable because a UUIDv7 identifies no person and grants no access, but
/// it means the value must never be treated as a secret.
///
/// A fresh password proof is required to begin, for the same reason as TOTP
/// enrolment: a passkey is a standing way into the account and the vault, so a
/// session alone must not be able to add one. The ceremony token issued here
/// is bound to this user and consumed by `register_finish`, so gating the
/// start gates the whole ceremony.
pub async fn register_start(
    State(mut state): State<AppState>,
    jar: CookieJar,
    user: SessionUser,
    ApiJson(body): ApiJson<RegisterStartBody>,
) -> ApiResult<serde_json::Value> {
    crate::accounts::admin::account_lifecycle::require_reauthentication(
        &mut state.redis,
        user.user_id,
        &jar,
        &body.reauthentication_receipt,
    )
    .await?;

    let row = sqlx::query!(
        "SELECT email, totp_enabled FROM users WHERE id = $1",
        user.user_id
    )
    .fetch_one(&state.db)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?;

    // A passkey signs in with the second factor already satisfied, so adding
    // one takes that same assurance. Without this, a session minted before
    // TOTP was turned on stays live afterwards, and with the password it could
    // enrol a passkey and then hold a second-factor-verified session (the one
    // the admin guard accepts) without ever presenting a code. Like the admin
    // guard, this includes the session that turned TOTP on: it proved a code
    // to the enrolment, not at sign-in, so it signs in again first.
    if row.totp_enabled && !user.second_factor_verified {
        return Err(ApiError::BadRequest(
            SECOND_FACTOR_REQUIRED_MESSAGE.to_string(),
        ));
    }

    // Excluding what is already enrolled stops a device silently replacing its
    // own credential, which would orphan the wrapper that opens the vault.
    let label = account_label(user.user_id, row.email.as_deref());

    let existing = sqlx::query_scalar!(
        "SELECT credential FROM passkey_credentials WHERE user_id = $1",
        user.user_id
    )
    .fetch_all(&state.db)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?;
    let exclude: Vec<_> = existing
        .into_iter()
        .filter_map(|value| serde_json::from_value::<Passkey>(value).ok())
        .map(|key| key.cred_id().clone())
        .collect();

    let (options, registration) = state
        .webauthn
        .start_passkey_registration(
            user.user_id,
            &label,
            &label,
            if exclude.is_empty() {
                None
            } else {
                Some(exclude)
            },
        )
        .map_err(|error| ApiError::Internal(anyhow::anyhow!("webauthn start: {error}")))?;

    // The stashed state carries the session's user id alongside the
    // registration state, so `register_finish` can refuse a handle minted for
    // someone else even though Redis keys purely on the token hash.
    let ceremony_token = passkey::stash(
        &mut state.redis,
        REGISTER_CEREMONY,
        &(user.user_id, registration),
    )
    .await
    .map_err(ApiError::Internal)?;

    Ok(ApiResponse::ok(json!({
        "ceremony_token": ceremony_token,
        "options": options,
    })))
}

#[derive(Deserialize)]
pub struct RegisterFinishBody {
    ceremony_token: String,
    credential: RegisterPublicKeyCredential,
    /// The account key sealed under the passkey unlock key, wrapped in the
    /// browser. The server stores it and can never open it.
    wrapped_account_key: String,
    nickname: Option<String>,
}

pub async fn register_finish(
    State(mut state): State<AppState>,
    user: SessionUser,
    ApiJson(body): ApiJson<RegisterFinishBody>,
) -> ApiResult<serde_json::Value> {
    // Checked before the ceremony token is consumed: a request that cannot
    // possibly succeed should not burn the user's ceremony.
    validate_wrapped_account_key(&body.wrapped_account_key)?;

    // Consumed before verification, so a failed attempt cannot be retried
    // against the same challenge.
    let Some((owner_id, registration)): Option<(Uuid, PasskeyRegistration)> =
        passkey::take(&mut state.redis, REGISTER_CEREMONY, &body.ceremony_token)
            .await
            .map_err(ApiError::Internal)?
    else {
        return Err(ApiError::Unauthorized);
    };

    // The handle only ever redeems for the session that started the ceremony.
    // Same response as an unknown handle: telling the two apart would leak
    // whether a live handle exists for another account.
    if owner_id != user.user_id {
        return Err(ApiError::Unauthorized);
    }

    let passkey_credential = state
        .webauthn
        .finish_passkey_registration(&body.credential, &registration)
        // Generic on purpose: the library's error text describes exactly which
        // check failed, which is a gift to anyone probing the endpoint.
        .map_err(|_| ApiError::Unauthorized)?;

    let credential_id = base64::Engine::encode(
        &base64::engine::general_purpose::URL_SAFE_NO_PAD,
        passkey_credential.cred_id(),
    );
    let credential_json = serde_json::to_value(&passkey_credential)
        .map_err(|error| ApiError::Internal(error.into()))?;
    // A passkey is offered straight after private signup, so a v7 id or an
    // exact time here would record what the users row leaves out.
    let is_private = sqlx::query_scalar!(
        r#"SELECT code_hash IS NOT NULL AS "private!" FROM users WHERE id = $1"#,
        user.user_id,
    )
    .fetch_one(&state.db)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?;
    let new_row_id = || {
        if is_private {
            Uuid::new_v4()
        } else {
            Uuid::now_v7()
        }
    };
    let credential_row_id = new_row_id();
    let nickname = body
        .nickname
        .map(|value| value.trim().chars().take(64).collect::<String>())
        .filter(|value| !value.is_empty());

    // Both rows in one transaction, the idiom `ensure_verified_user` uses for
    // the first two wrappers. A credential without its wrapper would be a
    // passkey that logs in and cannot open the vault.
    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|error| ApiError::Internal(error.into()))?;

    sqlx::query!(
        "INSERT INTO passkey_credentials
            (id, user_id, credential_id, credential, nickname, created_at)
         VALUES ($1, $2, $3, $4, $5,
            CASE WHEN $6 THEN date_trunc('day', now(), 'UTC') ELSE now() END)",
        credential_row_id,
        user.user_id,
        credential_id,
        credential_json,
        nickname,
        is_private,
    )
    .execute(&mut *tx)
    .await
    .map_err(|error| match &error {
        // The exclude-credentials list sent to the authenticator is only a
        // client-side hint, so a non-compliant client can still submit a
        // credential id that is already enrolled, on this account or another.
        // Refuse rather than upsert: silently rebinding a credential that
        // belongs to a different account must never happen.
        sqlx::Error::Database(db_err)
            if db_err.is_unique_violation()
                && db_err.constraint() == Some("passkey_credentials_credential_id_idx") =>
        {
            ApiError::Conflict
        }
        _ => ApiError::Internal(error.into()),
    })?;

    sqlx::query!(
        "INSERT INTO account_key_wrappers
            (id, user_id, method, wrapped_account_key, credential_id, created_at, updated_at)
         VALUES ($1, $2, 'passkey', $3, $4,
            CASE WHEN $5 THEN date_trunc('day', now(), 'UTC') ELSE now() END,
            CASE WHEN $5 THEN date_trunc('day', now(), 'UTC') ELSE now() END)",
        new_row_id(),
        user.user_id,
        body.wrapped_account_key,
        credential_row_id,
        is_private,
    )
    .execute(&mut *tx)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?;

    crate::accounts::admin::settings::ensure_usage_row(&mut tx, user.user_id).await?;

    tx.commit()
        .await
        .map_err(|error| ApiError::Internal(error.into()))?;

    Ok(ApiResponse::ok(json!({ "id": credential_row_id })))
}

const LOGIN_CEREMONY: &str = "login";

pub async fn login_start(
    State(mut state): State<AppState>,
    ClientIp(client_ip): ClientIp,
) -> ApiResult<serde_json::Value> {
    let allowed = rate_limit::check_rate_limit(
        &mut state.redis,
        &format!("passkey_login:{}", client_ip),
        state.config.passkey_rate_limit,
        60,
    )
    .await
    .map_err(ApiError::Internal)?;
    if !allowed {
        return Err(ApiError::RateLimited);
    }

    // Issued for nobody in particular. An email-first flow would need an
    // endpoint that reports whether an address has an account and how many
    // passkeys it holds, which is the enumeration oracle migration 0015
    // removed when it dropped users.master_key_salt.
    let (options, authentication) = state
        .webauthn
        .start_discoverable_authentication()
        .map_err(|error| ApiError::Internal(anyhow::anyhow!("webauthn start: {error}")))?;

    let ceremony_token = passkey::stash(&mut state.redis, LOGIN_CEREMONY, &authentication)
        .await
        .map_err(ApiError::Internal)?;

    Ok(ApiResponse::ok(json!({
        "ceremony_token": ceremony_token,
        "options": options,
    })))
}

#[derive(Deserialize)]
pub struct LoginFinishBody {
    ceremony_token: String,
    credential: PublicKeyCredential,
}

/// Completes a passkey login: session and wrapper in one response.
///
/// No TOTP step. A passkey assertion with user verification is possession of
/// the authenticator plus a biometric or device PIN, and it is
/// phishing-resistant in a way TOTP is not, so it is strictly stronger than
/// password plus code. `second_factor_verified` is therefore true, which is
/// what admin/guard.rs reads.
pub async fn login_finish(
    State(mut state): State<AppState>,
    ClientIp(client_ip): ClientIp,
    jar: CookieJar,
    ApiJson(body): ApiJson<LoginFinishBody>,
) -> Result<Response, ApiError> {
    let allowed = rate_limit::check_rate_limit(
        &mut state.redis,
        &format!("passkey_login:{}", client_ip),
        state.config.passkey_rate_limit,
        60,
    )
    .await
    .map_err(ApiError::Internal)?;
    if !allowed {
        return Err(ApiError::RateLimited);
    }

    let Some(authentication): Option<DiscoverableAuthentication> =
        passkey::take(&mut state.redis, LOGIN_CEREMONY, &body.ceremony_token)
            .await
            .map_err(ApiError::Internal)?
    else {
        return Err(ApiError::Unauthorized);
    };

    // The user comes from the WebAuthn user handle, which is the users.id
    // supplied at registration. The credential id only selects which of that
    // user's passkeys to verify against.
    let (user_id, credential_id) = state
        .webauthn
        .identify_discoverable_authentication(&body.credential)
        .map_err(|_| ApiError::Unauthorized)?;
    let credential_id = base64::Engine::encode(
        &base64::engine::general_purpose::URL_SAFE_NO_PAD,
        credential_id,
    );

    let stored = sqlx::query!(
        "SELECT c.id, c.credential, u.session_generation,
                u.code_hash IS NOT NULL AS \"private!\"
         FROM passkey_credentials c
         JOIN users u ON u.id = c.user_id
         WHERE c.user_id = $1
           AND c.credential_id = $2
           AND u.suspended_at IS NULL
           AND u.deletion_started_at IS NULL",
        user_id,
        credential_id,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?
    // Same error an invalid signature produces. Distinguishing them would tell
    // a caller whether a credential id names a real account.
    .ok_or(ApiError::Unauthorized)?;

    let mut stored_passkey: Passkey = serde_json::from_value(stored.credential)
        .map_err(|error| ApiError::Internal(error.into()))?;

    let result = state
        .webauthn
        .finish_discoverable_authentication(
            &body.credential,
            authentication,
            &[DiscoverableKey::from(&stored_passkey)],
        )
        .map_err(|_| ApiError::Unauthorized)?;

    record_use(&state.db, stored.id, &mut stored_passkey, &result).await?;

    let wrapped_account_key = sqlx::query_scalar!(
        "SELECT wrapped_account_key FROM account_key_wrappers WHERE credential_id = $1",
        stored.id,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?
    .ok_or(ApiError::Unauthorized)?;

    // Closes session fixation, matching login and verify-email.
    drop_presented_session(&mut state, &jar).await;

    let jar = sign_in(
        &mut state.redis,
        jar,
        user_id,
        stored.session_generation,
        session::SecondFactor::Verified,
        AccountType::from_has_code(stored.private),
    )
    .await?;

    Ok((
        jar,
        ApiResponse::ok(json!({
            "user_id": user_id,
            "wrapped_account_key": wrapped_account_key,
        })),
    )
        .into_response())
}

/// Saves what an assertion changed about the credential.
///
/// Without this the signature counter stays frozen and the crate's
/// cloned-authenticator detection silently stops working. The time is kept for
/// email accounts only: for a private account it would be a record of when its
/// owner last signed in.
async fn record_use(
    db: &sqlx::PgPool,
    credential_row_id: Uuid,
    passkey: &mut Passkey,
    result: &AuthenticationResult,
) -> Result<(), ApiError> {
    passkey.update_credential(result);
    let credential =
        serde_json::to_value(&*passkey).map_err(|error| ApiError::Internal(error.into()))?;
    sqlx::query!(
        "UPDATE passkey_credentials
         SET credential = $2,
             last_used_at = CASE WHEN users.code_hash IS NULL THEN now() END
         FROM users
         WHERE passkey_credentials.id = $1 AND users.id = passkey_credentials.user_id",
        credential_row_id,
        credential,
    )
    .execute(db)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?;
    Ok(())
}

pub fn reauthentication_router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/auth/reauthenticate/passkey/start",
            post(reauthenticate_start),
        )
        .route(
            "/api/v1/auth/reauthenticate/passkey/finish",
            post(reauthenticate_finish),
        )
}

const REAUTHENTICATION_CEREMONY: &str = "reauthenticate";

/// Who a reauthentication ceremony was started by. The session is bound as
/// well as the user, like the receipt it ends in.
#[derive(Serialize, Deserialize)]
struct ReauthenticationCeremony {
    user_id: Uuid,
    session_token_hash: String,
    authentication: PasskeyAuthentication,
}

async fn check_reauthentication_limit(
    state: &mut AppState,
    source: SourceId,
    user_id: Uuid,
) -> Result<(), ApiError> {
    let allowed = rate_limit::check_rate_limit(
        &mut state.redis,
        &format!("passkey_reauthenticate:{source}:{user_id}"),
        state.config.passkey_rate_limit,
        60,
    )
    .await
    .map_err(ApiError::Internal)?;
    if allowed {
        Ok(())
    } else {
        Err(ApiError::RateLimited)
    }
}

/// Starts a fresh proof of identity from a passkey.
///
/// This is what lets someone who lost their account code, and signed in with a
/// passkey, make a new one. Unlike sign-in the account is known, so only its
/// own passkeys are allowed.
pub async fn reauthenticate_start(
    State(mut state): State<AppState>,
    ClientIp(source): ClientIp,
    jar: CookieJar,
    user: SessionUser,
) -> ApiResult<serde_json::Value> {
    check_reauthentication_limit(&mut state, source, user.user_id).await?;

    let passkeys = sqlx::query_scalar!(
        "SELECT credential FROM passkey_credentials WHERE user_id = $1",
        user.user_id,
    )
    .fetch_all(&state.db)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?
    .into_iter()
    .map(serde_json::from_value::<Passkey>)
    .collect::<Result<Vec<_>, _>>()
    .map_err(|error| ApiError::Internal(error.into()))?;
    if passkeys.is_empty() {
        return Err(ApiError::NotFound);
    }

    let (options, authentication) = state
        .webauthn
        .start_passkey_authentication(&passkeys)
        .map_err(|error| ApiError::Internal(anyhow::anyhow!("webauthn start: {error}")))?;
    let ceremony = ReauthenticationCeremony {
        user_id: user.user_id,
        session_token_hash: sha256_hex(&presented_session_token(&jar)?),
        authentication,
    };
    let ceremony_token = passkey::stash(&mut state.redis, REAUTHENTICATION_CEREMONY, &ceremony)
        .await
        .map_err(ApiError::Internal)?;

    Ok(ApiResponse::ok(json!({
        "ceremony_token": ceremony_token,
        "options": options,
    })))
}

#[derive(Deserialize)]
pub struct ReauthenticateFinishBody {
    ceremony_token: String,
    credential: PublicKeyCredential,
}

/// Exchanges the assertion for the same receipt `/auth/reauthenticate` gives,
/// with the wrapper this passkey opens.
pub async fn reauthenticate_finish(
    State(mut state): State<AppState>,
    ClientIp(source): ClientIp,
    jar: CookieJar,
    user: SessionUser,
    ApiJson(body): ApiJson<ReauthenticateFinishBody>,
) -> ApiResult<serde_json::Value> {
    check_reauthentication_limit(&mut state, source, user.user_id).await?;

    let Some(ceremony): Option<ReauthenticationCeremony> = passkey::take(
        &mut state.redis,
        REAUTHENTICATION_CEREMONY,
        &body.ceremony_token,
    )
    .await
    .map_err(ApiError::Internal)?
    else {
        return Err(ApiError::Unauthorized);
    };
    let session_token = presented_session_token(&jar)?;
    if ceremony.user_id != user.user_id || ceremony.session_token_hash != sha256_hex(&session_token)
    {
        return Err(ApiError::Unauthorized);
    }

    let result = state
        .webauthn
        .finish_passkey_authentication(&body.credential, &ceremony.authentication)
        .map_err(|_| ApiError::Unauthorized)?;

    // Read again rather than trusted from the start: the passkey may have been
    // removed in between, and a removed one proves nothing any more.
    let credential_id = base64::Engine::encode(
        &base64::engine::general_purpose::URL_SAFE_NO_PAD,
        result.cred_id(),
    );
    let stored = sqlx::query!(
        "SELECT c.id, c.credential, w.wrapped_account_key
         FROM passkey_credentials c
         JOIN account_key_wrappers w ON w.credential_id = c.id
         WHERE c.user_id = $1 AND c.credential_id = $2",
        user.user_id,
        credential_id,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?
    .ok_or(ApiError::Unauthorized)?;
    let mut stored_passkey: Passkey = serde_json::from_value(stored.credential)
        .map_err(|error| ApiError::Internal(error.into()))?;
    record_use(&state.db, stored.id, &mut stored_passkey, &result).await?;

    let reauthentication_receipt =
        issue_reauthentication_receipt(&mut state.redis, user.user_id, &session_token)
            .await
            .map_err(ApiError::Internal)?;
    Ok(ApiResponse::ok(json!({
        "user_id": user.user_id,
        "reauthentication_receipt": reauthentication_receipt,
        "wrapped_account_key": stored.wrapped_account_key,
    })))
}

pub async fn list(
    State(state): State<AppState>,
    user: SessionUser,
) -> ApiResult<serde_json::Value> {
    let rows = sqlx::query!(
        "SELECT id, nickname, created_at, last_used_at
         FROM passkey_credentials
         WHERE user_id = $1
         ORDER BY created_at, id",
        user.user_id
    )
    .fetch_all(&state.db)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?;

    // RFC3339 explicitly. `time`'s default Serialize emits a numeric array,
    // which shipped once as "Invalid Date" in the owner's close date field.
    let format = &time::format_description::well_known::Rfc3339;
    let passkeys: Vec<serde_json::Value> = rows
        .into_iter()
        .map(|row| {
            json!({
                "id": row.id,
                "nickname": row.nickname,
                "created_at": row.created_at.format(format).ok(),
                "last_used_at": row.last_used_at.and_then(|at| at.format(format).ok()),
            })
        })
        .collect();

    Ok(ApiResponse::ok(json!({ "passkeys": passkeys })))
}

/// Removes a passkey. The wrapper cascades with it.
///
/// Always safe: the `password` or `account_code` wrapper is written with the
/// account and cannot be deleted, so there is no state in which a user deletes their way
/// out of their own vault.
pub async fn delete(
    State(state): State<AppState>,
    user: SessionUser,
    ApiPath(id): ApiPath<Uuid>,
) -> ApiResult<serde_json::Value> {
    // Scoped by user_id, so another account's credential is Not Found rather
    // than Forbidden and the endpoint does not confirm the id exists.
    let deleted = sqlx::query!(
        "DELETE FROM passkey_credentials WHERE id = $1 AND user_id = $2",
        id,
        user.user_id
    )
    .execute(&state.db)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?;

    if deleted.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(ApiResponse::ok(json!({})))
}
