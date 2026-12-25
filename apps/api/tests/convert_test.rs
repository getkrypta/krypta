//! Turning an email account into a private one: what stays, what goes, and
//! what is refused.

mod common;

use common::{TEST_PASSWORD, TestAccount, code_verifier, new_account_code};
use redis::AsyncCommands;
use reqwest::{Client, Response};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::time::Duration;
use uuid::Uuid;

struct Person {
    client: Client,
    account: TestAccount,
}

impl Person {
    fn id(&self) -> Uuid {
        self.account.user_id
    }

    fn email(&self) -> &str {
        &self.account.email
    }
}

struct Suite {
    db: PgPool,
    base: String,
}

fn browser() -> Client {
    Client::builder().cookie_store(true).build().unwrap()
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
    async fn person(&self) -> Person {
        let client = browser();
        let email = format!("convert-{}@example.com", Uuid::new_v4());
        let account =
            common::register_test_account(&self.base, &client, &email, TEST_PASSWORD).await;
        Person { client, account }
    }

    async fn post(&self, client: &Client, path: &str, body: Value) -> Response {
        client
            .post(format!("{}/api/v1/{path}", self.base))
            .json(&body)
            .send()
            .await
            .unwrap()
    }

    async fn get(&self, client: &Client, path: &str) -> Response {
        client
            .get(format!("{}/api/v1/{path}", self.base))
            .send()
            .await
            .unwrap()
    }

    async fn run(&self, statement: &'static str, id: Uuid) {
        sqlx::query(statement)
            .bind(id)
            .execute(&self.db)
            .await
            .unwrap();
    }

    async fn form(&self, owner: &Person) -> Uuid {
        let created = self
            .post(
                &owner.client,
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

    /// Puts someone on a form as their acceptance and the owner's grant would.
    async fn add_member(&self, form_id: Uuid, person: &Person, state: &str) -> Uuid {
        let sealed = (state == "active").then_some("sealed");
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO form_members (
                 id, form_id, user_id, role, state, key_scheme, encrypted_form_data_key,
                 encrypted_form_private_key, approval_tag, key_pin, notify_on_response
             ) VALUES ($1, $2, $3, 'editor', $4,
                       CASE WHEN $5::text IS NOT NULL THEN 'account_sealed_box_v1' END,
                       $5 || '-data-key', $5 || '-private-key', 'approval', 'pin', TRUE)",
        )
        .bind(id)
        .bind(form_id)
        .bind(person.id())
        .bind(state)
        .bind(sealed)
        .execute(&self.db)
        .await
        .unwrap();
        id
    }

    async fn invite(&self, owner: &Person, form_id: Uuid, email: &str) {
        let body = json!({ "invited_email": email, "role": "viewer" });
        let path = format!("forms/{form_id}/invitations");
        let sent = self.post(&owner.client, &path, body).await;
        assert_eq!(sent.status(), 200);
    }

    async fn start(&self, client: &Client, body: Value) -> Response {
        self.post(client, "account/convert/start", body).await
    }

    /// Asks for a conversion and returns the mailed code.
    async fn start_as(&self, person: &Person) -> String {
        let receipt =
            common::reauthentication_receipt(&self.base, &person.client, TEST_PASSWORD).await;
        let (previous, _) = common::latest_delivery_for(person.email()).await;
        let body = json!({ "reauthentication_receipt": receipt });
        let started = data(self.start(&person.client, body).await).await;
        assert_eq!(started, json!({ "expires_in_seconds": 900 }));
        common::next_delivery_for(person.email(), &previous).await.1
    }

    async fn finish(&self, client: &Client, code: &str, account_code: &str) -> Response {
        let body = json!({
            "code": code,
            "code_verifier": code_verifier(account_code),
            "wrapped_account_key": common::opaque_wrapped_account_key(),
        });
        self.post(client, "account/convert/finish", body).await
    }

    async fn convert(&self, person: &Person) -> String {
        let code = self.start_as(person).await;
        let account_code = new_account_code();
        let converted = self.finish(&person.client, &code, &account_code).await;
        assert_eq!(converted.status(), 200);
        account_code
    }

    async fn sign_in_with_code(&self, client: &Client, account_code: &str) -> Response {
        let body = json!({ "code_verifier": code_verifier(account_code) });
        self.post(client, "auth/code/login", body).await
    }

    async fn sign_in_with_password(&self, client: &Client, account: &TestAccount) -> Response {
        let body = json!({ "email": account.email, "verifier": account.verifier });
        self.post(client, "auth/login", body).await
    }

    async fn is_private(&self, id: Uuid) -> bool {
        sqlx::query_scalar("SELECT code_hash IS NOT NULL FROM users WHERE id = $1")
            .bind(id)
            .fetch_one(&self.db)
            .await
            .unwrap()
    }

    /// The account's own rows, as one value to compare before and after.
    async fn snapshot(&self, id: Uuid) -> Value {
        sqlx::query_scalar(
            "SELECT jsonb_build_object(
                 'user', to_jsonb(users),
                 'wrappers', (SELECT jsonb_agg(to_jsonb(w) ORDER BY w.id)
                              FROM account_key_wrappers w WHERE w.user_id = users.id),
                 'codes', (SELECT jsonb_agg(to_jsonb(c) ORDER BY c.id)
                           FROM vault_recovery_codes c WHERE c.user_id = users.id),
                 'members', (SELECT jsonb_agg(to_jsonb(m) ORDER BY m.id)
                             FROM form_members m WHERE m.user_id = users.id),
                 'invitations', (SELECT count(*) FROM form_invitations i
                                 WHERE i.invited_email = users.email
                                    OR i.form_id IN (SELECT form_id FROM form_members
                                                     WHERE user_id = users.id))
             ) FROM users WHERE id = $1",
        )
        .bind(id)
        .fetch_one(&self.db)
        .await
        .unwrap()
    }

    /// Every column of every table that can hold text and holds `needle`.
    async fn columns_holding(&self, needle: &str) -> Vec<String> {
        let columns: Vec<(String, String)> = sqlx::query_as(
            "SELECT c.table_name::text, c.column_name::text
             FROM information_schema.columns c
             JOIN information_schema.tables t USING (table_schema, table_name)
             WHERE c.table_schema = 'public' AND t.table_type = 'BASE TABLE'
               AND (c.data_type IN ('text', 'character varying', 'character', 'json',
                                    'jsonb', 'bytea', 'ARRAY')
                    OR c.udt_name = 'citext')
             ORDER BY 1, 2",
        )
        .fetch_all(&self.db)
        .await
        .unwrap();
        assert!(columns.contains(&("users".to_string(), "email".to_string())));
        let mut holding = Vec::new();
        for (table, column) in columns {
            // The names come from the catalogue, and nothing else is inserted.
            // Bytes are read as text through their escaped form.
            let found: bool = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
                "SELECT EXISTS (
                     SELECT 1 FROM \"{table}\" AS row
                     WHERE position(lower($1) IN lower(
                         CASE WHEN pg_typeof(row.\"{column}\") = 'bytea'::regtype
                              THEN encode(row.\"{column}\"::text::bytea, 'escape')
                              ELSE row.\"{column}\"::text END)) > 0)"
            )))
            .bind(needle)
            .fetch_one(&self.db)
            .await
            .unwrap();
            if found {
                holding.push(format!("{table}.{column}"));
            }
        }
        holding
    }

    async fn waits_for(&self, blocker_pid: i32) {
        for _ in 0..200 {
            let waiting: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM pg_stat_activity
                                WHERE $1 = ANY(pg_blocking_pids(pid)))",
            )
            .bind(blocker_pid)
            .fetch_one(&self.db)
            .await
            .unwrap();
            if waiting {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("the conversion never reached the locked rows");
    }
}

async fn redis() -> redis::aio::ConnectionManager {
    let url =
        std::env::var("TEST_REDIS_URL").unwrap_or_else(|_| "redis://localhost:6379".to_string());
    let client = redis::Client::open(url).unwrap();
    client.get_connection_manager().await.unwrap()
}

/// Every Redis key that names `needle`, or whose value does.
async fn redis_holding(needle: &str) -> Vec<String> {
    let mut redis = redis().await;
    let keys: Vec<String> = redis.keys("*").await.unwrap();
    let mut holding = Vec::new();
    for key in keys {
        let kind: String = redis::cmd("TYPE")
            .arg(&key)
            .query_async(&mut redis)
            .await
            .unwrap();
        let values: Vec<String> = match kind.as_str() {
            "string" => redis
                .get::<_, Option<String>>(&key)
                .await
                .unwrap()
                .into_iter()
                .collect(),
            "set" => redis.smembers(&key).await.unwrap(),
            "none" => Vec::new(),
            other => panic!("{key} is a {other}, which this scan cannot read"),
        };
        if key.contains(needle) || values.iter().any(|value| value.contains(needle)) {
            holding.push(key);
        }
    }
    holding
}

async fn data(response: Response) -> Value {
    let status = response.status();
    let mut body = response.json::<Value>().await.unwrap();
    assert_eq!(status, 200, "{body}");
    body["data"].take()
}

async fn assert_refused(response: Response, status: u16, code: &str) {
    let answered = response.status().as_u16();
    let body = response.json::<Value>().await.unwrap();
    assert_eq!(
        (answered, body["error"]["code"].as_str().unwrap()),
        (status, code)
    );
}

fn cookie(response: &Response, name: &str) -> Option<String> {
    response
        .headers()
        .get_all(reqwest::header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .find(|value| value.starts_with(&format!("{name}=")))
        .map(str::to_string)
}

#[tokio::test]
async fn a_converted_account_keeps_its_forms_and_loses_its_address() {
    let suite = suite().await;
    let person = suite.person().await;
    let (id, email) = (person.id(), person.email().to_string());
    let other = suite.person().await;

    let sharing = json!({
        "expected_user_id": id,
        "sharing_public_key": base64_of(&[7; 1216]),
        "wrapped_sharing_private_key": base64_of(&[9; 72]),
        "sharing_key_version": 2,
    });
    let created = person
        .client
        .put(format!("{}/api/v1/account/sharing-key", suite.base))
        .json(&sharing)
        .send()
        .await
        .unwrap();
    assert_eq!(created.status(), 200);

    let own_form = suite.form(&person).await;
    suite
        .invite(
            &person,
            own_form,
            &format!("guest-{}@example.com", Uuid::new_v4()),
        )
        .await;
    let shared_form = suite.form(&other).await;
    suite.add_member(shared_form, &person, "active").await;
    // An invitation for this address in every state, on forms it never joined.
    let open_form = suite.form(&other).await;
    suite.invite(&other, open_form, &email).await;
    for status in ["accepted", "revoked", "expired", "delivery_failed"] {
        let form_id = suite.form(&other).await;
        sqlx::query(
            "INSERT INTO form_invitations (
                 id, form_id, invited_email, role, status, expires_at, accepted_at
             ) VALUES ($1, $2, upper($3), 'viewer', $4, now(),
                       CASE WHEN $4 = 'accepted' THEN now() END)",
        )
        .bind(Uuid::now_v7())
        .bind(form_id)
        .bind(&email)
        .bind(status)
        .execute(&suite.db)
        .await
        .unwrap();
    }
    // What the other person sent to somebody else is theirs to keep.
    let unrelated = format!("unrelated-{}@example.com", Uuid::new_v4());
    suite.invite(&other, shared_form, &unrelated).await;
    suite
        .run("UPDATE users SET language = 'ar' WHERE id = $1", id)
        .await;
    suite
        .run(
            "INSERT INTO passkey_credentials
                 (id, user_id, credential_id, credential, last_used_at)
             VALUES (gen_random_uuid(), $1, gen_random_uuid()::text, '{}', now())",
            id,
        )
        .await;
    suite
        .run(
            "INSERT INTO subscriptions (user_id, plan_id, stripe_customer_id, status)
             VALUES ($1, 'pro', 'cus_' || $1, 'canceled')",
            id,
        )
        .await;
    // A checkout still waiting for Stripe, which converting has to stop.
    suite
        .run(
            "INSERT INTO pending_checkouts (user_id, stripe_session_id)
             VALUES ($1, 'claim:waiting')",
            id,
        )
        .await;
    let token = common::latest_invitation_token_for(&email).await;
    let body = json!({ "token": token });
    data(
        suite
            .post(&person.client, "invitations/continue", body)
            .await,
    )
    .await;
    let recovery = common::recover_start(&suite.base, &email).await;
    assert_eq!(recovery.0, 200);

    assert_eq!(
        suite.columns_holding(&email).await,
        ["form_invitations.invited_email", "users.email"],
        "the scan must be able to find the address"
    );
    let paths = [
        "forms".to_string(),
        format!("forms/{own_form}"),
        format!("forms/{shared_form}"),
        "account/sharing-key".to_string(),
    ];
    let mut before = Vec::new();
    for path in &paths {
        before.push(data(suite.get(&person.client, path).await).await);
    }

    let account_code = suite.convert(&person).await;

    assert_eq!(suite.columns_holding(&email).await, [""; 0]);
    // Only the receipt of the signup this test has just made, which opens
    // nothing and is gone 15 minutes after signing up.
    let mut redis = redis().await;
    for key in redis_holding(&email).await {
        assert!(
            key.starts_with("pending_signup:"),
            "{key} holds the address"
        );
        let left: i64 = redis.ttl(&key).await.unwrap();
        assert!((0..=900).contains(&left));
    }
    assert_eq!(suite.columns_holding(&unrelated).await.len(), 1);

    // Forms, sealed grants and the sharing key come back as they were, on the
    // session the conversion handed out and on a new sign-in with the code.
    let fresh = browser();
    let signed_in = data(suite.sign_in_with_code(&fresh, &account_code).await).await;
    assert_eq!(signed_in["user_id"], json!(id));
    for client in [&person.client, &fresh] {
        for (path, before) in paths.iter().zip(&before) {
            let after = data(suite.get(client, path).await).await;
            assert_eq!(opens_with(&after), opens_with(before), "{path} changed");
        }
        let me = data(suite.get(client, "auth/me").await).await;
        assert!(me["email"].is_null());
    }

    let row: (bool, String, bool, bool, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT email_verified_at IS NULL AND password_hash IS NULL, language,
                created_at = date_trunc('day', created_at, 'UTC'),
                sharing_key_created_at = date_trunc('day', sharing_key_created_at, 'UTC'),
                (SELECT count(*) FROM subscriptions WHERE user_id = users.id)
                    + (SELECT count(*) FROM pending_checkouts WHERE user_id = users.id),
                (SELECT count(*) FROM vault_recovery_codes WHERE user_id = users.id),
                (SELECT count(*) FROM form_invitations WHERE form_id = $2),
                (SELECT count(*) FROM form_members WHERE user_id = users.id
                 AND (approval_tag IS NOT NULL OR notify_on_response))
         FROM users WHERE id = $1",
    )
    .bind(id)
    .bind(own_form)
    .fetch_one(&suite.db)
    .await
    .unwrap();
    assert_eq!(row, (true, "en".to_string(), true, true, 0, 0, 0, 0));
    let wrappers: Vec<(String, bool)> = sqlx::query_as(
        "SELECT method, created_at = date_trunc('day', created_at, 'UTC')
         FROM account_key_wrappers WHERE user_id = $1",
    )
    .bind(id)
    .fetch_all(&suite.db)
    .await
    .unwrap();
    assert_eq!(wrappers, [("account_code".to_string(), true)]);
    let passkey_used: Option<bool> = sqlx::query_scalar(
        "SELECT last_used_at IS NOT NULL FROM passkey_credentials WHERE user_id = $1",
    )
    .bind(id)
    .fetch_one(&suite.db)
    .await
    .unwrap();
    assert_eq!(passkey_used, Some(false));
}

/// What a client needs to open the content. Names and dates may change.
fn opens_with(value: &Value) -> Value {
    match value {
        Value::Object(fields) => fields
            .iter()
            .filter(|(name, _)| {
                name.contains("key") || name.contains("ciphertext") || *name == "id"
            })
            .filter(|(name, _)| !name.ends_with("_at"))
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect::<serde_json::Map<_, _>>()
            .into(),
        Value::Array(items) => items.iter().map(opens_with).collect(),
        other => other.clone(),
    }
}

fn base64_of(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

#[tokio::test]
async fn every_old_way_in_is_closed() {
    let suite = suite().await;
    let person = suite.person().await;
    let account = &person.account;
    let phone = browser();
    let signed_in = suite.sign_in_with_password(&phone, account).await;
    let marker = cookie(&signed_in, "__Host-known-device").unwrap();
    let marker = marker["__Host-known-device=".len()..]
        .split(';')
        .next()
        .unwrap()
        .to_string();
    assert!(common::known_device_stored(&marker).await);
    let recovery_session = common::recovery_session_for(&suite.base, account, None).await;
    let (_, pending_recovery) = common::recover_start(&suite.base, person.email()).await;
    let recovery_code = common::latest_code_for(person.email()).await;

    let code = suite.start_as(&person).await;
    let account_code = new_account_code();
    let converted = suite.finish(&person.client, &code, &account_code).await;
    assert_eq!(converted.status(), 200);
    let cleared = cookie(&converted, "__Host-known-device").unwrap();
    assert!(cleared.starts_with("__Host-known-device=;") && cleared.contains("Max-Age=0"));

    assert_eq!(suite.get(&person.client, "auth/me").await.status(), 200);
    assert_refused(suite.get(&phone, "auth/me").await, 401, "unauthorized").await;
    assert!(!common::known_device_stored(&marker).await);
    let password = suite.sign_in_with_password(&browser(), account).await;
    assert_refused(password, 401, "unauthorized").await;
    let verified = common::recover_verify(
        &suite.base,
        &browser(),
        &pending_recovery,
        &recovery_code,
        &account.recovery_verifier,
        None,
    )
    .await;
    assert_refused(verified, 401, "unauthorized").await;
    let completed = Client::new()
        .post(format!("{}/api/v1/auth/recover/complete", suite.base))
        .header("cookie", format!("__Host-session={recovery_session}"))
        .json(&json!({
            "new_password_verifier": account.verifier,
            "wrapped_account_key_password": common::opaque_wrapped_account_key(),
            "wrapped_account_key_recovery": common::opaque_wrapped_account_key(),
            "new_recovery_verifier": account.recovery_verifier,
        }))
        .send()
        .await
        .unwrap();
    assert_refused(completed, 401, "unauthorized").await;
    assert!(suite.is_private(person.id()).await);
}

/// The receipt of a signup can be used again for a while, and it holds both the
/// address and the password's verifier.
#[tokio::test]
async fn a_signup_receipt_does_not_bring_the_password_back() {
    let suite = suite().await;
    let client = browser();
    let email = format!("convert-{}@example.com", Uuid::new_v4());
    let body = json!({
        "email": email,
        "verifier": common::auth_verifier(&email, TEST_PASSWORD),
    });
    let registered = data(suite.post(&client, "auth/register", body).await).await;
    let receipt = json!({
        "pending_token": registered["pending_token"],
        "code": common::latest_code_for(&email).await,
        "wrapped_account_key_password": common::opaque_wrapped_account_key(),
        "wrapped_account_key_recovery": common::opaque_wrapped_account_key(),
        "recovery_verifier": base64_of(&[5; 32]),
    });
    let first = suite
        .post(&client, "auth/verify-email", receipt.clone())
        .await;
    let user_id: Uuid = data(first).await["user_id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();

    let proof = common::reauthentication_receipt(&suite.base, &client, TEST_PASSWORD).await;
    let (previous, _) = common::latest_delivery_for(&email).await;
    let body = json!({ "reauthentication_receipt": proof });
    data(suite.start(&client, body).await).await;
    let (_, code) = common::next_delivery_for(&email, &previous).await;
    data(suite.finish(&client, &code, &new_account_code()).await).await;

    let again = suite.post(&browser(), "auth/verify-email", receipt).await;
    assert_refused(again, 401, "unauthorized").await;
    assert_eq!(suite.columns_holding(&email).await, [""; 0]);
    let methods: Vec<String> =
        sqlx::query_scalar("SELECT method FROM account_key_wrappers WHERE user_id = $1")
            .bind(user_id)
            .fetch_all(&suite.db)
            .await
            .unwrap();
    assert_eq!(methods, ["account_code"]);
}

#[tokio::test]
async fn the_address_can_sign_up_again_as_someone_else() {
    let suite = suite().await;
    let person = suite.person().await;
    let form_id = suite.form(&person).await;
    let account_code = suite.convert(&person).await;

    let client = browser();
    let again =
        common::register_test_account(&suite.base, &client, person.email(), TEST_PASSWORD).await;
    assert_ne!(again.user_id, person.id());
    let theirs = suite.get(&client, &format!("forms/{form_id}")).await;
    assert_refused(theirs, 404, "not_found").await;
    assert_eq!(
        data(suite.sign_in_with_code(&browser(), &account_code).await).await["user_id"],
        json!(person.id())
    );
}

#[tokio::test]
async fn a_wrong_or_missing_code_changes_nothing() {
    let suite = suite().await;
    let person = suite.person().await;
    let form_id = suite.form(&person).await;
    suite.invite(&person, form_id, "someone@example.com").await;
    let before = suite.snapshot(person.id()).await;
    let account_code = new_account_code();

    // Nobody asked yet.
    let unasked = suite.finish(&person.client, "123456", &account_code).await;
    assert_refused(unasked, 400, "email_code_rejected").await;

    let code = suite.start_as(&person).await;
    let wrong = if code == "000000" { "000001" } else { "000000" };
    let missing = json!({
        "code_verifier": code_verifier(&account_code),
        "wrapped_account_key": common::opaque_wrapped_account_key(),
    });
    let missing = suite
        .post(&person.client, "account/convert/finish", missing)
        .await;
    assert_refused(missing, 400, "bad_request").await;

    // The right code, from another of this account's sessions.
    let phone = browser();
    suite.sign_in_with_password(&phone, &person.account).await;
    let elsewhere = suite.finish(&phone, &code, &account_code).await;
    assert_refused(elsewhere, 400, "email_code_rejected").await;

    // Five wrong ones end it, so the right one is then refused too.
    for _ in 0..5 {
        let refused = suite.finish(&person.client, wrong, &account_code).await;
        assert_refused(refused, 400, "email_code_rejected").await;
    }
    let spent = suite.finish(&person.client, &code, &account_code).await;
    assert_refused(spent, 400, "email_code_rejected").await;
    assert_eq!(suite.snapshot(person.id()).await, before);
}

#[tokio::test]
async fn starting_wants_a_fresh_proof_and_a_second_factor_when_one_is_on() {
    let suite = suite().await;
    let person = suite.person().await;
    let mails = common::delivery_count_for(person.email()).await;
    let bad = json!({ "reauthentication_receipt": "not-a-receipt" });
    assert_refused(suite.start(&person.client, bad).await, 401, "unauthorized").await;
    assert_eq!(common::delivery_count_for(person.email()).await, mails);

    // This session was signed in before two-factor was turned on.
    let totp = common::enrol_totp(&suite.base, &person.client).await;
    let receipt =
        common::reauthentication_receipt(&suite.base, &person.client, TEST_PASSWORD).await;
    let without = json!({ "reauthentication_receipt": receipt });
    assert_refused(
        suite.start(&person.client, without).await,
        403,
        "second_factor_required",
    )
    .await;
    // That refusal spent nothing, so the receipt works for the next question.
    let wrong = json!({ "reauthentication_receipt": receipt, "totp_code": "000000" });
    assert_refused(
        suite.start(&person.client, wrong).await,
        401,
        "unauthorized",
    )
    .await;

    // A password sign-in left at the second step when the account converts.
    let phone = browser();
    let halfway = data(suite.sign_in_with_password(&phone, &person.account).await).await;
    assert_eq!(halfway["totp_required"], json!(true));

    let receipt =
        common::reauthentication_receipt(&suite.base, &person.client, TEST_PASSWORD).await;
    let (previous, _) = common::latest_delivery_for(person.email()).await;
    let with = json!({
        "reauthentication_receipt": receipt,
        "totp_code": common::code_from_next_step(&totp).await,
    });
    data(suite.start(&person.client, with).await).await;
    let (_, code) = common::next_delivery_for(person.email(), &previous).await;
    let account_code = new_account_code();
    data(suite.finish(&person.client, &code, &account_code).await).await;

    for key in redis_holding(person.email()).await {
        assert!(
            key.starts_with("pending_signup:"),
            "{key} holds the address"
        );
    }
    let body = json!({
        "pending_token": halfway["pending_token"],
        "code": common::code_from_next_step(&totp).await,
    });
    let finished = suite.post(&phone, "auth/2fa/verify", body).await;
    assert_refused(finished, 401, "unauthorized").await;

    // Two-factor is still on, and still asked for.
    let client = browser();
    let login = data(suite.sign_in_with_code(&client, &account_code).await).await;
    assert_eq!(login["totp_required"], json!(true));
    let verified = suite
        .post(
            &client,
            "auth/2fa/verify",
            json!({
                "pending_token": login["pending_token"],
                "code": common::code_from_next_step(&totp).await,
            }),
        )
        .await;
    assert_eq!(verified.status(), 200);
    assert_eq!(suite.get(&client, "auth/me").await.status(), 200);
}

#[tokio::test]
async fn admins_waiting_members_and_private_accounts_are_refused() {
    let suite = suite().await;
    let person = suite.person().await;
    let other = suite.person().await;
    let form_id = suite.form(&other).await;

    // Each is refused when asking, and again when it became true after that.
    let code = suite.start_as(&person).await;
    let member = suite.add_member(form_id, &person, "awaiting_keys").await;
    let account_code = new_account_code();
    let refused = suite.finish(&person.client, &code, &account_code).await;
    assert_refused(refused, 409, "membership_awaiting_keys").await;
    let nothing = json!({ "reauthentication_receipt": "unread" });
    let refused = suite.start(&person.client, nothing.clone()).await;
    assert_refused(refused, 409, "membership_awaiting_keys").await;
    suite
        .run("DELETE FROM form_members WHERE id = $1", member)
        .await;

    suite
        .run(
            "UPDATE users SET instance_admin = TRUE WHERE id = $1",
            person.id(),
        )
        .await;
    let finish = suite.finish(&person.client, &code, &account_code).await;
    let start = suite.start(&person.client, nothing.clone()).await;
    // Before any assertion: a leftover admin breaks the admin suite.
    suite
        .run(
            "UPDATE users SET instance_admin = FALSE WHERE id = $1",
            person.id(),
        )
        .await;
    assert_refused(finish, 409, "admin_account").await;
    assert_refused(start, 409, "admin_account").await;

    sqlx::query("UPDATE instance_settings SET code_accounts_enabled = FALSE")
        .execute(&suite.db)
        .await
        .unwrap();
    let finish = suite.finish(&person.client, &code, &account_code).await;
    let start = suite.start(&person.client, nothing.clone()).await;
    sqlx::query("UPDATE instance_settings SET code_accounts_enabled = TRUE")
        .execute(&suite.db)
        .await
        .unwrap();
    assert_refused(finish, 403, "code_accounts_disabled").await;
    assert_refused(start, 403, "code_accounts_disabled").await;

    // None of those refusals spent the mailed code.
    data(suite.finish(&person.client, &code, &account_code).await).await;
    let refused = suite.start(&person.client, nothing).await;
    assert_refused(refused, 400, "wrong_account_type").await;
}

#[tokio::test]
async fn a_live_subscription_stays() {
    let suite = suite().await;
    let person = suite.person().await;
    suite
        .run(
            "INSERT INTO subscriptions (user_id, plan_id, stripe_customer_id, status)
             VALUES ($1, 'pro', 'cus_' || $1, 'active')",
            person.id(),
        )
        .await;
    suite.convert(&person).await;
    let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM subscriptions WHERE user_id = $1")
        .bind(person.id())
        .fetch_one(&suite.db)
        .await
        .unwrap();
    assert_eq!(kept, 1);
}

/// The first admin's claim outlives their being one, and a row that points at
/// the account would stop it from ever being deleted.
#[tokio::test]
async fn a_bootstrap_claim_moves_to_another_admin_or_stops_the_conversion() {
    let suite = suite().await;
    let person = suite.person().await;
    let admin = suite.person().await;
    let earlier: (Option<Uuid>, Option<time::OffsetDateTime>) =
        sqlx::query_as("SELECT claimed_user_id, claimed_at FROM instance_bootstrap")
            .fetch_one(&suite.db)
            .await
            .unwrap();
    let code = suite.start_as(&person).await;
    suite
        .run(
            "UPDATE instance_bootstrap SET claimed_user_id = $1, claimed_at = now()",
            person.id(),
        )
        .await;
    let account_code = new_account_code();
    let alone = suite.finish(&person.client, &code, &account_code).await;
    let private = suite.is_private(person.id()).await;
    suite
        .run(
            "UPDATE users SET instance_admin = TRUE WHERE id = $1",
            admin.id(),
        )
        .await;
    let converted = suite.finish(&person.client, &code, &account_code).await;
    let holder: Option<Uuid> = sqlx::query_scalar("SELECT claimed_user_id FROM instance_bootstrap")
        .fetch_one(&suite.db)
        .await
        .unwrap();
    sqlx::query("UPDATE instance_bootstrap SET claimed_user_id = $1, claimed_at = $2")
        .bind(earlier.0)
        .bind(earlier.1)
        .execute(&suite.db)
        .await
        .unwrap();
    suite
        .run(
            "UPDATE users SET instance_admin = FALSE WHERE id = $1",
            admin.id(),
        )
        .await;

    assert_refused(alone, 409, "admin_account").await;
    assert!(!private);
    assert_eq!(converted.status(), 200);
    assert_eq!(holder, Some(admin.id()));
}

/// With no admin left to take it, the claim is released whole: half of it
/// would break the table's own rule and stop the deletion.
#[tokio::test]
async fn the_last_holder_of_the_bootstrap_claim_can_be_deleted() {
    let suite = suite().await;
    let person = suite.person().await;
    let earlier: (Option<Uuid>, Option<time::OffsetDateTime>) =
        sqlx::query_as("SELECT claimed_user_id, claimed_at FROM instance_bootstrap")
            .fetch_one(&suite.db)
            .await
            .unwrap();
    let receipt =
        common::reauthentication_receipt(&suite.base, &person.client, TEST_PASSWORD).await;
    suite
        .run(
            "UPDATE instance_bootstrap SET claimed_user_id = $1, claimed_at = now()",
            person.id(),
        )
        .await;
    let deleted = person
        .client
        .delete(format!("{}/api/v1/account", suite.base))
        .json(&json!({ "reauthentication_receipt": receipt }))
        .send()
        .await
        .unwrap();
    let claim: (Option<Uuid>, bool) =
        sqlx::query_as("SELECT claimed_user_id, claimed_at IS NULL FROM instance_bootstrap")
            .fetch_one(&suite.db)
            .await
            .unwrap();
    sqlx::query("UPDATE instance_bootstrap SET claimed_user_id = $1, claimed_at = $2")
        .bind(earlier.0)
        .bind(earlier.1)
        .execute(&suite.db)
        .await
        .unwrap();
    assert_eq!(deleted.status(), 200);
    assert_eq!(claim, (None, true));
}

#[tokio::test]
async fn two_conversions_at_once_make_one() {
    let suite = suite().await;
    for _ in 0..3 {
        let person = suite.person().await;
        suite.form(&person).await;
        let code = suite.start_as(&person).await;
        // Clients of their own, so the winner's cookie does not reach the
        // loser's request.
        let codes = [new_account_code(), new_account_code()];
        let (first, second) = tokio::join!(
            suite.finish(&person.client, &code, &codes[0]),
            suite.finish(&person.client, &code, &codes[1]),
        );
        let answers = [first.status().as_u16(), second.status().as_u16()];
        let won = answers.iter().position(|status| *status == 200).unwrap();
        assert!([400, 401].contains(&answers[1 - won]), "{answers:?}");
        let winner = suite.sign_in_with_code(&browser(), &codes[won]).await;
        assert_eq!(winner.status(), 200);
        let loser = suite.sign_in_with_code(&browser(), &codes[1 - won]).await;
        assert_refused(loser, 401, "unauthorized").await;
        let wrappers: i64 =
            sqlx::query_scalar("SELECT count(*) FROM account_key_wrappers WHERE user_id = $1")
                .bind(person.id())
                .fetch_one(&suite.db)
                .await
                .unwrap();
        assert_eq!(wrappers, 1);
    }
}

#[tokio::test]
async fn a_transfer_racing_a_conversion_leaves_no_address_on_the_form() {
    let suite = suite().await;
    for _ in 0..5 {
        let owner = suite.person().await;
        let successor = suite.person().await;
        let form_id = suite.form(&owner).await;
        let member_id = suite.add_member(form_id, &successor, "active").await;
        let invited = format!("invited-{}@example.com", Uuid::new_v4());
        suite.invite(&owner, form_id, &invited).await;
        let code = suite.start_as(&successor).await;

        let account_code = new_account_code();
        let path = format!("forms/{form_id}/transfer-ownership");
        let (converted, transferred) = tokio::join!(
            suite.finish(&successor.client, &code, &account_code),
            suite.post(&owner.client, &path, json!({ "member_id": member_id })),
        );
        assert_eq!(converted.status(), 200);
        assert_eq!(transferred.status(), 200);
        assert_eq!(suite.columns_holding(&invited).await, [""; 0]);
        assert_eq!(suite.columns_holding(successor.email()).await, [""; 0]);
    }
}

#[tokio::test]
async fn an_acceptance_racing_a_conversion_is_whole_or_refused() {
    let suite = suite().await;
    for turn in 0..6 {
        let owner = suite.person().await;
        let guest = suite.person().await;
        let form_id = suite.form(&owner).await;
        suite.invite(&owner, form_id, guest.email()).await;
        let token = common::latest_invitation_token_for(guest.email()).await;
        let body = json!({ "token": token });
        let continued = suite
            .post(&guest.client, "invitations/continue", body)
            .await;
        assert_eq!(continued.status(), 200);
        let code = suite.start_as(&guest).await;

        let account_code = new_account_code();
        let pin = json!({ "key_pin": base64_of(&[21; 32]) });
        // Once in each order, then close enough together to collide.
        let (convert_after, accept_after) = match turn {
            0 => (0, 1500),
            1 => (1500, 0),
            _ => (0, (turn - 2) * 8),
        };
        let (converted, accepted) = tokio::join!(
            async {
                tokio::time::sleep(Duration::from_millis(convert_after)).await;
                suite.finish(&guest.client, &code, &account_code).await
            },
            async {
                tokio::time::sleep(Duration::from_millis(accept_after)).await;
                suite
                    .post(&guest.client, "invitations/current/accept", pin)
                    .await
            },
        );
        match turn {
            0 => assert_ne!(accepted.status(), 200),
            1 => assert_eq!(accepted.status(), 200),
            _ => {}
        }
        // Accepting leaves a member waiting for keys, which the conversion
        // refuses, so exactly one of the two happens.
        if accepted.status() == 200 {
            assert_refused(converted, 409, "membership_awaiting_keys").await;
            assert!(!suite.is_private(guest.id()).await);
        } else {
            assert!([401, 404].contains(&accepted.status().as_u16()));
            assert_eq!(converted.status(), 200);
            assert_eq!(suite.columns_holding(guest.email()).await, [""; 0]);
        }
    }
}

/// An invitation can be written while the conversion waits for the account's
/// row, on a form it had no reason to lock.
#[tokio::test]
async fn an_invitation_sent_while_converting_is_removed_too() {
    let suite = suite().await;
    let owner = suite.person().await;
    let guest = suite.person().await;
    let form_id = suite.form(&owner).await;
    let code = suite.start_as(&guest).await;

    let mut sending = suite.db.begin().await.unwrap();
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *sending)
        .await
        .unwrap();
    for (statement, id) in [
        ("SELECT id FROM forms WHERE id = $1 FOR UPDATE", form_id),
        ("SELECT id FROM users WHERE id = $1 FOR SHARE", guest.id()),
    ] {
        sqlx::query(statement)
            .bind(id)
            .execute(&mut *sending)
            .await
            .unwrap();
    }
    let send = async {
        suite.waits_for(pid).await;
        sqlx::query(
            "INSERT INTO form_invitations (
                 id, form_id, invited_email, role, status, token_hash, expires_at
             ) VALUES ($1, $2, $3, 'viewer', 'pending', $1::text, now() + interval '7 days')",
        )
        .bind(Uuid::now_v7())
        .bind(form_id)
        .bind(guest.email())
        .execute(&mut *sending)
        .await
        .unwrap();
        sending.commit().await.unwrap();
    };
    let account_code = new_account_code();
    let (converted, ()) = tokio::join!(suite.finish(&guest.client, &code, &account_code), send);
    assert_eq!(converted.status(), 200);
    assert_eq!(suite.columns_holding(guest.email()).await, [""; 0]);
}
