//! Invitations that travel as a link: who may use one, once, and that using it
//! never hands over a key.

mod common;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use common::CodeAccount;
use reqwest::{Client, Response};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::time::Duration;
use uuid::Uuid;

/// 32 random bytes as the browser writes them. Tokens, nonces and tags are all
/// this shape, and the server can check no more of them than that.
fn random_value() -> String {
    URL_SAFE_NO_PAD.encode([Uuid::new_v4().into_bytes(), Uuid::new_v4().into_bytes()].concat())
}

struct Person {
    client: Client,
    id: Uuid,
    public_key: String,
    /// The code of a private account; `None` for one with an email.
    code: Option<String>,
}

impl Person {
    fn short_name(&self) -> String {
        self.id.to_string()[28..].to_string()
    }
}

struct Link {
    id: Uuid,
    token: String,
    nonce: String,
}

struct Suite {
    db: PgPool,
    base: String,
}

async fn suite() -> Suite {
    dotenvy::dotenv().ok();
    let db = PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    sqlx::query(
        "UPDATE instance_settings
         SET registration_enabled = TRUE, code_accounts_enabled = TRUE,
             pow_difficulty = 1, register_rate_limit_per_hour = 500",
    )
    .execute(&db)
    .await
    .unwrap();
    Suite {
        db,
        base: common::base_url(),
    }
}

impl Suite {
    async fn with_sharing_key(&self, client: Client, id: Uuid, code: Option<String>) -> Person {
        let public_key = URL_SAFE_NO_PAD.encode(id.into_bytes().repeat(76));
        sqlx::query(
            "UPDATE users
             SET sharing_public_key = $2, wrapped_sharing_private_key = 'wrapped',
                 sharing_key_version = 1, sharing_key_created_at = now()
             WHERE id = $1",
        )
        .bind(id)
        .bind(&public_key)
        .execute(&self.db)
        .await
        .unwrap();
        Person {
            client,
            id,
            public_key,
            code,
        }
    }

    async fn private(&self) -> Person {
        let client = Client::builder().cookie_store(true).build().unwrap();
        let CodeAccount { id, code } = common::register_code_account(&self.base, &client).await;
        self.with_sharing_key(client, id, Some(code)).await
    }

    async fn with_email(&self) -> Person {
        let client = Client::builder().cookie_store(true).build().unwrap();
        let email = format!("link-{}@example.com", Uuid::now_v7());
        common::register_test_account(&self.base, &client, &email, common::TEST_PASSWORD).await;
        let id = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
            .bind(&email)
            .fetch_one(&self.db)
            .await
            .unwrap();
        self.with_sharing_key(client, id, None).await
    }

    async fn post(&self, person: &Person, path: &str, body: Value) -> Response {
        person
            .client
            .post(format!("{}/api/v1/{path}", self.base))
            .json(&body)
            .send()
            .await
            .unwrap()
    }

    async fn get(&self, person: &Person, path: &str) -> Value {
        data(
            person
                .client
                .get(format!("{}/api/v1/{path}", self.base))
                .send()
                .await
                .unwrap(),
        )
        .await
    }

    async fn delete(&self, person: &Person, path: &str) -> Response {
        person
            .client
            .delete(format!("{}/api/v1/{path}", self.base))
            .send()
            .await
            .unwrap()
    }

    async fn form(&self, owner: &Person) -> Uuid {
        let created = self
            .post(
                owner,
                "forms",
                json!({
                    "id": uuid::Uuid::new_v4(),
                    "title_ciphertext": "title",
                    "schema_ciphertext": "schema",
                    "form_public_key": "public-key",
                    "wrapped_form_data_key": "data-key",
                    "wrapped_form_private_key": "private-key",
                }),
            )
            .await;
        data(created).await["id"].as_str().unwrap().parse().unwrap()
    }

    async fn link(&self, owner: &Person, form_id: Uuid, role: &str) -> Link {
        let (token, nonce) = (random_value(), random_value());
        let created = self
            .post(
                owner,
                &format!("forms/{form_id}/invitations/link"),
                json!({ "role": role, "link_nonce": nonce, "token": token }),
            )
            .await;
        let id = data(created).await["id"].as_str().unwrap().parse().unwrap();
        Link { id, token, nonce }
    }

    async fn preview(&self, person: &Person, form_id: Uuid, token: &str) -> Response {
        let body = json!({ "form_id": form_id, "token": token });
        self.post(person, "invitations/link/preview", body).await
    }

    async fn accept(&self, person: &Person, form_id: Uuid, token: &str) -> Response {
        self.accept_with(person, form_id, token, &random_value())
            .await
    }

    async fn accept_with(
        &self,
        person: &Person,
        form_id: Uuid,
        token: &str,
        accept_tag: &str,
    ) -> Response {
        self.post(
            person,
            "invitations/link/accept",
            json!({
                "form_id": form_id,
                "token": token,
                "key_pin": random_value(),
                "accept_tag": accept_tag,
            }),
        )
        .await
    }

    /// Hands keys over, as the owner's browser does once the owner has said yes.
    async fn confirm(
        &self,
        owner: &Person,
        form_id: Uuid,
        member_id: Uuid,
        recipient_key: &str,
        accept_tag: Option<&str>,
    ) -> Response {
        let mut body = json!({
            "recipient_sharing_public_key": recipient_key,
            "encrypted_form_data_key": "sealed-data-key",
            "encrypted_form_private_key": "sealed-private-key",
        });
        if let Some(tag) = accept_tag {
            body["accept_tag"] = json!(tag);
        }
        owner
            .client
            .put(format!(
                "{}/api/v1/forms/{form_id}/members/{member_id}/key-grant",
                self.base
            ))
            .json(&body)
            .send()
            .await
            .unwrap()
    }

    async fn waiting(&self, owner: &Person) -> Vec<Value> {
        self.get(owner, "sharing/provisioning").await["items"]
            .as_array()
            .unwrap()
            .clone()
    }

    async fn membership(&self, form_id: Uuid, user_id: Uuid) -> Option<(Uuid, String)> {
        sqlx::query_as("SELECT id, state FROM form_members WHERE form_id = $1 AND user_id = $2")
            .bind(form_id)
            .bind(user_id)
            .fetch_optional(&self.db)
            .await
            .unwrap()
    }

    async fn invitation_status(&self, id: Uuid) -> (String, Option<String>) {
        sqlx::query_as("SELECT status, token_hash FROM form_invitations WHERE id = $1")
            .bind(id)
            .fetch_one(&self.db)
            .await
            .unwrap()
    }

    async fn add_active_editor(&self, form_id: Uuid, person: &Person) {
        sqlx::query(
            "INSERT INTO form_members (
                 id, form_id, user_id, role, state, key_scheme,
                 encrypted_form_data_key, encrypted_form_private_key
             ) VALUES ($1, $2, $3, 'editor', 'active', 'account_sealed_box_v1', 'k', 'k')",
        )
        .bind(Uuid::now_v7())
        .bind(form_id)
        .bind(person.id)
        .execute(&self.db)
        .await
        .unwrap();
    }

    /// One open invitation sent through the API, and one in every state that is
    /// over, each to an address of its own.
    async fn invite_by_email(&self, owner: &Person, form_id: Uuid) {
        let address = || format!("invited-{}@example.com", Uuid::now_v7());
        let sent = self
            .post(
                owner,
                &format!("forms/{form_id}/invitations"),
                json!({ "invited_email": address(), "role": "viewer" }),
            )
            .await;
        assert_eq!(sent.status(), 200);
        for status in ["accepted", "revoked", "expired", "delivery_failed"] {
            sqlx::query(
                "INSERT INTO form_invitations (
                     id, form_id, invited_email, role, status, expires_at, accepted_at
                 ) VALUES ($1, $2, $3, 'viewer', $4, now(),
                           CASE WHEN $4 = 'accepted' THEN now() END)",
            )
            .bind(Uuid::now_v7())
            .bind(form_id)
            .bind(address())
            .bind(status)
            .execute(&self.db)
            .await
            .unwrap();
        }
    }

    async fn email_invitations(&self, form_id: Uuid) -> i64 {
        sqlx::query_scalar(
            "SELECT count(*) FROM form_invitations WHERE form_id = $1 AND kind = 'email'",
        )
        .bind(form_id)
        .fetch_one(&self.db)
        .await
        .unwrap()
    }

    /// An instance admin, signed in with a second factor as the guard wants.
    async fn admin(&self) -> Person {
        let admin = self.with_email().await;
        let totp = common::enrol_totp(&self.base, &admin.client).await;
        let email: String = sqlx::query_scalar(
            "UPDATE users SET instance_admin = TRUE WHERE id = $1 RETURNING email::text",
        )
        .bind(admin.id)
        .fetch_one(&self.db)
        .await
        .unwrap();
        let verifier = common::auth_verifier(&email, common::TEST_PASSWORD);
        let body = json!({ "email": email, "verifier": verifier });
        let login = data(self.post(&admin, "auth/login", body).await).await;
        let body = json!({
            "pending_token": login["pending_token"],
            "code": common::code_from_next_step(&totp).await,
        });
        let verified = self.post(&admin, "auth/2fa/verify", body).await;
        assert_eq!(verified.status(), 200);
        admin
    }

    async fn opens_form(&self, person: &Person, form_id: Uuid) -> bool {
        person
            .client
            .get(format!("{}/api/v1/forms/{form_id}", self.base))
            .send()
            .await
            .unwrap()
            .status()
            .is_success()
    }
}

async fn data(response: Response) -> Value {
    let status = response.status();
    let mut body = response.json::<Value>().await.unwrap();
    assert_eq!(status, 200, "{body}");
    body["data"].take()
}

async fn assert_refused(response: Response, status: u16, code: &str) {
    let answered = response.status();
    let body = response.json::<Value>().await.unwrap();
    assert_eq!(
        (answered.as_u16(), body["error"]["code"].as_str().unwrap()),
        (status, code)
    );
    assert_eq!(body["data"], json!({}));
}

#[tokio::test]
async fn two_private_accounts_share_a_form_by_link_once_the_owner_confirms() {
    let suite = suite().await;
    let owner = suite.private().await;
    let guest = suite.private().await;
    let form_id = suite.form(&owner).await;
    let link = suite.link(&owner, form_id, "editor").await;

    let (kind, stored_hash, nonce, lasts_a_week): (String, String, String, bool) = sqlx::query_as(
        "SELECT kind, token_hash, link_nonce,
                expires_at BETWEEN now() + interval '7 days' - interval '1 minute'
                               AND now() + interval '7 days'
         FROM form_invitations WHERE id = $1",
    )
    .bind(link.id)
    .fetch_one(&suite.db)
    .await
    .unwrap();
    assert_eq!(kind, "link");
    assert_eq!(
        stored_hash,
        format!("{:x}", Sha256::digest(link.token.as_bytes()))
    );
    assert_eq!(nonce, link.nonce);
    assert!(lasts_a_week);

    let listed = suite
        .get(&owner, &format!("forms/{form_id}/collaboration"))
        .await;
    let invitation = &listed["invitations"][0];
    assert_eq!(invitation["kind"], "link");
    assert_eq!(invitation["link_nonce"], link.nonce);
    assert_eq!(invitation["invited_email"], Value::Null);
    assert!(!listed.to_string().contains(&link.token));

    // The role and nothing else: not the owner, not the form.
    let preview = data(suite.preview(&guest, form_id, &link.token).await).await;
    assert_eq!(preview, json!({ "role": "editor" }));

    let tag = random_value();
    let accepted = data(suite.accept_with(&guest, form_id, &link.token, &tag).await).await;
    assert_eq!(
        accepted,
        json!({ "form_id": form_id, "membership_state": "awaiting_keys" })
    );
    // What keeps the account from being deleted as unused once the
    // owner removes them.
    let used: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM account_usage WHERE user_id = $1
                        AND updated_at = date_trunc('day', updated_at, 'UTC'))",
    )
    .bind(guest.id)
    .fetch_one(&suite.db)
    .await
    .unwrap();
    assert!(used);
    assert!(!suite.opens_form(&guest, form_id).await);

    let items = suite.waiting(&owner).await;
    assert_eq!(items.len(), 1);
    let item = &items[0];
    assert_eq!(item["accept_tag"], tag);
    assert_eq!(item["link_nonce"], link.nonce);
    assert_eq!(item["short_name"], guest.short_name());
    assert_eq!(item["role"], "editor");
    assert_eq!(item["member_email"], Value::Null);
    assert_eq!(item["approval_tag"], Value::Null);
    assert_eq!(item["recipient_sharing_public_key"], guest.public_key);
    assert!(!item.to_string().contains(&link.token));

    // Asking for the list is not a confirmation.
    let (member_id, state) = suite.membership(form_id, guest.id).await.unwrap();
    assert_eq!(state, "awaiting_keys");

    let confirmed = suite
        .confirm(&owner, form_id, member_id, &guest.public_key, Some(&tag))
        .await;
    assert_eq!(
        data(confirmed).await,
        json!({ "membership_state": "active" })
    );
    assert!(suite.opens_form(&guest, form_id).await);
    assert!(suite.waiting(&owner).await.is_empty());

    // The same confirmation again, after a reply that never arrived.
    let repeated = suite
        .confirm(&owner, form_id, member_id, &guest.public_key, Some(&tag))
        .await;
    assert_eq!(repeated.status(), 200);
}

#[tokio::test]
async fn an_email_account_can_make_and_use_a_link_too() {
    let suite = suite().await;
    let owner = suite.with_email().await;
    let guest = suite.with_email().await;
    let form_id = suite.form(&owner).await;
    let link = suite.link(&owner, form_id, "viewer").await;
    assert_eq!(
        suite.accept(&guest, form_id, &link.token).await.status(),
        200
    );

    // Shown by address, but with no approval tag: only the accept tag vouches.
    let items = suite.waiting(&owner).await;
    assert_eq!(items.len(), 1);
    assert!(items[0]["member_email"].is_string());
    assert_eq!(items[0]["short_name"], Value::Null);
    assert_eq!(items[0]["approval_tag"], Value::Null);
    assert!(items[0]["accept_tag"].is_string());
}

#[tokio::test]
async fn a_link_works_once() {
    let suite = suite().await;
    let owner = suite.private().await;
    let first = suite.private().await;
    let second = suite.private().await;
    let form_id = suite.form(&owner).await;
    let link = suite.link(&owner, form_id, "viewer").await;

    assert_eq!(
        suite.accept(&first, form_id, &link.token).await.status(),
        200
    );
    assert_eq!(
        suite.invitation_status(link.id).await,
        ("accepted".to_string(), None)
    );
    assert_refused(
        suite.preview(&second, form_id, &link.token).await,
        404,
        "not_found",
    )
    .await;
    assert_refused(
        suite.accept(&second, form_id, &link.token).await,
        404,
        "not_found",
    )
    .await;
    assert!(suite.membership(form_id, second.id).await.is_none());
}

#[tokio::test]
async fn two_people_using_one_link_at_once_make_one_member() {
    let suite = suite().await;
    let owner = suite.private().await;
    let first = suite.private().await;
    let second = suite.private().await;
    let form_id = suite.form(&owner).await;

    for _ in 0..5 {
        let link = suite.link(&owner, form_id, "viewer").await;
        let (one, two) = tokio::join!(
            suite.accept(&first, form_id, &link.token),
            suite.accept(&second, form_id, &link.token),
        );
        let mut statuses = [one.status().as_u16(), two.status().as_u16()];
        statuses.sort();
        assert_eq!(statuses, [200, 404]);
        let removed =
            sqlx::query("DELETE FROM form_members WHERE form_id = $1 AND role <> 'owner'")
                .bind(form_id)
                .execute(&suite.db)
                .await
                .unwrap();
        assert_eq!(removed.rows_affected(), 1);
    }
}

#[tokio::test]
async fn an_expired_link_is_refused_before_any_cleanup_runs() {
    let suite = suite().await;
    let owner = suite.private().await;
    let guest = suite.private().await;
    let form_id = suite.form(&owner).await;
    let link = suite.link(&owner, form_id, "viewer").await;
    sqlx::query("UPDATE form_invitations SET expires_at = now() WHERE id = $1")
        .bind(link.id)
        .execute(&suite.db)
        .await
        .unwrap();
    assert_refused(
        suite.preview(&guest, form_id, &link.token).await,
        404,
        "not_found",
    )
    .await;
    assert_refused(
        suite.accept(&guest, form_id, &link.token).await,
        404,
        "not_found",
    )
    .await;
}

#[tokio::test]
async fn only_the_owner_can_cancel_a_link_and_cancelling_ends_it() {
    let suite = suite().await;
    let owner = suite.private().await;
    let guest = suite.private().await;
    let form_id = suite.form(&owner).await;
    let link = suite.link(&owner, form_id, "viewer").await;
    let path = format!("forms/{form_id}/invitations/{}", link.id);

    assert_refused(suite.delete(&guest, &path).await, 404, "not_found").await;
    assert_eq!(
        suite.preview(&guest, form_id, &link.token).await.status(),
        200
    );
    assert_eq!(suite.delete(&owner, &path).await.status(), 200);
    assert_eq!(
        suite.invitation_status(link.id).await,
        ("revoked".to_string(), None)
    );
    assert_refused(
        suite.accept(&guest, form_id, &link.token).await,
        404,
        "not_found",
    )
    .await;
}

#[tokio::test]
async fn a_link_only_works_for_its_own_form() {
    let suite = suite().await;
    let owner = suite.private().await;
    let guest = suite.private().await;
    let form_id = suite.form(&owner).await;
    let other_form_id = suite.form(&owner).await;
    let link = suite.link(&owner, form_id, "viewer").await;
    for refused in [
        suite.preview(&guest, other_form_id, &link.token).await,
        suite.accept(&guest, other_form_id, &link.token).await,
        suite.accept(&guest, form_id, &random_value()).await,
    ] {
        assert_refused(refused, 404, "not_found").await;
    }

    // Nor can its member be confirmed through another form.
    let tag = random_value();
    suite.accept_with(&guest, form_id, &link.token, &tag).await;
    let (member_id, _) = suite.membership(form_id, guest.id).await.unwrap();
    assert_refused(
        suite
            .confirm(
                &owner,
                other_form_id,
                member_id,
                &guest.public_key,
                Some(&tag),
            )
            .await,
        404,
        "not_found",
    )
    .await;
}

#[tokio::test]
async fn a_member_cannot_spend_a_link_meant_for_someone_else() {
    let suite = suite().await;
    let owner = suite.private().await;
    let guest = suite.private().await;
    let form_id = suite.form(&owner).await;
    let link = suite.link(&owner, form_id, "viewer").await;
    assert_refused(
        suite.accept(&owner, form_id, &link.token).await,
        409,
        "conflict",
    )
    .await;
    assert_eq!(
        suite.accept(&guest, form_id, &link.token).await.status(),
        200
    );
}

#[tokio::test]
async fn only_the_owner_makes_links_and_only_well_formed_ones() {
    let suite = suite().await;
    let owner = suite.private().await;
    let editor = suite.private().await;
    let stranger = suite.private().await;
    let form_id = suite.form(&owner).await;
    suite.add_active_editor(form_id, &editor).await;

    let path = format!("forms/{form_id}/invitations/link");
    let good = json!({ "role": "viewer", "link_nonce": random_value(), "token": random_value() });
    for person in [&editor, &stranger] {
        let refused = suite.post(person, &path, good.clone()).await;
        assert_refused(refused, 404, "not_found").await;
    }
    for (field, value) in [
        ("role", json!("owner")),
        ("link_nonce", json!("short")),
        ("token", json!("short")),
        // A client that sends the secret is stopped rather than obeyed.
        ("secret", json!(random_value())),
    ] {
        let mut bad = good.clone();
        bad[field] = value;
        assert_refused(suite.post(&owner, &path, bad).await, 400, "bad_request").await;
    }
    assert_eq!(suite.post(&owner, &path, good.clone()).await.status(), 200);
    assert_refused(suite.post(&owner, &path, good).await, 409, "conflict").await;

    let signed_out = Client::new();
    for route in ["invitations/link/preview", "invitations/link/accept"] {
        let response = signed_out
            .post(format!("{}/api/v1/{route}", suite.base))
            .json(&json!({
                "form_id": form_id, "token": random_value(),
                "key_pin": random_value(), "accept_tag": random_value(),
            }))
            .send()
            .await
            .unwrap();
        assert_refused(response, 401, "unauthorized").await;
    }
}

#[tokio::test]
async fn an_account_with_no_sharing_key_cannot_accept_and_does_not_use_the_link() {
    let suite = suite().await;
    let owner = suite.private().await;
    let guest = suite.private().await;
    let form_id = suite.form(&owner).await;
    let link = suite.link(&owner, form_id, "viewer").await;
    sqlx::query(
        "UPDATE users SET sharing_public_key = NULL, wrapped_sharing_private_key = NULL,
             sharing_key_version = NULL, sharing_key_created_at = NULL
         WHERE id = $1",
    )
    .bind(guest.id)
    .execute(&suite.db)
    .await
    .unwrap();
    assert_refused(
        suite.accept(&guest, form_id, &link.token).await,
        400,
        "bad_request",
    )
    .await;
    assert_eq!(suite.invitation_status(link.id).await.0, "pending");
}

#[tokio::test]
async fn keys_go_only_to_the_acceptance_the_owner_confirmed() {
    let suite = suite().await;
    let owner = suite.private().await;
    let guest = suite.private().await;
    let stranger = suite.private().await;
    let editor = suite.private().await;
    let form_id = suite.form(&owner).await;
    suite.add_active_editor(form_id, &editor).await;
    let link = suite.link(&owner, form_id, "viewer").await;
    let tag = random_value();
    suite.accept_with(&guest, form_id, &link.token, &tag).await;
    let (member_id, _) = suite.membership(form_id, guest.id).await.unwrap();

    for (person, key, sent_tag, why) in [
        (&stranger, &guest.public_key, Some(tag.as_str()), "stranger"),
        (&editor, &guest.public_key, Some(tag.as_str()), "an editor"),
        (&guest, &guest.public_key, Some(tag.as_str()), "the guest"),
        (
            &owner,
            &stranger.public_key,
            Some(tag.as_str()),
            "swapped key",
        ),
        (&owner, &guest.public_key, None, "no tag"),
        (&owner, &guest.public_key, Some("another"), "wrong tag"),
    ] {
        let response = suite
            .confirm(person, form_id, member_id, key, sent_tag)
            .await;
        assert!(response.status().is_client_error(), "{why} was let through");
        assert_eq!(
            suite.membership(form_id, guest.id).await.unwrap().1,
            "awaiting_keys",
            "{why}"
        );
    }
}

#[tokio::test]
async fn a_member_put_in_the_database_with_no_tag_is_never_offered_for_keys() {
    let suite = suite().await;
    let owner = suite.private().await;
    let planted = suite.private().await;
    let form_id = suite.form(&owner).await;
    sqlx::query(
        "INSERT INTO form_members (id, form_id, user_id, role, state)
         VALUES ($1, $2, $3, 'editor', 'awaiting_keys')",
    )
    .bind(Uuid::now_v7())
    .bind(form_id)
    .bind(planted.id)
    .execute(&suite.db)
    .await
    .unwrap();
    assert!(suite.waiting(&owner).await.is_empty());
}

#[tokio::test]
async fn a_transfer_ends_links_and_removes_members_still_waiting_on_one() {
    let suite = suite().await;
    let owner = suite.private().await;
    let successor = suite.private().await;
    let guest = suite.private().await;
    let late = suite.private().await;
    let form_id = suite.form(&owner).await;

    let link = suite.link(&owner, form_id, "editor").await;
    let successor_tag = random_value();
    suite
        .accept_with(&successor, form_id, &link.token, &successor_tag)
        .await;
    let (successor_member, _) = suite.membership(form_id, successor.id).await.unwrap();
    let confirmed = suite
        .confirm(
            &owner,
            form_id,
            successor_member,
            &successor.public_key,
            Some(&successor_tag),
        )
        .await;
    assert_eq!(confirmed.status(), 200);

    let used = suite.link(&owner, form_id, "viewer").await;
    let guest_tag = random_value();
    suite
        .accept_with(&guest, form_id, &used.token, &guest_tag)
        .await;
    let (guest_member, _) = suite.membership(form_id, guest.id).await.unwrap();
    let pending = suite.link(&owner, form_id, "viewer").await;

    let transferred = suite
        .post(
            &owner,
            &format!("forms/{form_id}/transfer-ownership"),
            json!({ "member_id": successor_member }),
        )
        .await;
    assert_eq!(transferred.status(), 200);

    assert_eq!(
        suite.invitation_status(pending.id).await,
        ("revoked".to_string(), None)
    );
    assert_refused(
        suite.accept(&late, form_id, &pending.token).await,
        404,
        "not_found",
    )
    .await;
    // Neither the old owner nor the new one can confirm after the transfer.
    for person in [&owner, &successor] {
        let refused = suite
            .confirm(
                person,
                form_id,
                guest_member,
                &guest.public_key,
                Some(&guest_tag),
            )
            .await;
        assert!(refused.status().is_client_error());
    }
    assert!(suite.membership(form_id, guest.id).await.is_none());
    // An active member who came by a link keeps their place.
    assert!(suite.opens_form(&owner, form_id).await);

    // The new owner can invite them again.
    let again = suite.link(&successor, form_id, "viewer").await;
    assert_eq!(
        suite.accept(&guest, form_id, &again.token).await.status(),
        200
    );
}

/// A private account does not hold other people's addresses, so a form it is
/// given arrives without the ones its last owner invited.
#[tokio::test]
async fn a_form_given_to_a_private_account_loses_its_email_invitations() {
    let suite = suite().await;
    let owner = suite.with_email().await;
    let private = suite.private().await;
    let by_email = suite.with_email().await;
    let admin = suite.admin().await;

    let mut left = Vec::new();
    for by_admin in [false, true] {
        for successor in [&private, &by_email] {
            let form_id = suite.form(&owner).await;
            suite.add_active_editor(form_id, successor).await;
            suite.invite_by_email(&owner, form_id).await;
            assert_eq!(suite.email_invitations(form_id).await, 5);
            let (member_id, _) = suite.membership(form_id, successor.id).await.unwrap();
            let (caller, path) = if by_admin {
                (&admin, format!("admin/forms/{form_id}/transfer"))
            } else {
                (&owner, format!("forms/{form_id}/transfer-ownership"))
            };
            let body = json!({ "member_id": member_id });
            assert_eq!(suite.post(caller, &path, body).await.status(), 200);
            left.push(suite.email_invitations(form_id).await);
        }
    }
    sqlx::query("UPDATE users SET instance_admin = FALSE WHERE id = $1")
        .bind(admin.id)
        .execute(&suite.db)
        .await
        .unwrap();
    // An email account keeps them, as before.
    assert_eq!(left, [0, 5, 0, 5]);
}

/// The form goes with its owner, so somebody who joined now would lose it
/// again, and a deletion that stopped partway could no longer be finished.
#[tokio::test]
async fn nobody_joins_a_form_whose_owner_is_being_deleted() {
    let suite = suite().await;
    let owner = suite.with_email().await;
    let by_link = suite.private().await;
    let by_email = suite.with_email().await;
    let address: String = sqlx::query_scalar("SELECT email::text FROM users WHERE id = $1")
        .bind(by_email.id)
        .fetch_one(&suite.db)
        .await
        .unwrap();
    let form_id = suite.form(&owner).await;
    let link = suite.link(&owner, form_id, "viewer").await;
    let body = json!({ "invited_email": address, "role": "viewer" });
    let path = format!("forms/{form_id}/invitations");
    data(suite.post(&owner, &path, body).await).await;
    let token = common::latest_invitation_token_for(&address).await;
    let body = json!({ "token": token });
    data(suite.post(&by_email, "invitations/continue", body).await).await;

    sqlx::query("UPDATE users SET deletion_started_at = now() WHERE id = $1")
        .bind(owner.id)
        .execute(&suite.db)
        .await
        .unwrap();

    let linked = suite.accept(&by_link, form_id, &link.token).await;
    assert_refused(linked, 404, "not_found").await;
    let pin = json!({ "key_pin": random_value() });
    let emailed = suite
        .post(&by_email, "invitations/current/accept", pin)
        .await;
    assert_refused(emailed, 404, "not_found").await;
    for person in [&by_link, &by_email] {
        assert_eq!(suite.membership(form_id, person.id).await, None);
    }
}

#[tokio::test]
async fn a_private_account_cannot_invite_by_email_or_look_an_address_up() {
    let suite = suite().await;
    let owner = suite.private().await;
    let form_id = suite.form(&owner).await;
    let address = format!("never-stored-{}@example.com", Uuid::now_v7());
    for path in ["invitations", "invitations/recipient-key"] {
        let refused = suite
            .post(
                &owner,
                &format!("forms/{form_id}/{path}"),
                json!({ "invited_email": address, "role": "viewer" }),
            )
            .await;
        assert_refused(refused, 400, "wrong_account_type").await;
    }
    let link = suite.link(&owner, form_id, "viewer").await;
    let resend = suite
        .post(
            &owner,
            &format!("forms/{form_id}/invitations/{}/resend", link.id),
            json!({ "invited_email": address, "role": "viewer" }),
        )
        .await;
    assert_refused(resend, 400, "wrong_account_type").await;
    let stored: i64 =
        sqlx::query_scalar("SELECT count(*) FROM form_invitations WHERE invited_email = $1")
            .bind(&address)
            .fetch_one(&suite.db)
            .await
            .unwrap();
    assert_eq!(stored, 0);
}

#[tokio::test]
async fn the_email_routes_do_not_take_a_link() {
    let suite = suite().await;
    let owner = suite.with_email().await;
    let guest = suite.with_email().await;
    let form_id = suite.form(&owner).await;
    let link = suite.link(&owner, form_id, "viewer").await;
    let continued = suite
        .post(
            &guest,
            "invitations/continue",
            json!({ "token": link.token }),
        )
        .await;
    assert_refused(continued, 404, "not_found").await;
    let resend = suite
        .post(
            &owner,
            &format!("forms/{form_id}/invitations/{}/resend", link.id),
            json!({ "invited_email": "someone@example.com", "role": "viewer" }),
        )
        .await;
    assert_refused(resend, 404, "not_found").await;
    assert_eq!(suite.invitation_status(link.id).await.0, "pending");
}

/// As with an email invitation: blocking stops the public, not the members.
#[tokio::test]
async fn a_blocked_form_can_still_be_shared_and_a_suspended_account_can_do_neither() {
    let suite = suite().await;
    let owner = suite.private().await;
    let guest = suite.private().await;
    let suspended = suite.private().await;
    let form_id = suite.form(&owner).await;
    sqlx::query("UPDATE forms SET blocked_at = now() WHERE id = $1")
        .bind(form_id)
        .execute(&suite.db)
        .await
        .unwrap();
    let link = suite.link(&owner, form_id, "viewer").await;
    sqlx::query("UPDATE users SET suspended_at = now() WHERE id = $1")
        .bind(suspended.id)
        .execute(&suite.db)
        .await
        .unwrap();
    assert_refused(
        suite.accept(&suspended, form_id, &link.token).await,
        401,
        "unauthorized",
    )
    .await;
    assert_eq!(
        suite.accept(&guest, form_id, &link.token).await.status(),
        200
    );
}

#[tokio::test]
async fn the_limits_count_by_account_and_hold_no_address() {
    let suite = suite().await;
    let guest = suite.private().await;
    let mut last = 0;
    for _ in 0..200 {
        let response = suite.preview(&guest, Uuid::new_v4(), &random_value()).await;
        last = response.status().as_u16();
        if last == 429 {
            break;
        }
    }
    assert_eq!(last, 429, "no limit on opening links");
    assert_refused(
        suite.accept(&guest, Uuid::new_v4(), &random_value()).await,
        429,
        "rate_limited",
    )
    .await;

    let url =
        std::env::var("TEST_REDIS_URL").unwrap_or_else(|_| "redis://localhost:6379".to_string());
    let mut redis = redis::Client::open(url)
        .unwrap()
        .get_connection_manager()
        .await
        .unwrap();
    let keys: Vec<String> = redis::AsyncCommands::keys(&mut redis, "ratelimit:invite_link*")
        .await
        .unwrap();
    assert!(keys.contains(&format!("ratelimit:invite_link_user_hour:{}", guest.id)));
}

/// The unused account sweep and account deletion both hold the `users` row and
/// then reach memberships and invitations through its foreign keys. A removed
/// member still has a used link behind them, which is what could close a cycle
/// with an accept that holds the form and waits for that same row.
#[tokio::test]
async fn accepting_again_after_removal_does_not_deadlock_with_the_account_going_away() {
    let suite = suite().await;
    let owner = suite.private().await;
    let guest = suite.private().await;
    let form_id = suite.form(&owner).await;
    let first = suite.link(&owner, form_id, "viewer").await;
    suite.accept(&guest, form_id, &first.token).await;
    let (member_id, _) = suite.membership(form_id, guest.id).await.unwrap();
    let removed = suite
        .delete(&owner, &format!("forms/{form_id}/members/{member_id}"))
        .await;
    assert_eq!(removed.status(), 200);
    let second = suite.link(&owner, form_id, "viewer").await;

    let mut sweep = suite.db.begin().await.unwrap();
    sqlx::query("SELECT id FROM users WHERE id = $1 FOR UPDATE")
        .bind(guest.id)
        .execute(&mut *sweep)
        .await
        .unwrap();
    let sweep_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *sweep)
        .await
        .unwrap();
    let delete = async {
        // Only once the accept is waiting on the row this holds.
        for _ in 0..200 {
            let waiting: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM pg_stat_activity
                                WHERE $1 = ANY(pg_blocking_pids(pid)))",
            )
            .bind(sweep_pid)
            .fetch_one(&suite.db)
            .await
            .unwrap();
            if waiting {
                sqlx::query("DELETE FROM users WHERE id = $1")
                    .bind(guest.id)
                    .execute(&mut *sweep)
                    .await
                    .expect("the account's removal must not deadlock");
                sweep.commit().await.unwrap();
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("the accept never reached the users row");
    };
    let (accepted, ()) = tokio::join!(suite.accept(&guest, form_id, &second.token), delete);
    assert_refused(accepted, 401, "unauthorized").await;
    assert_eq!(suite.invitation_status(second.id).await.0, "pending");
}

#[tokio::test]
async fn deleting_an_account_while_it_accepts_leaves_no_member_behind() {
    let suite = suite().await;
    let owner = suite.private().await;
    let form_id = suite.form(&owner).await;
    for _ in 0..5 {
        let guest = suite.private().await;
        let first = suite.link(&owner, form_id, "viewer").await;
        suite.accept(&guest, form_id, &first.token).await;
        let (member_id, _) = suite.membership(form_id, guest.id).await.unwrap();
        suite
            .delete(&owner, &format!("forms/{form_id}/members/{member_id}"))
            .await;
        let second = suite.link(&owner, form_id, "viewer").await;
        let receipt = common::code_reauthentication_receipt(
            &suite.base,
            &guest.client,
            guest.code.as_deref().unwrap(),
        )
        .await;
        let delete = guest
            .client
            .delete(format!("{}/api/v1/account", suite.base))
            .json(&json!({ "reauthentication_receipt": receipt }))
            .send();
        let (accepted, deleted) =
            tokio::join!(suite.accept(&guest, form_id, &second.token), delete);
        assert!([200, 401].contains(&accepted.status().as_u16()));
        assert_eq!(deleted.unwrap().status(), 200);
        assert!(suite.membership(form_id, guest.id).await.is_none());
    }
}
