//! Accounts leaving: the holder deleting their own, and private accounts that
//! were never used being cleaned up.

use axum::{
    Router,
    extract::State,
    response::{IntoResponse, Response},
    routing::delete,
};
use axum_extra::extract::CookieJar;
use redis::aio::ConnectionManager;
use serde::Deserialize;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    accounts::admin::account_lifecycle::{
        DeletionRequester, require_reauthentication, run_account_deletion,
    },
    accounts::auth::{extractor::SessionUser, routes::cleared_session_cookie},
    accounts::{billing, session},
    error::{ApiError, ApiJson, ApiResponse},
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new().route("/api/v1/account", delete(delete_own_account))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeleteOwnAccountBody {
    reauthentication_receipt: String,
}

/// Deletes the caller's account, both kinds.
///
/// The only way a private account can close: nobody can tell whether a mail
/// asking for it came from the account's holder.
pub async fn delete_own_account(
    State(mut state): State<AppState>,
    user: SessionUser,
    jar: CookieJar,
    ApiJson(body): ApiJson<DeleteOwnAccountBody>,
) -> Result<Response, ApiError> {
    // This cannot be undone, so it takes what enrolling a passkey takes.
    let totp_enabled =
        sqlx::query_scalar!("SELECT totp_enabled FROM users WHERE id = $1", user.user_id)
            .fetch_optional(&state.db)
            .await
            .map_err(|error| ApiError::Internal(error.into()))?
            .ok_or(ApiError::Unauthorized)?;
    if totp_enabled && !user.second_factor_verified {
        return Err(ApiError::SecondFactorRequired);
    }
    require_reauthentication(
        &mut state.redis,
        user.user_id,
        &jar,
        &body.reauthentication_receipt,
    )
    .await?;

    billing::routes::close_open_checkout(&state, user.user_id).await?;
    run_account_deletion(&state, DeletionRequester::Holder, user.user_id).await?;
    Ok((
        jar.remove(cleared_session_cookie()),
        ApiResponse::ok(json!({})),
    )
        .into_response())
}

const SWEEP_INTERVAL: std::time::Duration = std::time::Duration::from_secs(60 * 60);
const SWEEP_BATCH: i64 = 200;

/// A private account nobody has used in 90 days: no form of its own or shared
/// with it, no passkey, and nothing paid or being paid. Email accounts never
/// match. A suspended one is left for the admin who suspended it.
macro_rules! unused_private_account {
    () => {
        "code_hash IS NOT NULL
         AND created_at <= now() - interval '90 days'
         AND NOT EXISTS (
             SELECT 1 FROM account_key_wrappers
             WHERE user_id = users.id AND method = 'account_code'
               AND created_at > now() - interval '90 days'
         )
         AND NOT instance_admin
         AND suspended_at IS NULL
         AND deletion_started_at IS NULL
         AND NOT EXISTS (SELECT 1 FROM form_members WHERE user_id = users.id)
         AND NOT EXISTS (SELECT 1 FROM passkey_credentials WHERE user_id = users.id)
         AND NOT EXISTS (SELECT 1 FROM subscriptions WHERE user_id = users.id)
         AND NOT EXISTS (SELECT 1 FROM pending_checkouts WHERE user_id = users.id)"
    };
}

pub fn spawn_unused_account_sweep(db: PgPool, mut redis: ConnectionManager) {
    tokio::spawn(async move {
        loop {
            match delete_unused_accounts(&db).await {
                Ok(deleted) => {
                    for user_id in deleted {
                        // Their sessions already reach nothing, since the
                        // account is gone; this forgets the ids sooner.
                        let _ = session::revoke_all_for_user(&mut redis, user_id).await;
                    }
                }
                Err(_) => tracing::error!(
                    failure_kind = "database",
                    "unused private account cleanup failed"
                ),
            }
            tokio::time::sleep(SWEEP_INTERVAL).await;
        }
    });
}

async fn delete_unused_accounts(db: &PgPool) -> Result<Vec<Uuid>, sqlx::Error> {
    let mut transaction = db.begin().await?;
    let candidates = sqlx::query_scalar::<_, Uuid>(concat!(
        "SELECT id FROM users WHERE ",
        unused_private_account!(),
        " ORDER BY created_at LIMIT $1 FOR UPDATE SKIP LOCKED"
    ))
    .bind(SWEEP_BATCH)
    .fetch_all(&mut *transaction)
    .await?;
    // Asked again now that the rows are locked. A form, a passkey or a payment
    // needs a lock on the users row to be added, so it was either committed
    // before this statement began, and is seen here, or it waits.
    let deleted = sqlx::query_scalar::<_, Uuid>(concat!(
        "DELETE FROM users WHERE id = ANY($1) AND ",
        unused_private_account!(),
        " RETURNING id"
    ))
    .bind(&candidates)
    .fetch_all(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(deleted)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A private account created `days` ago that never did anything.
    async fn private_account(db: &PgPool, days: i32) -> Uuid {
        let id = Uuid::new_v4();
        let code_hash = [Uuid::new_v4().into_bytes(), Uuid::new_v4().into_bytes()].concat();
        sqlx::query(
            "INSERT INTO users (id, code_hash, email_verified_at, created_at)
             VALUES ($1, $2, NULL, now() - make_interval(days => $3))",
        )
        .bind(id)
        .bind(code_hash)
        .bind(days)
        .execute(db)
        .await
        .unwrap();
        id
    }

    async fn add_membership(
        connection: &mut sqlx::PgConnection,
        user_id: Uuid,
        role: &str,
        state: &str,
    ) {
        let form_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO forms (id, title_ciphertext, schema_ciphertext, form_public_key)
             VALUES ($1, 'title', 'schema', 'key')",
        )
        .bind(form_id)
        .execute(&mut *connection)
        .await
        .unwrap();
        let grant = (state == "active").then_some("grant");
        let scheme = (state == "active").then_some("master_wrap_v1");
        sqlx::query(
            "INSERT INTO form_members (
                 id, form_id, user_id, role, state, key_scheme,
                 encrypted_form_data_key, encrypted_form_private_key
             ) VALUES ($1, $2, $3, $4, $5, $6, $7, $7)",
        )
        .bind(Uuid::now_v7())
        .bind(form_id)
        .bind(user_id)
        .bind(role)
        .bind(state)
        .bind(scheme)
        .bind(grant)
        .execute(&mut *connection)
        .await
        .unwrap();
    }

    async fn remove(db: &PgPool, user_id: Uuid) {
        for statement in [
            "DELETE FROM forms WHERE id IN (SELECT form_id FROM form_members WHERE user_id = $1)",
            "DELETE FROM users WHERE id = $1",
        ] {
            sqlx::query(statement)
                .bind(user_id)
                .execute(db)
                .await
                .unwrap();
        }
    }

    async fn exists(db: &PgPool, user_id: Uuid) -> bool {
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE id = $1)")
            .bind(user_id)
            .fetch_one(db)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn only_private_accounts_unused_for_ninety_days_are_swept() {
        let db = crate::test_db::pool().await;
        let mut connection = db.acquire().await.unwrap();

        let unused = private_account(&db, 91).await;
        let recent = private_account(&db, 89).await;
        let owner = private_account(&db, 91).await;
        add_membership(&mut connection, owner, "owner", "active").await;
        let collaborator = private_account(&db, 91).await;
        add_membership(&mut connection, collaborator, "viewer", "awaiting_keys").await;
        let with_passkey = private_account(&db, 91).await;
        sqlx::query(
            "INSERT INTO passkey_credentials (id, user_id, credential_id, credential)
             VALUES ($1, $2, $3, '{}')",
        )
        .bind(Uuid::new_v4())
        .bind(with_passkey)
        .bind(Uuid::new_v4().to_string())
        .execute(&db)
        .await
        .unwrap();
        // Cancelled long ago, and still a payment.
        let paid_once = private_account(&db, 91).await;
        sqlx::query(
            "INSERT INTO subscriptions (user_id, plan_id, stripe_customer_id, status)
             VALUES ($1, 'pro', $2, 'canceled')",
        )
        .bind(paid_once)
        .bind(format!("cus_{paid_once}"))
        .execute(&db)
        .await
        .unwrap();
        let paying = private_account(&db, 91).await;
        sqlx::query("INSERT INTO pending_checkouts (user_id) VALUES ($1)")
            .bind(paying)
            .execute(&db)
            .await
            .unwrap();
        let suspended = private_account(&db, 91).await;
        sqlx::query("UPDATE users SET suspended_at = now() WHERE id = $1")
            .bind(suspended)
            .execute(&db)
            .await
            .unwrap();
        let email_account = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO users (id, email, password_hash, created_at)
             VALUES ($1, $2, 'hash', now() - interval '900 days')",
        )
        .bind(email_account)
        .bind(format!("sweep-{email_account}@example.com"))
        .execute(&db)
        .await
        .unwrap();

        let deleted = delete_unused_accounts(&db).await.unwrap();

        assert!(deleted.contains(&unused));
        assert!(!exists(&db, unused).await);
        for (kept, why) in [
            (recent, "89 days old"),
            (owner, "owns a form"),
            (collaborator, "was given a form"),
            (with_passkey, "has a passkey"),
            (paid_once, "paid once"),
            (paying, "is paying now"),
            (suspended, "is suspended"),
            (email_account, "is an email account"),
        ] {
            assert!(!deleted.contains(&kept), "swept an account that {why}");
            assert!(exists(&db, kept).await, "lost an account that {why}");
        }

        for kept in [
            recent,
            owner,
            collaborator,
            with_passkey,
            paid_once,
            paying,
            suspended,
            email_account,
        ] {
            remove(&db, kept).await;
        }
    }

    /// Conversion keeps the day the account was first made, so its age alone
    /// would have it swept within the hour.
    #[tokio::test]
    async fn a_converted_account_has_ninety_days_from_its_conversion() {
        let db = crate::test_db::pool().await;
        let just_converted = private_account(&db, 400).await;
        let converted_long_ago = private_account(&db, 400).await;
        for (user_id, days) in [(just_converted, 0), (converted_long_ago, 91)] {
            sqlx::query(
                "INSERT INTO account_key_wrappers
                    (id, user_id, method, wrapped_account_key, created_at)
                 VALUES ($1, $2, 'account_code', 'wrapped',
                         date_trunc('day', now(), 'UTC') - make_interval(days => $3))",
            )
            .bind(Uuid::new_v4())
            .bind(user_id)
            .bind(days)
            .execute(&db)
            .await
            .unwrap();
        }
        let deleted = delete_unused_accounts(&db).await.unwrap();
        assert!(!deleted.contains(&just_converted));
        assert!(deleted.contains(&converted_long_ago));
        remove(&db, just_converted).await;
    }

    #[tokio::test]
    async fn an_account_that_accepted_a_link_is_not_swept_while_it_waits_for_keys() {
        let db = crate::test_db::pool().await;
        let user_id = private_account(&db, 91).await;
        let mut accepting = db.begin().await.unwrap();
        add_membership(&mut accepting, user_id, "viewer", "awaiting_keys").await;
        sqlx::query(
            "UPDATE form_members
             SET link_nonce = repeat('n', 43), accept_tag = repeat('t', 43)
             WHERE user_id = $1",
        )
        .bind(user_id)
        .execute(&mut *accepting)
        .await
        .unwrap();
        let during = delete_unused_accounts(&db).await.unwrap();
        accepting.commit().await.unwrap();
        let after = delete_unused_accounts(&db).await.unwrap();

        assert!(!during.contains(&user_id) && !after.contains(&user_id));
        assert!(exists(&db, user_id).await);
        remove(&db, user_id).await;
    }

    #[tokio::test]
    async fn an_account_making_its_first_form_is_not_swept_from_under_it() {
        let db = crate::test_db::pool().await;
        let user_id = private_account(&db, 91).await;
        let mut creating = db.begin().await.unwrap();
        add_membership(&mut creating, user_id, "owner", "active").await;

        // The form is not committed, so only its lock can speak for it.
        let deleted = delete_unused_accounts(&db).await.unwrap();
        assert!(!deleted.contains(&user_id));

        creating.commit().await.unwrap();
        assert!(
            !delete_unused_accounts(&db)
                .await
                .unwrap()
                .contains(&user_id)
        );
        assert!(exists(&db, user_id).await);
        remove(&db, user_id).await;
    }
}
