//! Blocking one form, and what suspension does to an account's forms: every
//! public route refuses, members keep what they had, and nothing is deleted.

mod common;

use reqwest::{Client, Response, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

async fn test_db() -> PgPool {
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL").unwrap();
    PgPool::connect(&database_url).await.unwrap()
}

struct Account {
    client: Client,
    id: Uuid,
    email: String,
}

async fn account(base: &str) -> Account {
    let client = Client::builder().cookie_store(true).build().unwrap();
    let email = format!("takedown-{}@example.com", Uuid::now_v7());
    common::register_test_account(base, &client, &email, common::TEST_PASSWORD).await;
    let id = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(&email)
        .fetch_one(&test_db().await)
        .await
        .unwrap();
    Account { client, id, email }
}

/// Takes the admin role back on the panicking path too: `admin_test` counts
/// admins, and `scripts/ci.sh` refuses to run it beside a leftover one.
struct Admin(Account);

impl Drop for Admin {
    fn drop(&mut self) {
        let user_id = self.0.id;
        let _ = std::thread::spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(async move {
                    sqlx::query("UPDATE users SET instance_admin = FALSE WHERE id = $1")
                        .bind(user_id)
                        .execute(&test_db().await)
                        .await
                })
        })
        .join();
    }
}

async fn admin(base: &str) -> Admin {
    let account = account(base).await;
    let totp = common::enrol_totp(base, &account.client).await;
    // The guard wants a session that passed its second factor, which the one
    // that enrolled it has not.
    let (_, login) = json_of(
        account
            .client
            .post(format!("{base}/api/v1/auth/login"))
            .json(&json!({
                "email": account.email,
                "verifier": common::auth_verifier(&account.email, common::TEST_PASSWORD),
            }))
            .send()
            .await
            .unwrap(),
    )
    .await;
    let verified = account
        .client
        .post(format!("{base}/api/v1/auth/2fa/verify"))
        .json(&json!({
            "pending_token": login["data"]["pending_token"],
            "code": common::code_from_next_step(&totp).await,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(verified.status(), 200);
    sqlx::query("UPDATE users SET instance_admin = TRUE WHERE id = $1")
        .bind(account.id)
        .execute(&test_db().await)
        .await
        .unwrap();
    Admin(account)
}

async fn takedown(base: &str, admin: &Client, form_id: Uuid, action: &str) -> Response {
    let receipt = common::reauthentication_receipt(base, admin, common::TEST_PASSWORD).await;
    takedown_with(base, admin, form_id, action, &receipt).await
}

async fn takedown_with(
    base: &str,
    client: &Client,
    form_id: Uuid,
    action: &str,
    receipt: &str,
) -> Response {
    client
        .post(format!("{base}/api/v1/admin/forms/{form_id}/{action}"))
        .json(&json!({ "reauthentication_receipt": receipt }))
        .send()
        .await
        .unwrap()
}

async fn json_of(response: Response) -> (StatusCode, Value) {
    let status = response.status();
    (status, response.json().await.unwrap_or(Value::Null))
}

/// A form with a header image, one response and that response's edit token, so
/// every public route has something to serve or change.
struct Form {
    id: Uuid,
    edit_token: String,
    owner: Account,
}

async fn form_with_response(base: &str) -> Form {
    let owner = account(base).await;
    let (status, created) = json_of(
        owner
            .client
            .post(format!("{base}/api/v1/forms"))
            .json(&json!({
                "id": uuid::Uuid::new_v4(),
                "title_ciphertext": "title",
                "schema_ciphertext": "schema",
                "form_public_key": "public-key",
                "wrapped_form_data_key": "data-key",
                "wrapped_form_private_key": "private-key",
            }))
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(status, 200);
    let id: Uuid = created["data"]["id"].as_str().unwrap().parse().unwrap();

    let (status, header) = json_of(upload(base, &owner.client, id).await).await;
    assert_eq!(status, 200);
    patch(
        base,
        &owner.client,
        id,
        json!({
            "allow_response_editing": true,
            "header_attachment_id": header["data"]["attachment_id"],
        }),
    )
    .await;

    let (status, submitted) = json_of(submit(base, &Client::new(), id).await).await;
    assert_eq!(status, 200);
    let edit_token = submitted["data"]["edit_token"]
        .as_str()
        .unwrap()
        .to_string();
    Form {
        id,
        edit_token,
        owner,
    }
}

async fn workspace(base: &str, client: &Client, form_id: Uuid) -> (StatusCode, Value) {
    json_of(
        client
            .get(format!("{base}/api/v1/forms/{form_id}"))
            .send()
            .await
            .unwrap(),
    )
    .await
}

async fn patch(base: &str, client: &Client, form_id: Uuid, mut body: Value) {
    let (_, form) = workspace(base, client, form_id).await;
    body["expected_version"] = form["data"]["version"].clone();
    let (status, body) = json_of(
        client
            .patch(format!("{base}/api/v1/forms/{form_id}"))
            .json(&body)
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(status, 200, "{body}");
}

async fn upload(base: &str, client: &Client, form_id: Uuid) -> Response {
    client
        .post(format!("{base}/api/v1/forms/{form_id}/attachments"))
        .header("Content-Type", "application/octet-stream")
        .body(vec![1_u8, 2, 3])
        .send()
        .await
        .unwrap()
}

async fn submit(base: &str, client: &Client, form_id: Uuid) -> Response {
    client
        .post(format!("{base}/api/v1/forms/{form_id}/responses"))
        .json(&json!({ "ciphertext": "sealed" }))
        .send()
        .await
        .unwrap()
}

async fn edit(base: &str, form: &Form) -> Response {
    Client::new()
        .patch(format!("{base}/api/v1/forms/{}/responses/edit", form.id))
        .header("X-Response-Token", &form.edit_token)
        .json(&json!({ "ciphertext": "sealed-again" }))
        .send()
        .await
        .unwrap()
}

async fn header_image(base: &str, client: &Client, form_id: Uuid) -> Response {
    client
        .get(format!("{base}/api/v1/forms/{form_id}/header-image"))
        .send()
        .await
        .unwrap()
}

async fn public_fetch(base: &str, client: &Client, form_id: Uuid) -> Response {
    client
        .get(format!("{base}/api/v1/forms/{form_id}/public"))
        .send()
        .await
        .unwrap()
}

/// Calls all six public routes as a respondent and expects the one refusal.
async fn assert_all_refused(base: &str, form: &Form, reason: &str) {
    let anyone = Client::new();
    let unlock = anyone
        .post(format!("{base}/api/v1/forms/{}/unlock", form.id))
        .json(&json!({ "verifier": common::opaque_verifier() }))
        .send()
        .await
        .unwrap();
    for (route, response) in [
        ("public", public_fetch(base, &anyone, form.id).await),
        ("unlock", unlock),
        ("submit", submit(base, &anyone, form.id).await),
        ("edit", edit(base, form).await),
        ("upload", upload(base, &anyone, form.id).await),
        ("header", header_image(base, &anyone, form.id).await),
    ] {
        let (status, body) = json_of(response).await;
        assert_eq!(status, 403, "{route} on a form that is {reason}");
        assert_eq!(
            body["error"]["code"], "form_unavailable",
            "{route} on a form that is {reason}"
        );
    }
}

async fn assert_all_served(base: &str, form: &Form) {
    let anyone = Client::new();
    for (route, response) in [
        ("public", public_fetch(base, &anyone, form.id).await),
        ("submit", submit(base, &anyone, form.id).await),
        ("edit", edit(base, form).await),
        ("upload", upload(base, &anyone, form.id).await),
        ("header", header_image(base, &anyone, form.id).await),
    ] {
        assert_eq!(response.status(), 200, "{route}");
    }
}

async fn set_suspended(db: &PgPool, user_id: Uuid, suspended: bool) {
    sqlx::query("UPDATE users SET suspended_at = CASE WHEN $2 THEN now() END WHERE id = $1")
        .bind(user_id)
        .bind(suspended)
        .execute(db)
        .await
        .unwrap();
}

async fn add_member(db: &PgPool, form_id: Uuid, user_id: Uuid, role: &str) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO form_members (
            id, form_id, user_id, role, state, key_scheme,
            encrypted_form_data_key, encrypted_form_private_key
         ) VALUES ($1, $2, $3, $4, 'active', 'account_sealed_box_v1',
                   'sealed-data-key', 'sealed-private-key')",
    )
    .bind(id)
    .bind(form_id)
    .bind(user_id)
    .bind(role)
    .execute(db)
    .await
    .unwrap();
    id
}

#[tokio::test]
async fn a_blocked_form_is_refused_everywhere_and_unblocking_restores_it() {
    let base = common::base_url();
    let form = form_with_response(&base).await;
    let admin = admin(&base).await;

    // Twice each: a repeat succeeds and changes nothing.
    for _ in 0..2 {
        let (status, body) =
            json_of(takedown(&base, &admin.0.client, form.id, "block").await).await;
        assert_eq!(status, 200);
        assert_eq!(body["data"], json!({ "blocked": true }));
    }
    assert_all_refused(&base, &form, "blocked").await;

    for _ in 0..2 {
        let (status, body) =
            json_of(takedown(&base, &admin.0.client, form.id, "unblock").await).await;
        assert_eq!(status, 200);
        assert_eq!(body["data"], json!({ "blocked": false }));
    }
    assert_all_served(&base, &form).await;
}

/// The creator's browser chooses a form's id, so a deleted one must not come
/// back: its owner could undo a block by making the form again behind the same
/// link, and anyone who had the link could put a form of their own there.
#[tokio::test]
async fn a_deleted_forms_id_cannot_be_used_again() {
    let base = common::base_url();
    let admin = admin(&base).await;
    let form = form_with_response(&base).await;
    assert_eq!(
        takedown(&base, &admin.0.client, form.id, "block")
            .await
            .status(),
        200
    );
    let deleted = form
        .owner
        .client
        .delete(format!("{base}/api/v1/forms/{}", form.id))
        .send()
        .await
        .unwrap();
    assert_eq!(deleted.status(), 200);

    let someone_else = account(&base).await;
    for client in [&form.owner.client, &someone_else.client] {
        let again = client
            .post(format!("{base}/api/v1/forms"))
            .json(&json!({
                "id": form.id,
                "title_ciphertext": "title",
                "schema_ciphertext": "schema",
                "form_public_key": "public-key",
                "wrapped_form_data_key": "data-key",
                "wrapped_form_private_key": "private-key",
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(again.status(), 400);
    }
    let (status, _) = json_of(public_fetch(&base, &Client::new(), form.id).await).await;
    assert_eq!(status, 404);
}

/// The two at once: the insert waits for the deletion and then still sees it.
#[tokio::test]
async fn an_insert_that_raced_the_deletion_is_refused_too() {
    let base = common::base_url();
    let db = test_db().await;
    let form = form_with_response(&base).await;
    let mut deletion = db.begin().await.unwrap();
    sqlx::query("DELETE FROM forms WHERE id = $1")
        .bind(form.id)
        .execute(&mut *deletion)
        .await
        .unwrap();
    let insert = tokio::spawn({
        let db = db.clone();
        async move {
            sqlx::query(
                "INSERT INTO forms (id, title_ciphertext, schema_ciphertext, form_public_key)
                 VALUES ($1, 't', 's', 'k')",
            )
            .bind(form.id)
            .execute(&db)
            .await
        }
    });
    wait_for_blocked_statement(&db).await;
    deletion.commit().await.unwrap();
    let refused = insert.await.unwrap().unwrap_err();
    assert!(
        refused
            .as_database_error()
            .is_some_and(|error| error.is_unique_violation())
    );
}

#[tokio::test]
async fn blocking_again_keeps_the_time_of_the_first_block() {
    let base = common::base_url();
    let db = test_db().await;
    let form = form_with_response(&base).await;
    let admin = admin(&base).await;
    let mut times = Vec::new();
    for _ in 0..2 {
        assert_eq!(
            takedown(&base, &admin.0.client, form.id, "block")
                .await
                .status(),
            200
        );
        times.push(
            sqlx::query_scalar::<_, Option<time::OffsetDateTime>>(
                "SELECT blocked_at FROM forms WHERE id = $1",
            )
            .bind(form.id)
            .fetch_one(&db)
            .await
            .unwrap(),
        );
    }
    assert!(times[0].is_some());
    assert_eq!(times[0], times[1]);
}

#[tokio::test]
async fn a_suspended_owners_form_is_refused_everywhere_until_reactivation() {
    let base = common::base_url();
    let db = test_db().await;
    let form = form_with_response(&base).await;

    set_suspended(&db, form.owner.id, true).await;
    assert_all_refused(&base, &form, "a suspended owner's").await;

    set_suspended(&db, form.owner.id, false).await;
    assert_all_served(&base, &form).await;
}

#[tokio::test]
async fn a_block_comes_before_the_password_screen() {
    let base = common::base_url();
    let form = form_with_response(&base).await;
    let verifier = common::opaque_verifier();
    patch(
        &base,
        &form.owner.client,
        form.id,
        json!({ "access_password": { "verifier": verifier }, "lock_ciphertext": "lock" }),
    )
    .await;
    let admin = admin(&base).await;
    takedown(&base, &admin.0.client, form.id, "block").await;

    assert_all_refused(&base, &form, "blocked and locked").await;
    let right_password = Client::new()
        .post(format!("{base}/api/v1/forms/{}/unlock", form.id))
        .json(&json!({ "verifier": verifier }))
        .send()
        .await
        .unwrap();
    let (status, body) = json_of(right_password).await;
    assert_eq!(status, 403);
    assert_eq!(body["error"]["code"], "form_unavailable");
}

#[tokio::test]
async fn members_still_read_and_delete_but_cannot_unblock() {
    let base = common::base_url();
    let db = test_db().await;
    let form = form_with_response(&base).await;
    let editor = account(&base).await;
    let viewer = account(&base).await;
    add_member(&db, form.id, editor.id, "editor").await;
    add_member(&db, form.id, viewer.id, "viewer").await;

    let (_, before) = workspace(&base, &form.owner.client, form.id).await;
    assert_eq!(before["data"]["blocked"], false);
    let (_, file) = json_of(upload(&base, &Client::new(), form.id).await).await;
    let file_id = file["data"]["attachment_id"].as_str().unwrap();
    let admin = admin(&base).await;
    takedown(&base, &admin.0.client, form.id, "block").await;

    for member in [&form.owner, &editor, &viewer] {
        let (status, body) = workspace(&base, &member.client, form.id).await;
        assert_eq!(status, 200);
        assert_eq!(body["data"]["blocked"], true);

        let (status, body) = json_of(
            member
                .client
                .get(format!("{base}/api/v1/forms/{}/responses", form.id))
                .send()
                .await
                .unwrap(),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(body["data"]["responses"].as_array().unwrap().len(), 1);

        let download = member
            .client
            .get(format!(
                "{base}/api/v1/forms/{}/attachments/{file_id}",
                form.id
            ))
            .send()
            .await
            .unwrap();
        assert_eq!(download.status(), 200);

        // The workspace reads the header through the respondents' route.
        let header = header_image(&base, &member.client, form.id).await;
        assert_eq!(header.status(), 200);
        assert_eq!(header.headers()["cache-control"], "private, no-store");

        // Membership opens nothing else a respondent is refused.
        for response in [
            public_fetch(&base, &member.client, form.id).await,
            submit(&base, &member.client, form.id).await,
            upload(&base, &member.client, form.id).await,
        ] {
            let (status, body) = json_of(response).await;
            assert_eq!(status, 403);
            assert_eq!(body["error"]["code"], "form_unavailable");
        }

        let receipt =
            common::reauthentication_receipt(&base, &member.client, common::TEST_PASSWORD).await;
        let unblock = takedown_with(&base, &member.client, form.id, "unblock", &receipt).await;
        assert_eq!(unblock.status(), 401);
    }

    let (_, listed) = json_of(
        editor
            .client
            .get(format!("{base}/api/v1/forms/{}/responses", form.id))
            .send()
            .await
            .unwrap(),
    )
    .await;
    let response_id = listed["data"]["responses"][0]["id"].as_str().unwrap();
    let (_, current) = workspace(&base, &editor.client, form.id).await;
    let (status, body) = json_of(
        editor
            .client
            .delete(format!(
                "{base}/api/v1/forms/{}/responses/{response_id}",
                form.id
            ))
            .json(&json!({
                "attachment_ids": [],
                "expected_version": current["data"]["version"],
            }))
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(status, 200, "{body}");

    // An ordinary edit goes through and leaves the block in place, even one
    // that names the field.
    patch(
        &base,
        &form.owner.client,
        form.id,
        json!({ "title_ciphertext": "renamed", "accepting_responses": true, "blocked": false }),
    )
    .await;
    let (_, body) = workspace(&base, &form.owner.client, form.id).await;
    assert_eq!(body["data"]["title_ciphertext"], "renamed");
    assert_eq!(body["data"]["blocked"], true);

    let deleted = form
        .owner
        .client
        .delete(format!("{base}/api/v1/forms/{}", form.id))
        .send()
        .await
        .unwrap();
    assert_eq!(deleted.status(), 200);
    let (status, _) = workspace(&base, &form.owner.client, form.id).await;
    assert_eq!(status, 404);
}

#[tokio::test]
async fn a_collaborator_still_reads_a_suspended_owners_form() {
    let base = common::base_url();
    let db = test_db().await;
    let form = form_with_response(&base).await;
    let viewer = account(&base).await;
    add_member(&db, form.id, viewer.id, "viewer").await;
    set_suspended(&db, form.owner.id, true).await;

    let (status, body) = workspace(&base, &viewer.client, form.id).await;
    assert_eq!(status, 200);
    // Not a takedown: the notice would tell the collaborator the wrong thing.
    assert_eq!(body["data"]["blocked"], false);
    assert_eq!(
        header_image(&base, &viewer.client, form.id).await.status(),
        200
    );
}

#[tokio::test]
async fn a_transfer_keeps_the_block() {
    let base = common::base_url();
    let db = test_db().await;
    let form = form_with_response(&base).await;
    let editor = account(&base).await;
    let member_id = add_member(&db, form.id, editor.id, "editor").await;
    let admin = admin(&base).await;
    takedown(&base, &admin.0.client, form.id, "block").await;

    let transferred = form
        .owner
        .client
        .post(format!(
            "{base}/api/v1/forms/{}/transfer-ownership",
            form.id
        ))
        .json(&json!({ "member_id": member_id }))
        .send()
        .await
        .unwrap();
    assert_eq!(transferred.status(), 200);

    let (_, body) = workspace(&base, &editor.client, form.id).await;
    assert_eq!(body["data"]["role"], "owner");
    assert_eq!(body["data"]["blocked"], true);
    assert_all_refused(&base, &form, "blocked and transferred").await;
}

#[tokio::test]
async fn only_an_admin_with_fresh_proof_can_block() {
    let base = common::base_url();
    let form = form_with_response(&base).await;

    let anonymous = takedown_with(&base, &Client::new(), form.id, "block", "x").await;
    assert_eq!(anonymous.status(), 401);
    let owner = &form.owner.client;
    let receipt = common::reauthentication_receipt(&base, owner, common::TEST_PASSWORD).await;
    let not_admin = takedown_with(&base, owner, form.id, "block", &receipt).await;
    assert_eq!(not_admin.status(), 401);

    let admin = admin(&base).await;
    let stale = takedown_with(&base, &admin.0.client, form.id, "block", "not-a-receipt").await;
    assert_eq!(stale.status(), 401);
    let receipt =
        common::reauthentication_receipt(&base, &admin.0.client, common::TEST_PASSWORD).await;
    let missing = takedown_with(&base, &admin.0.client, Uuid::new_v4(), "block", &receipt).await;
    assert_eq!(missing.status(), 404);
    // Single use: the attempt above spent it.
    let reused = takedown_with(&base, &admin.0.client, form.id, "block", &receipt).await;
    assert_eq!(reused.status(), 401);

    let anyone = Client::new();
    assert_eq!(public_fetch(&base, &anyone, form.id).await.status(), 200);
}

#[tokio::test]
async fn the_answer_and_the_audit_log_name_the_form_and_not_its_owner() {
    let base = common::base_url();
    let form = form_with_response(&base).await;
    let admin = admin(&base).await;
    let owner_id = form.owner.id.to_string();

    takedown_with(&base, &admin.0.client, form.id, "block", "not-a-receipt").await;
    for action in ["block", "unblock"] {
        let answer = takedown(&base, &admin.0.client, form.id, action)
            .await
            .text()
            .await
            .unwrap();
        assert!(!answer.contains(&owner_id));
        assert!(!answer.contains(&form.owner.email));
    }

    let rows: Vec<(String, String, Uuid, Option<Uuid>)> = sqlx::query_as(
        "SELECT action, result, actor_user_id, target_user_id
         FROM admin_audit_events
         WHERE actor_user_id = $1 ORDER BY id",
    )
    .bind(admin.0.id)
    .fetch_all(&test_db().await)
    .await
    .unwrap();
    let expected = [
        ("form_blocked", "rejected"),
        ("form_blocked", "succeeded"),
        ("form_unblocked", "succeeded"),
    ]
    .map(|(action, result)| {
        (
            action.to_string(),
            result.to_string(),
            admin.0.id,
            Some(form.id),
        )
    });
    assert_eq!(rows, expected);

    let (status, log) = json_of(
        admin
            .0
            .client
            .get(format!("{base}/api/v1/admin/audit?action=form_blocked"))
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        log["data"]["events"][0]["target_user_id"],
        form.id.to_string()
    );
}

/// Waits until some statement in this database is queued behind a row lock.
async fn wait_for_blocked_statement(db: &PgPool) {
    for _ in 0..100 {
        let waiting: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM pg_stat_activity
             WHERE datname = current_database() AND wait_event_type = 'Lock'",
        )
        .fetch_one(db)
        .await
        .unwrap();
        if waiting > 0 {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("the request never reached the row lock");
}

#[tokio::test]
async fn a_write_already_waiting_on_the_form_loses_to_the_block() {
    let base = common::base_url();
    let db = test_db().await;

    for (cause, sql) in [
        ("block", "UPDATE forms SET blocked_at = now() WHERE id = $1"),
        (
            "suspension",
            "UPDATE users SET suspended_at = now() WHERE id =
               (SELECT user_id FROM form_members WHERE form_id = $1 AND role = 'owner')",
        ),
    ] {
        for route in ["submit", "edit", "upload"] {
            let form = form_with_response(&base).await;
            let attachments_before = attachment_count(&db, form.id).await;

            // Uncommitted, so the request passes its first check and then
            // queues behind the row this holds.
            let mut pending = db.begin().await.unwrap();
            sqlx::query(sql)
                .bind(form.id)
                .execute(&mut *pending)
                .await
                .unwrap();
            let anyone = Client::new();
            let request = async {
                match route {
                    "submit" => submit(&base, &anyone, form.id).await,
                    "edit" => edit(&base, &form).await,
                    _ => upload(&base, &anyone, form.id).await,
                }
            };
            let release = async {
                wait_for_blocked_statement(&db).await;
                pending.commit().await.unwrap();
            };
            let (response, ()) = tokio::join!(request, release);

            let (status, body) = json_of(response).await;
            assert_eq!(status, 403, "{route} against a {cause}");
            assert_eq!(body["error"]["code"], "form_unavailable");
            let stored: Vec<String> =
                sqlx::query_scalar("SELECT ciphertext FROM responses WHERE form_id = $1")
                    .bind(form.id)
                    .fetch_all(&db)
                    .await
                    .unwrap();
            assert_eq!(stored, ["sealed"], "{route} against a {cause}");
            assert_eq!(attachment_count(&db, form.id).await, attachments_before);
        }
    }
}

async fn attachment_count(db: &PgPool, form_id: Uuid) -> i32 {
    sqlx::query_scalar("SELECT attachment_count FROM forms WHERE id = $1")
        .bind(form_id)
        .fetch_one(db)
        .await
        .unwrap()
}
