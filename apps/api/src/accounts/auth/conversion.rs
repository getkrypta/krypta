//! The account's half of turning an email account into a private one. The half
//! that touches forms, and the routes, are in `forms/conversion.rs`: this
//! module may not know that forms exist.
//!
//! One way only, and it ends password sign-in and recovery for good. So it
//! wants the password or a passkey (a reauthentication receipt), the second
//! factor when one is on, and a code mailed to the address about to be
//! removed: someone who has only the password must not be able to lock the
//! owner out.

use axum::response::Response;
use axum_extra::extract::CookieJar;
use redis::{AsyncCommands, aio::ConnectionManager};
use serde::{Deserialize, Serialize};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use super::{
    code_routes::{code_hash, load_settings, taken_code_is_a_bad_request},
    extractor::SessionUser,
    routes::{auth_success, sign_in, validate_wrapped_account_key, verify_totp_or_recovery},
};
use crate::{
    accounts::{
        admin::account_lifecycle::{
            move_bootstrap_claim, presented_session_token, require_reauthentication,
        },
        billing::quota::has_live_subscription,
        email_verify::{generate_code, hash_code},
        identity::AccountType,
        known_device, session,
    },
    error::ApiError,
    mail::{self, Language},
    rate_limit,
    state::AppState,
};

pub const CODE_TTL_SECONDS: u64 = 15 * 60;

/// A conversion waiting for its mailed code. Keyed by the account, so asking
/// again replaces it, and holding no address.
#[derive(Serialize, Deserialize)]
struct PendingConversion {
    /// The session that asked and its generation (see `binding`).
    binding: String,
    code_hash: String,
    attempts: u32,
    /// The start request proved the second factor with a code.
    second_factor: bool,
}

/// Runs whole inside Redis, so guesses racing each other are all counted. A
/// request from another session is refused uncounted: it must not be able to
/// use up the attempts of the one that asked. A right code leaves the record,
/// because the conversion can still be refused for a reason the person can
/// fix.
const CHECK_CODE_SCRIPT: &str = r#"
local raw = redis.call('GET', KEYS[1])
if not raw then return false end
local record = cjson.decode(raw)
if record.binding ~= ARGV[1] then return false end
if record.code_hash == ARGV[2] then return raw end
record.attempts = record.attempts + 1
if record.attempts >= tonumber(ARGV[3]) then
    redis.call('DEL', KEYS[1])
else
    redis.call('SET', KEYS[1], cjson.encode(record), 'KEEPTTL')
end
return false
"#;

fn pending_key(user_id: Uuid) -> String {
    format!("pending_conversion:{user_id}")
}

fn binding(session_token: &str, generation: i64) -> String {
    format!("{}:{generation}", hash_code(session_token))
}

async fn save_pending(
    redis: &mut ConnectionManager,
    user_id: Uuid,
    record: &PendingConversion,
) -> anyhow::Result<()> {
    let value = serde_json::to_string(record)?;
    let _: () = redis
        .set_ex(pending_key(user_id), value, CODE_TTL_SECONDS)
        .await?;
    Ok(())
}

async fn check_code(
    redis: &mut ConnectionManager,
    user_id: Uuid,
    binding: &str,
    code: &str,
    max_attempts: u32,
) -> anyhow::Result<Option<PendingConversion>> {
    let record: Option<String> = redis::Script::new(CHECK_CODE_SCRIPT)
        .key(pending_key(user_id))
        .arg(binding)
        .arg(hash_code(code))
        .arg(max_attempts)
        .invoke_async(redis)
        .await?;
    Ok(record.as_deref().map(serde_json::from_str).transpose()?)
}

async fn delete_pending(redis: &mut ConnectionManager, user_id: Uuid) -> anyhow::Result<()> {
    let _: () = redis.del(pending_key(user_id)).await?;
    Ok(())
}

/// The session's token and generation.
async fn presented_session(
    state: &mut AppState,
    jar: &CookieJar,
) -> Result<(String, i64), ApiError> {
    let token = presented_session_token(jar)?;
    let generation = session::get_session(&mut state.redis, &token)
        .await
        .map_err(ApiError::Internal)?
        .ok_or(ApiError::Unauthorized)?
        .generation;
    Ok((token, generation))
}

async fn check_limit(
    state: &mut AppState,
    step: &str,
    user_id: Uuid,
    max_requests: u32,
    window_secs: u64,
) -> Result<(), ApiError> {
    let key = format!("convert_{step}:{user_id}");
    if rate_limit::check_rate_limit(&mut state.redis, &key, max_requests, window_secs)
        .await
        .map_err(ApiError::Internal)?
    {
        Ok(())
    } else {
        Err(ApiError::RateLimited)
    }
}

/// Private accounts have to be on offer, but signup may be closed: nobody new
/// is joining.
async fn require_code_accounts(state: &AppState) -> Result<(), ApiError> {
    if load_settings(state).await?.code_accounts_enabled {
        Ok(())
    } else {
        Err(ApiError::CodeAccountsDisabled)
    }
}

pub struct Convertible {
    email: String,
    language: Language,
    /// Present when two-factor is on.
    totp_secret: Option<Vec<u8>>,
}

/// Refuses what no code could make convertible, before anything is spent or
/// mailed. The transaction asks again under its locks.
pub async fn require_convertible(state: &AppState, user_id: Uuid) -> Result<Convertible, ApiError> {
    let account = sqlx::query!(
        "SELECT email::text AS email, language, instance_admin, totp_enabled, totp_secret
         FROM users WHERE id = $1",
        user_id,
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?
    .ok_or(ApiError::Unauthorized)?;
    let email = account.email.ok_or(ApiError::WrongAccountType)?;
    if account.instance_admin {
        return Err(ApiError::AdminAccount);
    }
    require_code_accounts(state).await?;
    let totp_secret = if account.totp_enabled {
        Some(account.totp_secret.ok_or_else(|| {
            ApiError::Internal(anyhow::anyhow!("two-factor is on without a secret"))
        })?)
    } else {
        None
    };
    Ok(Convertible {
        email,
        language: Language::from_code(Some(&account.language)),
        totp_secret,
    })
}

/// Checks the password and second factor, then mails the code.
pub async fn start(
    state: &mut AppState,
    user: &SessionUser,
    jar: &CookieJar,
    account: Convertible,
    receipt: &str,
    totp_code: Option<&str>,
) -> Result<(), ApiError> {
    let needs_code = account.totp_secret.is_some() && !user.second_factor_verified;
    if needs_code && totp_code.is_none() {
        return Err(ApiError::SecondFactorRequired);
    }
    let max_starts = state.config.recover_start_rate_limit;
    check_limit(state, "start", user.user_id, max_starts, 3600).await?;
    let (token, generation) = presented_session(state, jar).await?;
    require_reauthentication(&mut state.redis, user.user_id, jar, receipt).await?;
    // After the receipt, so a stolen session alone cannot spend the account's
    // two-factor recovery codes.
    if let (true, Some(secret), Some(code)) = (needs_code, &account.totp_secret, totp_code)
        && !verify_totp_or_recovery(state, user.user_id, secret, &account.email, code).await?
    {
        return Err(ApiError::Unauthorized);
    }

    let code = generate_code();
    let record = PendingConversion {
        binding: binding(&token, generation),
        code_hash: hash_code(&code),
        attempts: 0,
        second_factor: needs_code,
    };
    save_pending(&mut state.redis, user.user_id, &record)
        .await
        .map_err(ApiError::Internal)?;
    let mail = mail::conversion_code_mail(
        &account.email,
        &code,
        CODE_TTL_SECONDS / 60,
        account.language,
    );
    if state.mailer.send(mail).await.is_err() {
        let _ = delete_pending(&mut state.redis, user.user_id).await;
        // The error can name the address, so it is neither logged nor kept.
        return Err(ApiError::Internal(anyhow::anyhow!("mail send failed")));
    }
    Ok(())
}

/// A finish request whose mailed code was right.
pub struct Authorized {
    pub user_id: Uuid,
    generation: i64,
    second_factor: bool,
    code_hash: Vec<u8>,
    wrapped_account_key: String,
}

pub async fn authorize(
    state: &mut AppState,
    user: &SessionUser,
    jar: &CookieJar,
    code: &str,
    code_verifier: &str,
    wrapped_account_key: String,
) -> Result<Authorized, ApiError> {
    let code_hash = code_hash(code_verifier)?;
    validate_wrapped_account_key(&wrapped_account_key)?;
    let max_finishes = state.config.recover_verify_rate_limit;
    check_limit(state, "finish", user.user_id, max_finishes, 60).await?;
    require_code_accounts(state).await?;
    let (token, generation) = presented_session(state, jar).await?;
    let max_attempts = state.config.recover_max_attempts;
    let pending = check_code(
        &mut state.redis,
        user.user_id,
        &binding(&token, generation),
        code,
        max_attempts,
    )
    .await
    .map_err(ApiError::Internal)?
    .ok_or(ApiError::EmailCodeRejected)?;
    Ok(Authorized {
        user_id: user.user_id,
        generation,
        second_factor: user.second_factor_verified || pending.second_factor,
        code_hash,
        wrapped_account_key,
    })
}

/// Locks the account and refuses it if anything changed since the code was
/// asked for. Forms, members and invitations are locked before this.
pub async fn lock_account(
    transaction: &mut Transaction<'_, Postgres>,
    authorized: &Authorized,
) -> Result<(), ApiError> {
    let account = sqlx::query!(
        "SELECT instance_admin, totp_enabled FROM users
         WHERE id = $1
           AND code_hash IS NULL
           AND session_generation = $2
           AND suspended_at IS NULL
           AND deletion_started_at IS NULL
         FOR UPDATE",
        authorized.user_id,
        authorized.generation,
    )
    .fetch_optional(&mut **transaction)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?
    .ok_or(ApiError::Unauthorized)?;
    if account.instance_admin {
        return Err(ApiError::AdminAccount);
    }
    if account.totp_enabled && !authorized.second_factor {
        return Err(ApiError::SecondFactorRequired);
    }
    Ok(())
}

/// Removes the address and everything that signs in with it, and puts the
/// account code in its place. Returns the new session generation.
///
/// `closed_checkout` is the checkout session known to be unpayable.
pub async fn convert(
    transaction: &mut Transaction<'_, Postgres>,
    authorized: &Authorized,
    closed_checkout: Option<&str>,
) -> Result<i64, ApiError> {
    let user_id = authorized.user_id;
    // An account that was once the first admin can still hold the claim. Left
    // there it would stop the account ever being deleted; released, it would
    // let the next signup with the configured address become an admin.
    if !move_bootstrap_claim(transaction, user_id).await? {
        return Err(ApiError::AdminAccount);
    }

    let generation = sqlx::query_scalar!(
        "UPDATE users
         SET code_hash = $2, email = NULL, password_hash = NULL, email_verified_at = NULL,
             language = DEFAULT,
             created_at = date_trunc('day', created_at, 'UTC'),
             sharing_key_created_at = date_trunc('day', sharing_key_created_at, 'UTC'),
             session_generation = session_generation + 1
         WHERE id = $1
         RETURNING session_generation",
        user_id,
        authorized.code_hash,
    )
    .fetch_one(&mut **transaction)
    .await
    .map_err(taken_code_is_a_bad_request)?;

    let internal = |error: sqlx::Error| ApiError::Internal(error.into());
    sqlx::query!(
        "DELETE FROM account_key_wrappers
         WHERE user_id = $1 AND method IN ('password', 'recovery_code')",
        user_id,
    )
    .execute(&mut **transaction)
    .await
    .map_err(internal)?;
    // The day here is also what gives a converted account its 90 days before
    // it can count as unused (`accounts/deletion.rs`).
    sqlx::query!(
        "INSERT INTO account_key_wrappers
            (id, user_id, method, wrapped_account_key, created_at, updated_at)
         VALUES ($1, $2, 'account_code', $3,
                 date_trunc('day', now(), 'UTC'), date_trunc('day', now(), 'UTC'))",
        Uuid::new_v4(),
        user_id,
        authorized.wrapped_account_key,
    )
    .execute(&mut **transaction)
    .await
    .map_err(internal)?;
    sqlx::query!(
        "DELETE FROM vault_recovery_codes WHERE user_id = $1",
        user_id
    )
    .execute(&mut **transaction)
    .await
    .map_err(internal)?;

    // Passkeys stay, holding no more than those of any private account do.
    sqlx::query!(
        "UPDATE passkey_credentials
         SET last_used_at = NULL, created_at = date_trunc('day', created_at, 'UTC')
         WHERE user_id = $1",
        user_id,
    )
    .execute(&mut **transaction)
    .await
    .map_err(internal)?;
    sqlx::query!(
        "UPDATE account_key_wrappers
         SET created_at = date_trunc('day', created_at, 'UTC'),
             updated_at = date_trunc('day', updated_at, 'UTC')
         WHERE user_id = $1 AND method = 'passkey'",
        user_id,
    )
    .execute(&mut **transaction)
    .await
    .map_err(internal)?;

    if !has_live_subscription(transaction, user_id).await? {
        sqlx::query!("DELETE FROM subscriptions WHERE user_id = $1", user_id)
            .execute(&mut **transaction)
            .await
            .map_err(internal)?;
        // Only the one that was closed: another tab may have opened a new one.
        // One still waiting for Stripe has a claim here instead, and removing
        // it stops the session being handed out.
        sqlx::query!(
            "DELETE FROM pending_checkouts
             WHERE user_id = $1
               AND (stripe_session_id IS NOT DISTINCT FROM $2
                    OR stripe_session_id LIKE 'claim:%')",
            user_id,
            closed_checkout,
        )
        .execute(&mut **transaction)
        .await
        .map_err(internal)?;
    }
    Ok(generation)
}

/// After the commit: ends every session, forgets every browser that was marked
/// as known, and signs this one in again.
pub async fn sign_in_again(
    state: &mut AppState,
    jar: CookieJar,
    authorized: Authorized,
    generation: i64,
) -> Result<Response, ApiError> {
    let user_id = authorized.user_id;
    // The new generation has already ended every session, so a failure here
    // must not report a finished conversion as failed.
    let cleaned = async {
        session::revoke_all_for_user(&mut state.redis, user_id).await?;
        delete_pending(&mut state.redis, user_id).await
    }
    .await;
    if let Err(error) = cleaned {
        tracing::warn!(
            user_id = %user_id,
            error = %error,
            "best-effort session cleanup after a conversion failed"
        );
    }
    let second_factor = if authorized.second_factor {
        session::SecondFactor::Verified
    } else {
        session::SecondFactor::NotVerified
    };
    let jar = sign_in(
        &mut state.redis,
        known_device::unmark_browser(jar),
        user_id,
        generation,
        second_factor,
        AccountType::Code,
    )
    .await?;
    Ok(auth_success(jar, user_id, &authorized.wrapped_account_key))
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn pending(redis: &mut ConnectionManager, binding: &str) -> Uuid {
        let user_id = Uuid::now_v7();
        let record = PendingConversion {
            binding: binding.to_string(),
            code_hash: hash_code("123456"),
            attempts: 0,
            second_factor: false,
        };
        save_pending(redis, user_id, &record).await.unwrap();
        user_id
    }

    #[tokio::test]
    async fn the_code_expires_and_works_only_for_the_session_that_asked() {
        let mut redis = crate::test_db::redis().await;
        let asked = binding("token", 3);
        let user_id = pending(&mut redis, &asked).await;

        // Another session, or this one after its generation moved, is refused
        // however often it asks, and uses up nothing.
        for other in [binding("other", 3), binding("token", 4)] {
            for _ in 0..6 {
                let refused = check_code(&mut redis, user_id, &other, "123456", 5).await;
                assert!(refused.unwrap().is_none());
            }
        }
        let accepted = check_code(&mut redis, user_id, &asked, "123456", 5).await;
        assert!(accepted.unwrap().is_some());

        let ttl: i64 = redis.ttl(pending_key(user_id)).await.unwrap();
        assert!((1..=CODE_TTL_SECONDS as i64).contains(&ttl));
        delete_pending(&mut redis, user_id).await.unwrap();
        let after = check_code(&mut redis, user_id, &asked, "123456", 5).await;
        assert!(after.unwrap().is_none());
    }

    #[tokio::test]
    async fn racing_wrong_codes_are_all_counted_and_do_not_extend_the_window() {
        let mut redis = crate::test_db::redis().await;
        let asked = binding("token", 0);
        let user_id = pending(&mut redis, &asked).await;
        let _: () = redis.expire(pending_key(user_id), 100).await.unwrap();

        let mut guesses = tokio::task::JoinSet::new();
        for _ in 0..4 {
            let (mut redis, asked) = (redis.clone(), asked.clone());
            guesses.spawn(async move {
                check_code(&mut redis, user_id, &asked, "000000", 5)
                    .await
                    .unwrap()
                    .is_some()
            });
        }
        assert_eq!(guesses.join_all().await, [false; 4]);
        let ttl: i64 = redis.ttl(pending_key(user_id)).await.unwrap();
        assert!((1..=100).contains(&ttl));
        // Four are spent. The fifth ends it, and the right code is too late.
        for code in ["000000", "123456"] {
            let refused = check_code(&mut redis, user_id, &asked, code, 5).await;
            assert!(refused.unwrap().is_none());
        }
    }
}
