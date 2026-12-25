//! The two kinds of account, and what is called what in each.
//!
//! An email account has an address, a password and a vault recovery code. A
//! private account has one account code in place of all three, and nothing that
//! names the person. `users_one_account_type` (migration `0037`) keeps a row
//! from being half of each, so `code_hash` alone decides which one it is.

use serde::Serialize;
use uuid::Uuid;

use crate::error::ApiError;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AccountType {
    Email,
    Code,
}

impl AccountType {
    pub fn from_has_code(has_code: bool) -> Self {
        if has_code { Self::Code } else { Self::Email }
    }
}

/// What an account is called where people see a name: its address, or for a
/// private account the end of its id, which is neither secret nor a login.
pub fn account_label(user_id: Uuid, email: Option<&str>) -> String {
    match email {
        Some(email) => email.to_string(),
        None => format!("Private account {}", short_name(user_id)),
    }
}

/// The last eight characters, which are random in every id. The first eight of
/// a converted account's are a clock: accounts made in the same minute would
/// share a name, and the name would say when they were made.
fn short_name(user_id: Uuid) -> String {
    let id = user_id.simple().to_string();
    id[id.len() - 8..].to_string()
}

/// The short name alone, for a page that words the rest in its own language.
/// `None` for an account with an address, which is what it goes by.
pub fn private_short_name(user_id: Uuid, email: Option<&str>) -> Option<String> {
    email.is_none().then(|| short_name(user_id))
}

/// The account key sealed under the secret the caller signs in with: the
/// password, or the account code.
///
/// Every authenticated response carries it, because the browser needs it to
/// open form keys and holds nothing that can reconstruct it. An account with no
/// wrapper cannot decrypt anything, so its absence is treated as unauthorized
/// rather than reported as a distinct condition.
pub async fn primary_wrapper(db: &sqlx::PgPool, user_id: Uuid) -> Result<String, ApiError> {
    sqlx::query_scalar!(
        "SELECT w.wrapped_account_key
         FROM account_key_wrappers w
         JOIN users u ON u.id = w.user_id
         WHERE w.user_id = $1
           AND w.method = CASE WHEN u.code_hash IS NULL THEN 'password' ELSE 'account_code' END",
        user_id,
    )
    .fetch_optional(db)
    .await
    .map_err(|error| ApiError::Internal(error.into()))?
    .ok_or(ApiError::Unauthorized)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_private_account_is_called_by_the_end_of_its_id() {
        let id = "3f9a1c2e-7b1d-4c55-9a2e-0d6f1b2c3d4e".parse().unwrap();
        assert_eq!(account_label(id, None), "Private account 1b2c3d4e");
        assert_eq!(account_label(id, Some("a@example.com")), "a@example.com");
    }

    #[test]
    fn time_ordered_ids_made_together_get_different_names() {
        let made_together = || {
            Uuid::new_v7(uuid::Timestamp::from_unix(
                uuid::NoContext,
                1_700_000_000,
                0,
            ))
        };
        let (one, other) = (made_together(), made_together());
        assert_eq!(one.to_string()[..8], other.to_string()[..8]);
        assert_ne!(short_name(one), short_name(other));
    }
}
