//! The agreement between billing's SQL count of open forms and
//! `form_is_open`, the single definition of open. It lives with forms because
//! it needs both, and a product may import accounts while accounts never
//! imports a product.

use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::accounts::billing::quota::open_form_count;
use crate::forms::routes::{ResponseCount, form_is_open};

async fn test_db() -> sqlx::PgPool {
    crate::test_db::pool().await
}

/// The agreement test.
///
/// `form_is_open` is Rust and takes a per-form response count, so counting
/// open forms in SQL necessarily restates its logic. CLAUDE.md names
/// `form_is_open` as the single definition of open, and this is the one
/// place that cannot call it. This test is what stops the two drifting:
/// change one without the other and it fails here rather than misbilling
/// quietly.
#[tokio::test]
async fn the_sql_count_agrees_with_form_is_open_in_every_state() {
    let db = test_db().await;
    let user_id = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO users (id, email, password_hash) VALUES ($1, $2, 'quota-test')",
        user_id,
        format!("quota-{user_id}@example.com"),
    )
    .execute(&db)
    .await
    .unwrap();

    // accepting, no limits: open.
    // manually closed: not open.
    // closes_at in the past: not open.
    // max_responses already met: not open.
    let states: Vec<(bool, Option<OffsetDateTime>, Option<i32>, i64)> = vec![
        (true, None, None, 0),
        (false, None, None, 0),
        (
            true,
            Some(OffsetDateTime::now_utc() - Duration::hours(1)),
            None,
            0,
        ),
        (true, None, Some(1), 1),
    ];

    let mut expected_open = 0i64;
    let mut form_ids = Vec::new();
    for (accepting, closes_at, max_responses, response_count) in &states {
        let form_id = Uuid::now_v7();
        form_ids.push(form_id);
        sqlx::query!(
            "INSERT INTO forms (
                id, title_ciphertext, schema_ciphertext, form_public_key,
                accepting_responses, closes_at, max_responses
             ) VALUES ($1, 'title', 'schema', 'key', $2, $3, $4)",
            form_id,
            accepting,
            *closes_at,
            *max_responses,
        )
        .execute(&db)
        .await
        .unwrap();
        sqlx::query!(
            "INSERT INTO form_members (
                id, form_id, user_id, role, state, key_scheme,
                encrypted_form_data_key, encrypted_form_private_key
             ) VALUES ($1, $2, $3, 'owner', 'active', 'master_wrap_v1', 'd', 'p')",
            Uuid::now_v7(),
            form_id,
            user_id,
        )
        .execute(&db)
        .await
        .unwrap();
        for _ in 0..*response_count {
            sqlx::query!(
                "INSERT INTO responses (id, form_id, ciphertext)
                 VALUES ($1, $2, 'answers')",
                Uuid::now_v7(),
                form_id,
            )
            .execute(&db)
            .await
            .unwrap();
        }
        // Reported, not locked: this test builds each state and then asks
        // the function, with nothing racing it.
        if form_is_open(
            *accepting,
            *closes_at,
            *max_responses,
            ResponseCount::reported(*response_count),
        ) {
            expected_open += 1;
        }
    }

    let mut tx = db.begin().await.unwrap();
    let counted = open_form_count(&mut tx, user_id).await.unwrap();
    tx.commit().await.unwrap();

    assert_eq!(
        counted, expected_open,
        "the SQL open-form count must agree with form_is_open in every state"
    );

    // form_members.user_id is ON DELETE RESTRICT, so the owning forms
    // have to go first. Deleting a form cascades to its form_members and
    // responses rows.
    for form_id in &form_ids {
        sqlx::query!("DELETE FROM forms WHERE id = $1", form_id)
            .execute(&db)
            .await
            .unwrap();
    }
    sqlx::query!("DELETE FROM users WHERE id = $1", user_id)
        .execute(&db)
        .await
        .unwrap();
}
