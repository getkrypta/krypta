//! Private accounts: signing up and in with an account code, no email.
//!
//! The browser makes the code and never sends it. It sends a verifier derived
//! from it, and the same value both finds the account and proves it, so only
//! its SHA-256 is stored, as with a session token. No Argon2 on it: that slows
//! down guessing a weak password, and a code is 160 random bits.
//!
//! Nothing here reads or writes the browser's known-device marker, which would
//! tie this account to an email account used in the same browser.

use axum::{
    Router,
    extract::State,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use axum_extra::extract::CookieJar;
use base64::Engine;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{
    accounts::admin::account_lifecycle::{presented_session_token, require_reauthentication},
    accounts::admin::settings::{self, InstanceSettings},
    accounts::auth::extractor::SessionUser,
    accounts::auth::routes::{
        auth_success, drop_presented_session, sign_in, validate_wrapped_account_key,
    },
    accounts::identity::{AccountType, primary_wrapper},
    accounts::{pow, session, totp},
    client_ip::ClientIp,
    error::{ApiError, ApiJson, ApiResponse, ApiResult},
    rate_limit,
    state::AppState,
};

/// Issuing a puzzle is cheap, but each one is a Redis record for ten minutes.
/// Several times the signups a source gets, so a page left open past the
/// puzzle's expiry, or reloaded, can fetch another.
const CHALLENGES_PER_REGISTRATION_ALLOWED: u32 = 12;

/// Against load alone, since a code cannot be guessed. Twice the email login
/// limit, because this one has no address in its key and so is shared by
/// everyone behind one source.
const CODE_LOGINS_PER_LOGIN_ALLOWED: u32 = 2;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/auth/signup-options", get(signup_options))
        .route("/api/v1/auth/code/challenge", post(challenge))
        .route("/api/v1/auth/code/register", post(register))
        .route("/api/v1/auth/code/login", post(login))
        .route("/api/v1/auth/code/replace", post(replace))
}

/// What `users.code_hash` holds for a verifier, or a refusal for anything that
/// is not exactly 32 bytes of base64url without padding.
pub(super) fn code_hash(raw: &str) -> Result<Vec<u8>, ApiError> {
    let verifier: [u8; 32] = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(raw)
        .ok()
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or_else(|| ApiError::BadRequest("Invalid request".into()))?;
    Ok(Sha256::digest(verifier).to_vec())
}

pub(super) async fn load_settings(state: &AppState) -> Result<InstanceSettings, ApiError> {
    settings::load(&state.db)
        .await
        .map_err(|error| ApiError::Internal(error.into()))
}

fn code_signup_open(settings: &InstanceSettings) -> bool {
    // Both: an operator who closed registration before private accounts existed
    // closed all of it, and an upgrade must not reopen half.
    settings.registration_enabled && settings.code_accounts_enabled
}

fn limit(value: i32) -> Result<u32, ApiError> {
    u32::try_from(value).map_err(|error| ApiError::Internal(error.into()))
}

/// Which kinds of account can be created here, for the signup page.
pub async fn signup_options(State(state): State<AppState>) -> ApiResult<serde_json::Value> {
    let settings = load_settings(&state).await?;
    Ok(ApiResponse::ok(json!({
        "email": settings.registration_enabled,
        "code": code_signup_open(&settings),
    })))
}

pub async fn challenge(
    State(mut state): State<AppState>,
    ClientIp(source): ClientIp,
) -> ApiResult<serde_json::Value> {
    let settings = load_settings(&state).await?;
    if !code_signup_open(&settings) {
        return Err(ApiError::CodeAccountsDisabled);
    }
    let registrations = limit(settings.register_rate_limit_per_hour)?;
    let allowed = rate_limit::check_rate_limit(
        &mut state.redis,
        &format!("code_challenge:{source}"),
        registrations.saturating_mul(CHALLENGES_PER_REGISTRATION_ALLOWED),
        3600,
    )
    .await
    .map_err(ApiError::Internal)?;
    if !allowed {
        return Err(ApiError::RateLimited);
    }

    let pressure = pow::Pressure::load(
        &mut state.redis,
        limit(settings.pow_difficulty)?,
        registrations,
    )
    .await
    .map_err(ApiError::Internal)?;
    let issued = pow::issue(&mut state.redis, source, pressure)
        .await
        .map_err(ApiError::Internal)?
        .ok_or(ApiError::RateLimited)?;
    Ok(ApiResponse::ok(json!({
        "challenge": issued.challenge,
        "difficulty": issued.difficulty,
        "expires_in_seconds": pow::CHALLENGE_TTL_SECS,
    })))
}

#[derive(Deserialize)]
pub struct RegisterBody {
    challenge: String,
    answer: u64,
    code_verifier: String,
    /// The account key wrapped under the unlock key the browser derived from
    /// the code. The server stores it and can never open it.
    wrapped_account_key: String,
}

pub async fn register(
    State(mut state): State<AppState>,
    ClientIp(source): ClientIp,
    jar: CookieJar,
    ApiJson(body): ApiJson<RegisterBody>,
) -> Result<Response, ApiError> {
    let code_hash = code_hash(&body.code_verifier)?;
    validate_wrapped_account_key(&body.wrapped_account_key)?;
    let challenge = pow::decode_challenge(&body.challenge)
        .filter(|_| body.answer <= pow::MAX_ANSWER)
        .ok_or_else(|| ApiError::BadRequest("Invalid request".into()))?;

    let settings = load_settings(&state).await?;
    if !code_signup_open(&settings) {
        return Err(ApiError::CodeAccountsDisabled);
    }
    let pressure = pow::Pressure::load(
        &mut state.redis,
        limit(settings.pow_difficulty)?,
        limit(settings.register_rate_limit_per_hour)?,
    )
    .await
    .map_err(ApiError::Internal)?;
    if !pow::may_sign_up(&mut state.redis, source, pressure)
        .await
        .map_err(ApiError::Internal)?
    {
        return Err(ApiError::RateLimited);
    }

    // Taken before it is checked, so one challenge buys one Argon2 hash at
    // most, whatever the answer turns out to be.
    let redeemed = pow::redeem(&mut state.redis, challenge)
        .await
        .map_err(ApiError::Internal)?
        .ok_or(ApiError::PuzzleRejected)?;
    match pow::admit(&mut state.redis, source, pressure, &redeemed)
        .await
        .map_err(ApiError::Internal)?
    {
        pow::Admission::Admitted => {}
        pow::Admission::TooEasy => return Err(ApiError::PuzzleRejected),
        pow::Admission::Refused => return Err(ApiError::RateLimited),
    }
    if !redeemed
        .is_solved_by(body.answer)
        .map_err(ApiError::Internal)?
    {
        return Err(ApiError::PuzzleRejected);
    }

    let user_id = create_code_account(&state.db, &code_hash, &body.wrapped_account_key).await?;
    if let Err(error) = pow::record_signup(&mut state.redis).await {
        // The account exists; failing the request over a counter would tell
        // the person it does not.
        tracing::warn!(error = %error, "could not count a private signup");
    }

    drop_presented_session(&mut state, &jar).await;
    let jar = sign_in(
        &mut state.redis,
        jar,
        user_id,
        0,
        session::SecondFactor::NotVerified,
        AccountType::Code,
    )
    .await?;
    Ok(auth_success(jar, user_id, &body.wrapped_account_key))
}

/// Writes the account and its one wrapper together, so no private account can
/// exist whose code does not open it.
///
/// Ids are v4 and dates carry no time: a v7 id, or an exact timestamp on any of
/// these rows, would record when the person signed up to the millisecond.
async fn create_code_account(
    db: &sqlx::PgPool,
    code_hash: &[u8],
    wrapped_account_key: &str,
) -> Result<Uuid, ApiError> {
    let user_id = Uuid::new_v4();
    let mut transaction = db
        .begin()
        .await
        .map_err(|error| ApiError::Internal(error.into()))?;
    sqlx::query!(
        "INSERT INTO users (id, code_hash, email_verified_at, created_at)
         VALUES ($1, $2, NULL, date_trunc('day', now(), 'UTC'))",
        user_id,
        code_hash,
    )
    .execute(&mut *transaction)
    .await
    .map_err(taken_code_is_a_bad_request)?;
    sqlx::query!(
        "INSERT INTO account_key_wrappers
            (id, user_id, method, wrapped_account_key, created_at, updated_at)
         VALUES ($1, $2, 'account_code', $3,
            date_trunc('day', now(), 'UTC'), date_trunc('day', now(), 'UTC'))",
        Uuid::new_v4(),
        user_id,
        wrapped_account_key,
    )
    .execute(&mut *transaction)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?;
    transaction
        .commit()
        .await
        .map_err(|error| ApiError::Internal(error.into()))?;
    Ok(user_id)
}

/// A code that is already in use is answered like any malformed request. Two
/// random codes never meet, so this is a client sending one twice.
pub(super) fn taken_code_is_a_bad_request(error: sqlx::Error) -> ApiError {
    match &error {
        sqlx::Error::Database(database) if database.is_unique_violation() => {
            ApiError::BadRequest("Invalid request".into())
        }
        _ => ApiError::Internal(error.into()),
    }
}

#[derive(Deserialize)]
pub struct LoginBody {
    code_verifier: String,
}

/// Same two shapes as email login: a session and the wrapper, or a pending
/// handle for `/auth/2fa/verify` when two-factor is on.
pub async fn login(
    State(mut state): State<AppState>,
    ClientIp(source): ClientIp,
    jar: CookieJar,
    ApiJson(body): ApiJson<LoginBody>,
) -> Result<Response, ApiError> {
    let code_hash = code_hash(&body.code_verifier)?;

    let settings = load_settings(&state).await?;
    let allowed = rate_limit::check_rate_limit(
        &mut state.redis,
        &format!("code_login:{source}"),
        limit(settings.login_rate_limit_per_minute)?.saturating_mul(CODE_LOGINS_PER_LOGIN_ALLOWED),
        60,
    )
    .await
    .map_err(ApiError::Internal)?;
    if !allowed {
        return Err(ApiError::RateLimited);
    }

    let account = sqlx::query!(
        "SELECT id, totp_enabled, session_generation
         FROM users
         WHERE code_hash = $1
           AND suspended_at IS NULL
           AND deletion_started_at IS NULL",
        code_hash,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?
    .ok_or(ApiError::Unauthorized)?;

    drop_presented_session(&mut state, &jar).await;
    if account.totp_enabled {
        let pending =
            totp::create_pending(&mut state.redis, account.id, account.session_generation)
                .await
                .map_err(ApiError::Internal)?;
        return Ok(ApiResponse::ok(json!({
            "totp_required": true,
            "pending_token": pending,
        }))
        .into_response());
    }

    let wrapped_account_key = primary_wrapper(&state.db, account.id).await?;
    let jar = sign_in(
        &mut state.redis,
        jar,
        account.id,
        account.session_generation,
        session::SecondFactor::NotVerified,
        AccountType::Code,
    )
    .await?;
    Ok(auth_success(jar, account.id, &wrapped_account_key))
}

#[derive(Deserialize)]
pub struct ReplaceBody {
    reauthentication_receipt: String,
    code_verifier: String,
    wrapped_account_key: String,
}

/// Swaps the account code for a new one: the old code stops working and every
/// session ends. The caller gets a fresh session, so the person is not asked
/// for the code they are still in the middle of saving.
pub async fn replace(
    State(mut state): State<AppState>,
    user: SessionUser,
    jar: CookieJar,
    ApiJson(body): ApiJson<ReplaceBody>,
) -> Result<Response, ApiError> {
    let new_code_hash = code_hash(&body.code_verifier)?;
    validate_wrapped_account_key(&body.wrapped_account_key)?;

    let account = sqlx::query!(
        "SELECT code_hash, totp_enabled FROM users WHERE id = $1",
        user.user_id,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?
    .ok_or(ApiError::Unauthorized)?;
    let Some(old_code_hash) = account.code_hash else {
        return Err(ApiError::WrongAccountType);
    };
    if old_code_hash == new_code_hash {
        return Err(ApiError::BadRequest("Invalid request".into()));
    }
    // Same rule as enrolling a passkey: with the code alone and a session from
    // before two-factor was turned on, someone could lock the owner out
    // without ever holding the authenticator.
    if account.totp_enabled && !user.second_factor_verified {
        return Err(ApiError::SecondFactorRequired);
    }

    let session_generation =
        session::get_session(&mut state.redis, &presented_session_token(&jar)?)
            .await
            .map_err(ApiError::Internal)?
            .ok_or(ApiError::Unauthorized)?
            .generation;
    require_reauthentication(
        &mut state.redis,
        user.user_id,
        &jar,
        &body.reauthentication_receipt,
    )
    .await?;

    let mut transaction = state
        .db
        .begin()
        .await
        .map_err(|error| ApiError::Internal(error.into()))?;
    // Bound to this session's generation: a request from a session that another
    // replacement has just ended must not undo that replacement.
    let new_generation = sqlx::query_scalar!(
        "UPDATE users
         SET code_hash = $2, session_generation = session_generation + 1
         WHERE id = $1
           AND code_hash IS NOT NULL
           AND session_generation = $3
           AND suspended_at IS NULL
           AND deletion_started_at IS NULL
         RETURNING session_generation",
        user.user_id,
        new_code_hash,
        session_generation,
    )
    .fetch_optional(&mut *transaction)
    .await
    .map_err(taken_code_is_a_bad_request)?
    .ok_or(ApiError::Unauthorized)?;
    let rewrapped = sqlx::query!(
        "UPDATE account_key_wrappers
         SET wrapped_account_key = $2, updated_at = date_trunc('day', now(), 'UTC')
         WHERE user_id = $1 AND method = 'account_code'",
        user.user_id,
        body.wrapped_account_key,
    )
    .execute(&mut *transaction)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?;
    if rewrapped.rows_affected() != 1 {
        return Err(ApiError::Internal(anyhow::anyhow!(
            "account code wrapper missing for a private account"
        )));
    }
    transaction
        .commit()
        .await
        .map_err(|error| ApiError::Internal(error.into()))?;

    // The new generation has already ended every session; this only clears
    // their records, so a failure must not report a replaced code as kept.
    if let Err(error) = session::revoke_all_for_user(&mut state.redis, user.user_id).await {
        tracing::warn!(
            user_id = %user.user_id,
            error = %error,
            "best-effort session cleanup after replacing a code failed"
        );
    }
    let second_factor = if user.second_factor_verified {
        session::SecondFactor::Verified
    } else {
        session::SecondFactor::NotVerified
    };
    let jar = sign_in(
        &mut state.redis,
        jar,
        user.user_id,
        new_generation,
        second_factor,
        AccountType::Code,
    )
    .await?;
    Ok(auth_success(jar, user.user_id, &body.wrapped_account_key))
}
