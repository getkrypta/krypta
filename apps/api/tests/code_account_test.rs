//! Private accounts: signing up and in with an account code and no email.

mod common;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use common::{CodeAccount, code_verifier, new_account_code, opaque_wrapped_account_key};
use redis::AsyncCommands;
use reqwest::{Client, Response, StatusCode};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::{
    net::TcpListener,
    process::{Child, Command, Stdio},
    sync::OnceLock,
    time::Duration,
};
use tokio::sync::{Mutex, MutexGuard};
use totp_rs::Totp;
use uuid::Uuid;

/// The settings row, the signup counters and the passkey limit are shared by
/// every test here, so they take turns, each from the same starting point.
struct Suite {
    db: PgPool,
    base: String,
    _turn: MutexGuard<'static, ()>,
}

async fn suite() -> Suite {
    static TURN: OnceLock<Mutex<()>> = OnceLock::new();
    let turn = TURN.get_or_init(|| Mutex::new(())).lock().await;
    dotenvy::dotenv().ok();
    let db = PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    let suite = Suite {
        db,
        base: common::base_url(),
        _turn: turn,
    };
    suite.settings(true, 1, 500).await;
    clear_limits().await;
    suite
}

impl Suite {
    async fn settings(&self, code_accounts: bool, difficulty: i32, registrations: i32) {
        sqlx::query(
            "UPDATE instance_settings
             SET registration_enabled = TRUE, code_accounts_enabled = $1,
                 pow_difficulty = $2, register_rate_limit_per_hour = $3",
        )
        .bind(code_accounts)
        .bind(difficulty)
        .bind(registrations)
        .execute(&self.db)
        .await
        .unwrap();
    }

    async fn sign_up(&self) -> (Client, CodeAccount) {
        let client = client();
        let account = common::register_code_account(&self.base, &client).await;
        (client, account)
    }

    async fn sign_up_with_email(&self) -> (Client, String) {
        let client = client();
        let email = format!("code-suite-{}@example.com", Uuid::now_v7());
        common::register_test_account(&self.base, &client, &email, common::TEST_PASSWORD).await;
        (client, email)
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

    async fn sign_in(&self, client: &Client, code: &str) -> Response {
        let body = json!({ "code_verifier": code_verifier(code) });
        self.post(client, "auth/code/login", body).await
    }

    async fn register(&self, challenge: &str, answer: Value, code: &str) -> Response {
        self.post(
            &client(),
            "auth/code/register",
            json!({
                "challenge": challenge,
                "answer": answer,
                "code_verifier": code_verifier(code),
                "wrapped_account_key": opaque_wrapped_account_key(),
            }),
        )
        .await
    }

    async fn accounts_with(&self, code: &str) -> i64 {
        let verifier = URL_SAFE_NO_PAD.decode(code_verifier(code)).unwrap();
        sqlx::query_scalar("SELECT count(*) FROM users WHERE code_hash = $1")
            .bind(Sha256::digest(verifier).to_vec())
            .fetch_one(&self.db)
            .await
            .unwrap()
    }

    async fn receipt(&self, client: &Client, code: &str) -> String {
        common::code_reauthentication_receipt(&self.base, client, code).await
    }

    async fn enrol_totp(&self, client: &Client, code: &str) -> Totp {
        let setup = data(self.post(client, "auth/2fa/setup", json!({})).await).await;
        let totp = Totp::from_url(setup["provisioning_uri"].as_str().unwrap()).unwrap();
        let receipt = self.receipt(client, code).await;
        let enabled = self
            .post(
                client,
                "auth/2fa/enable",
                json!({ "code": common::code_now(&totp), "reauthentication_receipt": receipt }),
            )
            .await;
        assert_eq!(enabled.status(), 200);
        totp
    }

    /// Runs the whole enrolment ceremony. Returns the new passkey.
    async fn enrol_passkey(&self, client: &Client, user_id: Uuid, receipt: &str) -> Passkey {
        clear_limits().await;
        let start = data(
            self.post(
                client,
                "auth/passkeys/register/start",
                json!({ "reauthentication_receipt": receipt }),
            )
            .await,
        )
        .await;
        let passkey = Passkey::new(user_id);
        let finish = self
            .post(
                client,
                "auth/passkeys/register/finish",
                json!({
                    "ceremony_token": start["ceremony_token"],
                    "credential": passkey.create(&start["options"]),
                    "wrapped_account_key": passkey.wrapped_account_key,
                }),
            )
            .await;
        assert_eq!(finish.status(), 200, "passkey enrolment was refused");
        passkey
    }

    async fn create_form(&self, client: &Client) -> Response {
        self.post(
            client,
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
        .await
    }

    async fn delete_account(&self, client: &Client, receipt: &str) -> Response {
        client
            .delete(format!("{}/api/v1/account", self.base))
            .json(&json!({ "reauthentication_receipt": receipt }))
            .send()
            .await
            .unwrap()
    }

    async fn account_exists(&self, id: Uuid) -> bool {
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE id = $1)")
            .bind(id)
            .fetch_one(&self.db)
            .await
            .unwrap()
    }

    async fn add_editor(&self, form_id: Uuid, user_id: Uuid) {
        sqlx::query(
            "INSERT INTO form_members (
                 id, form_id, user_id, role, state, key_scheme,
                 encrypted_form_data_key, encrypted_form_private_key
             ) VALUES ($1, $2, $3, 'editor', 'active', 'account_sealed_box_v1', 'k', 'k')",
        )
        .bind(Uuid::now_v7())
        .bind(form_id)
        .bind(user_id)
        .execute(&self.db)
        .await
        .unwrap();
    }
}

fn client() -> Client {
    Client::builder().cookie_store(true).build().unwrap()
}

async fn redis() -> redis::aio::ConnectionManager {
    let url =
        std::env::var("TEST_REDIS_URL").unwrap_or_else(|_| "redis://localhost:6379".to_string());
    redis::Client::open(url)
        .unwrap()
        .get_connection_manager()
        .await
        .unwrap()
}

async fn clear_limits() {
    let mut redis = redis().await;
    let keys: Vec<String> = redis.keys("ratelimit:*").await.unwrap();
    if !keys.is_empty() {
        let _: () = redis.del(keys).await.unwrap();
    }
}

async fn data(response: Response) -> Value {
    assert_eq!(response.status(), 200);
    response.json::<Value>().await.unwrap()["data"].take()
}

async fn assert_refused(response: Response, status: u16, code: &str) {
    assert_eq!(response.status(), status);
    let body: Value = response.json().await.unwrap();
    assert_eq!(body["error"]["code"], code);
}

fn id_of(value: &Value) -> Uuid {
    value.as_str().unwrap().parse().unwrap()
}

/// A second API on the same stores, killed on drop.
struct ChildApi {
    child: Child,
    base: String,
}

impl Drop for ChildApi {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

async fn start_api(env: &[(&str, &str)]) -> ChildApi {
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let child = Command::new(env!("CARGO_BIN_EXE_api"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env("PORT", port.to_string())
        .envs(env.iter().copied())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let api = ChildApi {
        child,
        base: format!("http://127.0.0.1:{port}"),
    };
    for _ in 0..100 {
        if let Ok(response) = Client::new()
            .get(format!("{}/health", api.base))
            .send()
            .await
            && response.status().is_success()
        {
            return api;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("the second api did not become healthy");
}

/// The suite pointed at an API that bills, which the shared one may not. No
/// test here makes it call Stripe.
async fn with_billing(suite: Suite) -> (ChildApi, Suite) {
    let api = start_api(&[
        ("STRIPE_SECRET_KEY", "sk_test_code_suite"),
        ("STRIPE_WEBHOOK_SECRET", "whsec_code_suite"),
        ("STRIPE_PORTAL_RETURN_URL", "http://localhost:3000/settings"),
        ("STRIPE_PRICE_MONTHLY", "price_code_suite_monthly"),
        ("STRIPE_PRICE_YEARLY", "price_code_suite_yearly"),
    ])
    .await;
    let base = api.base.clone();
    (api, Suite { base, ..suite })
}

/// A software authenticator holding one passkey. Every one signs with the same
/// key: the server tells them apart by credential id.
struct Passkey {
    credential_id: [u8; 16],
    user_id: Uuid,
    wrapped_account_key: String,
}

/// A P-256 key made for these tests, as PKCS#8.
const PASSKEY_PRIVATE_KEY: &str = "MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQgVp9rX6B/MdH1bS9JtnrM1+1ibyNzjpMCH5nousRDGyyhRANCAARFCBjZbMnSV3Tl/+v4ghZvNuXFcHX2X+KXOK6KKoEHrGj+7ufmLrBB+K2r9dlmK/uD0PBhYJXF5D23heXMqcbU";

impl Passkey {
    fn new(user_id: Uuid) -> Self {
        Self {
            credential_id: Uuid::new_v4().into_bytes(),
            user_id,
            wrapped_account_key: opaque_wrapped_account_key(),
        }
    }

    fn private_key() -> Vec<u8> {
        base64::engine::general_purpose::STANDARD
            .decode(PASSKEY_PRIVATE_KEY)
            .unwrap()
    }

    fn client_data(kind: &str, options: &Value) -> Vec<u8> {
        json!({
            "type": kind,
            "challenge": options["publicKey"]["challenge"],
            "origin": std::env::var("WEBAUTHN_ORIGIN").unwrap(),
            "crossOrigin": false,
        })
        .to_string()
        .into_bytes()
    }

    /// The relying party, the flags and a counter that stays at zero, which is
    /// what a synced passkey reports.
    fn authenticator_data(flags: u8) -> Vec<u8> {
        let rp_id = std::env::var("WEBAUTHN_RP_ID").unwrap();
        let mut bytes = Sha256::digest(rp_id.as_bytes()).to_vec();
        bytes.push(flags);
        bytes.extend_from_slice(&[0; 4]);
        bytes
    }

    fn create(&self, options: &Value) -> Value {
        // User present, user verified, credential attached.
        let mut authenticator_data = Self::authenticator_data(0x45);
        authenticator_data.extend_from_slice(&[0; 16]);
        authenticator_data.extend_from_slice(&[0, 16]);
        authenticator_data.extend_from_slice(&self.credential_id);
        // The public point is the last 64 bytes of the PKCS#8 key.
        let private_key = Self::private_key();
        let point = &private_key[private_key.len() - 64..];
        // {1: 2 (EC2), 3: -7 (ES256), -1: 1 (P-256), -2: x, -3: y}
        authenticator_data.extend_from_slice(&[0xa5, 1, 2, 3, 0x26, 0x20, 1, 0x21, 0x58, 32]);
        authenticator_data.extend_from_slice(&point[..32]);
        authenticator_data.extend_from_slice(&[0x22, 0x58, 32]);
        authenticator_data.extend_from_slice(&point[32..]);

        // {"fmt": "none", "attStmt": {}, "authData": bytes}
        let mut attestation = vec![0xa3, 0x63];
        attestation.extend_from_slice(b"fmt\x64none\x67attStmt\xa0\x68authData\x58");
        attestation.push(u8::try_from(authenticator_data.len()).unwrap());
        attestation.extend_from_slice(&authenticator_data);

        let id = URL_SAFE_NO_PAD.encode(self.credential_id);
        json!({
            "id": id,
            "rawId": id,
            "type": "public-key",
            "response": {
                "attestationObject": URL_SAFE_NO_PAD.encode(attestation),
                "clientDataJSON":
                    URL_SAFE_NO_PAD.encode(Self::client_data("webauthn.create", options)),
            },
        })
    }

    fn get(&self, options: &Value) -> Value {
        let client_data = Self::client_data("webauthn.get", options);
        // User present and verified.
        let authenticator_data = Self::authenticator_data(0x05);
        let mut signed = authenticator_data.clone();
        signed.extend_from_slice(&Sha256::digest(&client_data));
        let key = rustls::crypto::ring::sign::any_ecdsa_type(
            &rustls::pki_types::PrivatePkcs8KeyDer::from(Self::private_key()).into(),
        )
        .unwrap();
        let signature = key
            .choose_scheme(&[rustls::SignatureScheme::ECDSA_NISTP256_SHA256])
            .unwrap()
            .sign(&signed)
            .unwrap();
        let id = URL_SAFE_NO_PAD.encode(self.credential_id);
        json!({
            "id": id,
            "rawId": id,
            "type": "public-key",
            "response": {
                "authenticatorData": URL_SAFE_NO_PAD.encode(authenticator_data),
                "clientDataJSON": URL_SAFE_NO_PAD.encode(client_data),
                "signature": URL_SAFE_NO_PAD.encode(signature),
                "userHandle": URL_SAFE_NO_PAD.encode(self.user_id.as_bytes()),
            },
        })
    }
}

#[test]
fn the_verifier_these_tests_send_is_the_one_the_browser_sends() {
    assert_eq!(
        code_verifier("0M61-66H1-50QK-CFA4-9D95-JR37-DSTQ-S0WA"),
        "smz3ZYQt-hDDPlKzHAb6FlW-UB0s3timZz16GNBgEcQ"
    );
}

#[tokio::test]
async fn signing_up_makes_a_signed_in_account_that_records_only_the_day() {
    let suite = suite().await;
    let (client, account) = suite.sign_up().await;

    let me = data(suite.get(&client, "auth/me").await).await;
    assert_eq!(id_of(&me["user_id"]), account.id);
    assert_eq!(me["account_type"], "code");
    assert!(me["email"].is_null());
    assert_eq!(
        me["display_name"],
        format!("Private account {}", &account.id.to_string()[28..])
    );

    assert_eq!(account.id.get_version_num(), 4);
    assert_eq!(suite.accounts_with(&account.code).await, 1);
    let (midnight, wrappers, methods): (bool, i64, String) = sqlx::query_as(
        "SELECT bool_and(users.created_at = date_trunc('day', users.created_at, 'UTC')
                         AND w.created_at = date_trunc('day', w.created_at, 'UTC')
                         AND w.updated_at = date_trunc('day', w.updated_at, 'UTC')),
                count(*), min(w.method)
         FROM users JOIN account_key_wrappers w ON w.user_id = users.id
         WHERE users.id = $1",
    )
    .bind(account.id)
    .fetch_one(&suite.db)
    .await
    .unwrap();
    assert!(midnight, "a private account recorded a time of day");
    assert_eq!((wrappers, methods.as_str()), (1, "account_code"));
}

#[tokio::test]
async fn an_email_account_keeps_its_time_ordered_id_and_exact_date() {
    let suite = suite().await;
    let (client, email) = suite.sign_up_with_email().await;

    let me = data(suite.get(&client, "auth/me").await).await;
    assert_eq!(me["account_type"], "email");
    assert_eq!(me["email"], email);
    assert!(me.get("display_name").is_none());
    let id = id_of(&me["user_id"]);
    assert_eq!(id.get_version_num(), 7);
    let exact: bool = sqlx::query_scalar(
        "SELECT created_at <> date_trunc('day', created_at, 'UTC') FROM users WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&suite.db)
    .await
    .unwrap();
    assert!(exact);
}

#[tokio::test]
async fn a_puzzle_must_be_issued_solved_unexpired_and_unused() {
    let suite = suite().await;
    suite.settings(true, 5, 500).await;
    let code = new_account_code();
    let rejected = |response| assert_refused(response, 400, "puzzle_rejected");

    // Never issued.
    let invented = URL_SAFE_NO_PAD.encode(Uuid::new_v4().as_bytes());
    let answer = common::puzzle_answer(&invented, 5..);
    rejected(suite.register(&invented, json!(answer), &code).await).await;

    // Not sent at all.
    let missing = suite
        .post(
            &client(),
            "auth/code/register",
            json!({
                "code_verifier": code_verifier(&code),
                "wrapped_account_key": opaque_wrapped_account_key(),
            }),
        )
        .await;
    assert_refused(missing, 400, "bad_request").await;

    // An answer that would do at difficulty 3 or 4 does not do at 5, and the
    // puzzle it was tried on is spent, so the right answer comes too late.
    let (challenge, difficulty) = common::code_challenge(&suite.base, &client()).await;
    assert_eq!(difficulty, 5);
    let near_miss = common::puzzle_answer(&challenge, 3..5);
    rejected(suite.register(&challenge, json!(near_miss), &code).await).await;
    let solved = common::puzzle_answer(&challenge, 5..);
    rejected(suite.register(&challenge, json!(solved), &code).await).await;

    // Expired: the key is gone, which is all expiry does.
    let (challenge, _) = common::code_challenge(&suite.base, &client()).await;
    let solved = common::puzzle_answer(&challenge, 5..);
    let mut redis = redis().await;
    let key = format!(
        "code_challenge:{}",
        hex::encode(Sha256::digest(URL_SAFE_NO_PAD.decode(&challenge).unwrap()))
    );
    let ttl: i64 = redis.ttl(&key).await.unwrap();
    assert!((1..=600).contains(&ttl), "challenge lives {ttl}s");
    let _: () = redis.pexpire(&key, 1).await.unwrap();
    tokio::time::sleep(Duration::from_millis(20)).await;
    rejected(suite.register(&challenge, json!(solved), &code).await).await;
    assert_eq!(suite.accounts_with(&code).await, 0);

    // Reused after a success.
    let (challenge, _) = common::code_challenge(&suite.base, &client()).await;
    let solved = json!(common::puzzle_answer(&challenge, 5..));
    let first = suite.register(&challenge, solved.clone(), &code).await;
    assert_eq!(first.status(), 200);
    let second_code = new_account_code();
    rejected(suite.register(&challenge, solved, &second_code).await).await;
    assert_eq!(suite.accounts_with(&second_code).await, 0);
}

#[tokio::test]
async fn one_puzzle_makes_one_account_however_many_requests_race() {
    let suite = suite().await;
    for _ in 0..5 {
        let (challenge, difficulty) = common::code_challenge(&suite.base, &client()).await;
        let answer = common::puzzle_answer(&challenge, difficulty..);
        let codes = [new_account_code(), new_account_code()];
        let (first, second) = tokio::join!(
            suite.register(&challenge, json!(answer), &codes[0]),
            suite.register(&challenge, json!(answer), &codes[1]),
        );
        let mut statuses = [first.status().as_u16(), second.status().as_u16()];
        statuses.sort_unstable();
        assert_eq!(statuses, [200, 400]);
        let made = suite.accounts_with(&codes[0]).await + suite.accounts_with(&codes[1]).await;
        assert_eq!(made, 1);
    }
}

#[tokio::test]
async fn malformed_registrations_are_refused_without_spending_the_puzzle() {
    let suite = suite().await;
    let (challenge, difficulty) = common::code_challenge(&suite.base, &client()).await;
    let answer = common::puzzle_answer(&challenge, difficulty..);
    let code = new_account_code();
    let valid = json!({
        "challenge": challenge,
        "answer": answer,
        "code_verifier": code_verifier(&code),
        "wrapped_account_key": opaque_wrapped_account_key(),
    });

    let short = URL_SAFE_NO_PAD.encode([7; 31]);
    let long = URL_SAFE_NO_PAD.encode([7; 33]);
    let padded = format!("{}=", code_verifier(&code));
    for (field, value) in [
        ("answer", json!(-1)),
        ("answer", json!(1.5)),
        ("answer", json!(1e300)),
        ("answer", json!(9_007_199_254_740_992_u64)),
        ("answer", json!(u64::MAX)),
        ("answer", json!("1")),
        ("answer", json!(null)),
        ("challenge", json!("")),
        ("challenge", json!("not base64!")),
        ("challenge", json!(URL_SAFE_NO_PAD.encode([1; 15]))),
        ("challenge", json!(URL_SAFE_NO_PAD.encode([1; 17]))),
        ("code_verifier", json!("")),
        ("code_verifier", json!(code)),
        ("code_verifier", json!(short)),
        ("code_verifier", json!(long)),
        ("code_verifier", json!(padded)),
        ("wrapped_account_key", json!("short")),
    ] {
        let mut body = valid.clone();
        body[field] = value.clone();
        let response = suite.post(&client(), "auth/code/register", body).await;
        assert_eq!(response.status(), 400, "{field} = {value}");
        let error: Value = response.json().await.unwrap();
        assert_eq!(error["error"]["code"], "bad_request", "{field} = {value}");
    }
    assert_eq!(suite.accounts_with(&code).await, 0);

    let response = suite.post(&client(), "auth/code/register", valid).await;
    assert_eq!(response.status(), 200);
}

#[tokio::test]
async fn a_code_already_in_use_gets_the_same_error_as_a_malformed_one() {
    let suite = suite().await;
    let (_, account) = suite.sign_up().await;
    let (challenge, difficulty) = common::code_challenge(&suite.base, &client()).await;
    let answer = common::puzzle_answer(&challenge, difficulty..);
    let taken = suite
        .register(&challenge, json!(answer), &account.code)
        .await;
    assert_refused(taken, 400, "bad_request").await;
    assert_eq!(suite.accounts_with(&account.code).await, 1);
}

#[tokio::test]
async fn the_puzzle_hardens_for_a_busy_source_then_refuses_then_forgets() {
    let suite = suite().await;
    suite.settings(true, 1, 2).await;

    let mut asked = Vec::new();
    for _ in 0..8 {
        let (_, difficulty) = common::code_challenge(&suite.base, &client()).await;
        asked.push(difficulty);
        suite.sign_up().await;
    }
    assert_eq!(asked, [1, 1, 2, 3, 4, 5, 6, 7]);
    let refused = suite
        .post(&client(), "auth/code/challenge", json!({}))
        .await;
    assert_refused(refused, 429, "rate_limited").await;

    // The window ending is what takes the difficulty back down.
    let mut redis = redis().await;
    let keys: Vec<String> = redis.keys("ratelimit:register:*").await.unwrap();
    assert_eq!(keys.len(), 1);
    let ttl: i64 = redis.ttl(&keys[0]).await.unwrap();
    assert!((1..=3600).contains(&ttl), "window lasts {ttl}s");
    let _: () = redis.del(&keys[0]).await.unwrap();
    let (_, difficulty) = common::code_challenge(&suite.base, &client()).await;
    assert_eq!(difficulty, 1);
}

#[tokio::test]
async fn the_puzzle_hardens_while_the_instance_is_busy_and_falls_back_after() {
    let suite = suite().await;
    let mut redis = redis().await;
    let key = "ratelimit:code_signups";
    for (signups, expected) in [(0, 1), (99, 1), (100, 2), (200, 3), (400, 4), (900_000, 10)] {
        let _: () = redis.set_ex(key, signups, 60).await.unwrap();
        let (_, difficulty) = common::code_challenge(&suite.base, &client()).await;
        assert_eq!(difficulty, expected, "after {signups} signups");
    }

    // A signup counts towards it, inside a window that ends.
    let _: () = redis.del(key).await.unwrap();
    suite.sign_up().await;
    let (count, ttl): (u32, i64) = (redis.get(key).await.unwrap(), redis.ttl(key).await.unwrap());
    assert_eq!(count, 1);
    assert!((1..=3600).contains(&ttl), "window lasts {ttl}s");
    let (_, difficulty) = common::code_challenge(&suite.base, &client()).await;
    assert_eq!(difficulty, 1);
}

#[tokio::test]
async fn a_puzzle_outlives_the_api_that_issued_it() {
    let suite = suite().await;
    let first = start_api(&[]).await;
    let (challenge, difficulty) = common::code_challenge(&first.base, &client()).await;
    drop(first);
    let second = start_api(&[]).await;

    let code = new_account_code();
    let response = client()
        .post(format!("{}/api/v1/auth/code/register", second.base))
        .json(&json!({
            "challenge": challenge,
            "answer": common::puzzle_answer(&challenge, difficulty..),
            "code_verifier": code_verifier(&code),
            "wrapped_account_key": opaque_wrapped_account_key(),
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(suite.accounts_with(&code).await, 1);
}

#[tokio::test]
async fn turning_private_signup_off_leaves_sign_in_working() {
    let suite = suite().await;
    let (_, account) = suite.sign_up().await;
    let (challenge, difficulty) = common::code_challenge(&suite.base, &client()).await;
    let answer = common::puzzle_answer(&challenge, difficulty..);
    let options = data(suite.get(&client(), "auth/signup-options").await).await;
    assert_eq!(options, json!({ "email": true, "code": true }));

    suite.settings(false, 1, 500).await;

    let options = data(suite.get(&client(), "auth/signup-options").await).await;
    assert_eq!(options, json!({ "email": true, "code": false }));
    let refused = suite
        .post(&client(), "auth/code/challenge", json!({}))
        .await;
    assert_refused(refused, 403, "code_accounts_disabled").await;
    // A puzzle issued before the switch buys nothing after it.
    let code = new_account_code();
    let refused = suite.register(&challenge, json!(answer), &code).await;
    assert_refused(refused, 403, "code_accounts_disabled").await;
    assert_eq!(suite.accounts_with(&code).await, 0);

    assert_eq!(suite.sign_in(&client(), &account.code).await.status(), 200);
    suite.settings(true, 1, 500).await;
}

#[tokio::test]
async fn sign_in_takes_the_right_code_and_says_one_thing_about_every_other() {
    let suite = suite().await;
    let (_, account) = suite.sign_up().await;

    let client = client();
    let response = suite.sign_in(&client, &account.code).await;
    let names: Vec<String> = response.cookies().map(|c| c.name().to_string()).collect();
    assert_eq!(names, ["__Host-session"]);
    let body = data(response).await;
    assert_eq!(id_of(&body["user_id"]), account.id);
    assert!(body["wrapped_account_key"].is_string());
    assert_eq!(suite.get(&client, "auth/me").await.status(), 200);

    let unknown = suite.sign_in(&Client::new(), &new_account_code()).await;
    assert_refused(unknown, 401, "unauthorized").await;
    sqlx::query("UPDATE users SET suspended_at = now() WHERE id = $1")
        .bind(account.id)
        .execute(&suite.db)
        .await
        .unwrap();
    let suspended = suite.sign_in(&Client::new(), &account.code).await;
    assert_refused(suspended, 401, "unauthorized").await;

    for malformed in ["", "not base64!", &URL_SAFE_NO_PAD.encode([1; 31])] {
        let body = json!({ "code_verifier": malformed });
        let response = suite.post(&Client::new(), "auth/code/login", body).await;
        assert_refused(response, 400, "bad_request").await;
    }
}

#[tokio::test]
async fn sign_in_is_limited_per_source() {
    let suite = suite().await;
    let configured: i32 =
        sqlx::query_scalar("SELECT login_rate_limit_per_minute FROM instance_settings")
            .fetch_one(&suite.db)
            .await
            .unwrap();
    sqlx::query("UPDATE instance_settings SET login_rate_limit_per_minute = 2")
        .execute(&suite.db)
        .await
        .unwrap();
    let mut statuses = Vec::new();
    for _ in 0..5 {
        let response = suite.sign_in(&Client::new(), &new_account_code()).await;
        statuses.push(response.status().as_u16());
    }
    sqlx::query("UPDATE instance_settings SET login_rate_limit_per_minute = $1")
        .bind(configured)
        .execute(&suite.db)
        .await
        .unwrap();
    assert_eq!(statuses, [401, 401, 401, 401, 429]);
}

#[tokio::test]
async fn neither_kind_of_account_accepts_the_others_proof() {
    let suite = suite().await;
    let (code_client, account) = suite.sign_up().await;
    let (email_client, email) = suite.sign_up_with_email().await;
    let password_verifier = common::auth_verifier(&email, common::TEST_PASSWORD);

    // An email account's verifier is well formed as a code and opens nothing.
    let body = json!({ "code_verifier": password_verifier });
    let response = suite.post(&Client::new(), "auth/code/login", body).await;
    assert_refused(response, 401, "unauthorized").await;
    for (client, body) in [
        (&email_client, json!({ "code_verifier": password_verifier })),
        (
            &email_client,
            json!({ "code_verifier": code_verifier(&account.code) }),
        ),
        (
            &code_client,
            json!({ "verifier": code_verifier(&account.code) }),
        ),
        (&code_client, json!({ "verifier": password_verifier })),
    ] {
        let response = suite.post(client, "auth/reauthenticate", body).await;
        assert_refused(response, 401, "unauthorized").await;
    }
    for body in [
        json!({}),
        json!({
            "verifier": password_verifier,
            "code_verifier": code_verifier(&account.code),
        }),
    ] {
        let response = suite.post(&code_client, "auth/reauthenticate", body).await;
        assert_refused(response, 400, "bad_request").await;
    }

    // What only one kind of account has is refused to the other.
    let receipt = suite.receipt(&code_client, &account.code).await;
    let regenerate = suite
        .post(
            &code_client,
            "account/recovery-code",
            json!({
                "reauthentication_receipt": receipt,
                "recovery_verifier": common::opaque_verifier(),
                "wrapped_account_key_recovery": opaque_wrapped_account_key(),
            }),
        )
        .await;
    assert_refused(regenerate, 400, "wrong_account_type").await;
    let receipt =
        common::reauthentication_receipt(&suite.base, &email_client, common::TEST_PASSWORD).await;
    let replace = suite
        .post(
            &email_client,
            "auth/code/replace",
            json!({
                "reauthentication_receipt": receipt,
                "code_verifier": code_verifier(&new_account_code()),
                "wrapped_account_key": opaque_wrapped_account_key(),
            }),
        )
        .await;
    assert_refused(replace, 400, "wrong_account_type").await;
}

#[tokio::test]
async fn replacing_the_code_ends_every_session_and_kills_the_old_code() {
    let suite = suite().await;
    let (client, account) = suite.sign_up().await;
    let other_device = self::client();
    assert_eq!(
        suite.sign_in(&other_device, &account.code).await.status(),
        200
    );
    // What a thief who copied the cookie holds.
    let old_session =
        common::session_cookie_value(&suite.sign_in(&client, &account.code).await).unwrap();

    let new_code = new_account_code();
    let wrapped = opaque_wrapped_account_key();
    let replace = |receipt: String, code: &str| {
        json!({
            "reauthentication_receipt": receipt,
            "code_verifier": code_verifier(code),
            "wrapped_account_key": wrapped,
        })
    };
    let unproven = suite
        .post(
            &client,
            "auth/code/replace",
            replace("not-a-receipt".into(), &new_code),
        )
        .await;
    assert_refused(unproven, 401, "unauthorized").await;

    let receipt = suite.receipt(&client, &account.code).await;
    let replaced = suite
        .post(
            &client,
            "auth/code/replace",
            replace(receipt.clone(), &new_code),
        )
        .await;
    let body = data(replaced).await;
    assert_eq!(id_of(&body["user_id"]), account.id);
    assert_eq!(body["wrapped_account_key"], wrapped);

    // The caller holds a new session, and every older one is over.
    assert_eq!(suite.get(&client, "auth/me").await.status(), 200);
    assert_eq!(suite.get(&other_device, "auth/me").await.status(), 401);
    let stolen = Client::new()
        .get(format!("{}/api/v1/auth/me", suite.base))
        .header("Cookie", format!("__Host-session={old_session}"))
        .send()
        .await
        .unwrap();
    assert_eq!(stolen.status(), 401);

    let old = suite.sign_in(&Client::new(), &account.code).await;
    assert_refused(old, 401, "unauthorized").await;
    let signed_in = data(suite.sign_in(&Client::new(), &new_code).await).await;
    assert_eq!(signed_in["wrapped_account_key"], wrapped);

    // The receipt was spent, and belonged to the session that ended.
    let again = suite
        .post(
            &client,
            "auth/code/replace",
            replace(receipt, &new_account_code()),
        )
        .await;
    assert_refused(again, 401, "unauthorized").await;
}

#[tokio::test]
async fn a_code_account_can_use_two_factor() {
    let suite = suite().await;
    let (client, account) = suite.sign_up().await;
    let setup = data(suite.post(&client, "auth/2fa/setup", json!({})).await).await;
    let uri = setup["provisioning_uri"].as_str().unwrap();
    assert!(
        uri.contains(&format!(
            "Private%20account%20{}",
            &account.id.to_string()[28..]
        )),
        "the authenticator entry names no account"
    );
    let totp = suite.enrol_totp(&client, &account.code).await;

    // This session has not shown a code at sign-in, so it may not hand the
    // account to a new code or close it.
    let receipt = suite.receipt(&client, &account.code).await;
    let replace = suite
        .post(
            &client,
            "auth/code/replace",
            json!({
                "reauthentication_receipt": receipt,
                "code_verifier": code_verifier(&new_account_code()),
                "wrapped_account_key": opaque_wrapped_account_key(),
            }),
        )
        .await;
    assert_refused(replace, 403, "second_factor_required").await;
    let delete = suite.delete_account(&client, &receipt).await;
    assert_refused(delete, 403, "second_factor_required").await;

    let fresh = self::client();
    let pending = data(suite.sign_in(&fresh, &account.code).await).await;
    assert_eq!(pending["totp_required"], true);
    assert!(pending.get("wrapped_account_key").is_none());
    assert_eq!(suite.get(&fresh, "auth/me").await.status(), 401);
    let verify = suite
        .post(
            &fresh,
            "auth/2fa/verify",
            json!({
                "pending_token": pending["pending_token"],
                "code": common::code_from_next_step(&totp).await,
            }),
        )
        .await;
    let body = data(verify).await;
    assert_eq!(id_of(&body["user_id"]), account.id);
    assert!(body["wrapped_account_key"].is_string());

    let receipt = suite.receipt(&fresh, &account.code).await;
    let disable = suite
        .post(
            &fresh,
            "auth/2fa/disable",
            json!({
                "code": common::code_from_next_step(&totp).await,
                "reauthentication_receipt": receipt,
            }),
        )
        .await;
    assert_eq!(disable.status(), 200);
}

#[tokio::test]
async fn a_passkey_signs_in_and_replaces_a_lost_code() {
    let suite = suite().await;
    let (first_client, account) = suite.sign_up().await;
    let receipt = suite.receipt(&first_client, &account.code).await;
    let passkey = suite
        .enrol_passkey(&first_client, account.id, &receipt)
        .await;
    let (id, midnight, used): (Uuid, bool, bool) = sqlx::query_as(
        "SELECT id, created_at = date_trunc('day', created_at, 'UTC'), last_used_at IS NOT NULL
         FROM passkey_credentials WHERE user_id = $1",
    )
    .bind(account.id)
    .fetch_one(&suite.db)
    .await
    .unwrap();
    assert_eq!((id.get_version_num(), midnight, used), (4, true, false));
    // What keeps the account from being deleted as unused once the
    // passkey is removed.
    let used: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM account_usage WHERE user_id = $1
                        AND updated_at = date_trunc('day', updated_at, 'UTC'))",
    )
    .bind(account.id)
    .fetch_one(&suite.db)
    .await
    .unwrap();
    assert!(used);

    // From here on the code is lost: only the passkey is used.
    let client = client();
    let start = data(
        suite
            .post(&client, "auth/passkeys/login/start", json!({}))
            .await,
    )
    .await;
    let body = json!({
        "ceremony_token": start["ceremony_token"],
        "credential": passkey.get(&start["options"]),
    });
    let signed_in = data(
        suite
            .post(&client, "auth/passkeys/login/finish", body)
            .await,
    )
    .await;
    assert_eq!(
        signed_in["wrapped_account_key"],
        passkey.wrapped_account_key
    );

    let start = data(
        suite
            .post(&client, "auth/reauthenticate/passkey/start", json!({}))
            .await,
    )
    .await;
    let body = json!({
        "ceremony_token": start["ceremony_token"],
        "credential": passkey.get(&start["options"]),
    });
    let proof = data(
        suite
            .post(&client, "auth/reauthenticate/passkey/finish", body.clone())
            .await,
    )
    .await;
    assert_eq!(id_of(&proof["user_id"]), account.id);
    assert_eq!(proof["wrapped_account_key"], passkey.wrapped_account_key);
    let repeated = suite
        .post(&client, "auth/reauthenticate/passkey/finish", body)
        .await;
    assert_refused(repeated, 401, "unauthorized").await;

    let new_code = new_account_code();
    let replaced = suite
        .post(
            &client,
            "auth/code/replace",
            json!({
                "reauthentication_receipt": proof["reauthentication_receipt"],
                "code_verifier": code_verifier(&new_code),
                "wrapped_account_key": opaque_wrapped_account_key(),
            }),
        )
        .await;
    assert_eq!(replaced.status(), 200);
    assert_eq!(suite.sign_in(&Client::new(), &new_code).await.status(), 200);
}

#[tokio::test]
async fn a_passkey_proves_only_the_account_and_session_it_was_asked_for() {
    let suite = suite().await;
    let (alice, alice_account) = suite.sign_up().await;
    let (bob, bob_account) = suite.sign_up().await;

    let nobody = suite
        .post(&alice, "auth/reauthenticate/passkey/start", json!({}))
        .await;
    assert_refused(nobody, 404, "not_found").await;

    let receipt = suite.receipt(&alice, &alice_account.code).await;
    let alices = suite
        .enrol_passkey(&alice, alice_account.id, &receipt)
        .await;
    let receipt = suite.receipt(&bob, &bob_account.code).await;
    let bobs = suite.enrol_passkey(&bob, bob_account.id, &receipt).await;
    let alice_elsewhere = client();
    let signed_in = suite.sign_in(&alice_elsewhere, &alice_account.code).await;
    assert_eq!(signed_in.status(), 200);

    // Each time a ceremony of Alice's: (who finishes it, with whose passkey).
    for (finisher, passkey, status) in [
        (&alice, &bobs, 401),
        (&bob, &bobs, 401),
        (&bob, &alices, 401),
        (&alice_elsewhere, &alices, 401),
        (&alice, &alices, 200),
    ] {
        let start = data(
            suite
                .post(&alice, "auth/reauthenticate/passkey/start", json!({}))
                .await,
        )
        .await;
        let finish = suite
            .post(
                finisher,
                "auth/reauthenticate/passkey/finish",
                json!({
                    "ceremony_token": start["ceremony_token"],
                    "credential": passkey.get(&start["options"]),
                }),
            )
            .await;
        assert_eq!(finish.status(), status);
    }

    // Nor does it for someone not signed in.
    let anonymous = suite
        .post(
            &Client::new(),
            "auth/reauthenticate/passkey/start",
            json!({}),
        )
        .await;
    assert_refused(anonymous, 401, "unauthorized").await;
}

#[tokio::test]
async fn passkey_reauthentication_is_limited_per_account_and_source() {
    let suite = suite().await;
    let (client, _) = suite.sign_up().await;
    let limit: usize = std::env::var("PASSKEY_RATE_LIMIT_PER_MINUTE")
        .unwrap()
        .parse()
        .unwrap();
    for _ in 0..limit {
        let response = suite
            .post(&client, "auth/reauthenticate/passkey/start", json!({}))
            .await;
        assert_eq!(response.status(), 404);
    }
    let response = suite
        .post(&client, "auth/reauthenticate/passkey/start", json!({}))
        .await;
    assert_refused(response, 429, "rate_limited").await;
}

#[tokio::test]
async fn nothing_that_reads_an_address_fails_for_an_account_without_one() {
    let (_api, suite) = with_billing(suite().await).await;
    let (client, account) = suite.sign_up().await;
    let form = data(suite.create_form(&client).await).await;
    let form_id = id_of(&form["id"]);
    let (owner, _) = suite.sign_up_with_email().await;
    let shared = id_of(&data(suite.create_form(&owner).await).await["id"]);
    suite.add_editor(shared, account.id).await;

    for (client, path) in [
        (&client, "auth/me".to_string()),
        (&client, "auth/passkeys".to_string()),
        (&client, "forms".to_string()),
        (&client, "forms?archived=true".to_string()),
        (&client, format!("forms/{form_id}")),
        (&client, format!("forms/{form_id}/collaboration")),
        (&client, format!("forms/{form_id}/responses")),
        (&client, "sharing/provisioning".to_string()),
        (&client, "billing/subscription".to_string()),
        (&owner, format!("forms/{shared}/collaboration")),
        (&owner, "sharing/provisioning".to_string()),
    ] {
        let response = suite.get(client, &path).await;
        assert_eq!(response.status(), 200, "{path}");
    }

    // There is nowhere to send a notification, so the switch says so, and a
    // response arriving on the form is still taken.
    let notify = client
        .patch(format!("{}/api/v1/forms/{form_id}/members/me", suite.base))
        .json(&json!({ "notify_on_response": true }))
        .send()
        .await
        .unwrap();
    assert_refused(notify, 400, "wrong_account_type").await;
    let language = client
        .patch(format!("{}/api/v1/auth/language", suite.base))
        .json(&json!({ "language": "ar" }))
        .send()
        .await
        .unwrap();
    assert_refused(language, 400, "wrong_account_type").await;
    let submitted = suite
        .post(
            &Client::new(),
            &format!("forms/{form_id}/responses"),
            json!({ "ciphertext": "answer" }),
        )
        .await;
    assert_eq!(submitted.status(), 200);
    let subscribed: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM form_members WHERE user_id = $1 AND notify_on_response",
    )
    .bind(account.id)
    .fetch_one(&suite.db)
    .await
    .unwrap();
    assert_eq!(subscribed, 0);
}

#[tokio::test]
async fn an_admin_finds_private_accounts_and_controls_their_signup() {
    let suite = suite().await;
    let (_, account) = suite.sign_up().await;
    let (admin, email) = suite.sign_up_with_email().await;
    let totp = common::enrol_totp(&suite.base, &admin).await;
    sqlx::query("UPDATE users SET instance_admin = TRUE WHERE email = $1")
        .bind(&email)
        .execute(&suite.db)
        .await
        .unwrap();
    let verifier = common::auth_verifier(&email, common::TEST_PASSWORD);
    let body = json!({ "email": email, "verifier": verifier });
    let login = data(suite.post(&admin, "auth/login", body).await).await;
    let body = json!({
        "pending_token": login["pending_token"],
        "code": common::code_from_next_step(&totp).await,
    });
    assert_eq!(
        suite.post(&admin, "auth/2fa/verify", body).await.status(),
        200
    );

    let search = async |term: &str| {
        let path = format!("admin/accounts?search={term}");
        data(suite.get(&admin, &path).await).await["accounts"].take()
    };
    let id = account.id.to_string();
    for (term, what) in [(&id[..8], "the start of its id"), (&id[28..], "its name")] {
        let found = search(term).await;
        let found = found
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == id)
            .unwrap_or_else(|| panic!("the private account is not found by {what}"));
        assert_eq!(found["account_type"], "code");
    }
    assert_eq!(search(&email).await[0]["account_type"], "email");
    for path in ["admin/accounts", "admin/health", "admin/audit"] {
        assert_eq!(suite.get(&admin, path).await.status(), 200, "{path}");
    }

    let patch = async |body: Value| {
        admin
            .patch(format!("{}/api/v1/admin/settings", suite.base))
            .json(&body)
            .send()
            .await
            .unwrap()
    };
    let settings =
        data(patch(json!({ "code_accounts_enabled": false, "pow_difficulty": 7 })).await).await;
    assert_eq!(settings["code_accounts_enabled"], false);
    assert_eq!(settings["pow_difficulty"], 7);
    for outside in [0, 21] {
        let refused = patch(json!({ "pow_difficulty": outside })).await;
        assert_eq!(refused.status(), 400);
    }
    suite.settings(true, 1, 500).await;
    sqlx::query("UPDATE users SET instance_admin = FALSE WHERE email = $1")
        .bind(&email)
        .execute(&suite.db)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_private_account_marked_admin_in_the_database_is_still_not_one() {
    let suite = suite().await;
    let (client, account) = suite.sign_up().await;
    let totp = suite.enrol_totp(&client, &account.code).await;
    sqlx::query("UPDATE users SET instance_admin = TRUE WHERE id = $1")
        .bind(account.id)
        .execute(&suite.db)
        .await
        .unwrap();
    let pending = data(suite.sign_in(&client, &account.code).await).await;
    let body = json!({
        "pending_token": pending["pending_token"],
        "code": common::code_from_next_step(&totp).await,
    });
    let verified = suite.post(&client, "auth/2fa/verify", body).await;
    assert_eq!(verified.status(), 200);

    let refused = suite.get(&client, "admin/accounts").await;
    assert_ne!(refused.status(), 200);
    sqlx::query("UPDATE users SET instance_admin = FALSE WHERE id = $1")
        .bind(account.id)
        .execute(&suite.db)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_new_private_account_has_the_ordinary_free_limits() {
    let suite = suite().await;
    let (_api, suite) = with_billing(suite).await;
    let (private, _) = suite.sign_up().await;
    let (by_email, _) = suite.sign_up_with_email().await;
    let private_plan = data(suite.get(&private, "billing/subscription").await).await;
    let email_plan = data(suite.get(&by_email, "billing/subscription").await).await;
    assert_eq!(private_plan, email_plan);

    let free: i32 = sqlx::query_scalar("SELECT max_open_forms FROM plans WHERE id = 'free'")
        .fetch_one(&suite.db)
        .await
        .unwrap();
    for made in 0..free {
        let created = suite.create_form(&private).await;
        assert_eq!(created.status(), 200, "form {} was refused", made + 1);
    }
    assert_ne!(suite.create_form(&private).await.status(), 200);
}

#[tokio::test]
async fn both_kinds_of_account_can_delete_themselves() {
    let suite = suite().await;
    let (client, account) = suite.sign_up().await;
    let form_id = id_of(&data(suite.create_form(&client).await).await["id"]);
    let other_device = self::client();
    assert_eq!(
        suite.sign_in(&other_device, &account.code).await.status(),
        200
    );

    let unproven = suite.delete_account(&client, "not-a-receipt").await;
    assert_refused(unproven, 401, "unauthorized").await;
    // A receipt belongs to the session that earned it.
    let elsewhere = suite.receipt(&other_device, &account.code).await;
    let borrowed = suite.delete_account(&client, &elsewhere).await;
    assert_refused(borrowed, 401, "unauthorized").await;
    assert!(suite.account_exists(account.id).await);

    let receipt = suite.receipt(&client, &account.code).await;
    let deleted = suite.delete_account(&client, &receipt).await;
    assert_eq!(deleted.status(), 200);
    assert!(!suite.account_exists(account.id).await);
    let left: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM forms WHERE id = $1)
              + (SELECT count(*) FROM account_key_wrappers WHERE user_id = $2)",
    )
    .bind(form_id)
    .bind(account.id)
    .fetch_one(&suite.db)
    .await
    .unwrap();
    assert_eq!(left, 0);
    assert_eq!(suite.get(&other_device, "auth/me").await.status(), 401);
    let gone = suite.sign_in(&Client::new(), &account.code).await;
    assert_refused(gone, 401, "unauthorized").await;

    let (by_email, email) = suite.sign_up_with_email().await;
    let receipt =
        common::reauthentication_receipt(&suite.base, &by_email, common::TEST_PASSWORD).await;
    assert_eq!(
        suite.delete_account(&by_email, &receipt).await.status(),
        200
    );
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM users WHERE email = $1")
        .bind(&email)
        .fetch_one(&suite.db)
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[tokio::test]
async fn an_account_with_a_live_subscription_or_shared_forms_is_not_deleted() {
    let (_api, suite) = with_billing(suite().await).await;
    let (client, account) = suite.sign_up().await;
    sqlx::query(
        "INSERT INTO subscriptions (user_id, plan_id, stripe_customer_id, status)
         VALUES ($1, 'pro', $2, 'active')",
    )
    .bind(account.id)
    .bind(format!("cus_{}", account.id))
    .execute(&suite.db)
    .await
    .unwrap();
    let receipt = suite.receipt(&client, &account.code).await;
    let refused = suite.delete_account(&client, &receipt).await;
    assert_refused(refused, 409, "active_subscription").await;
    sqlx::query("DELETE FROM subscriptions WHERE user_id = $1")
        .bind(account.id)
        .execute(&suite.db)
        .await
        .unwrap();

    let form_id = id_of(&data(suite.create_form(&client).await).await["id"]);
    let (_, member) = suite.sign_up().await;
    suite.add_editor(form_id, member.id).await;
    let receipt = suite.receipt(&client, &account.code).await;
    let refused = suite.delete_account(&client, &receipt).await;
    assert_refused(refused, 409, "shared_forms").await;

    // A refusal leaves the account whole and signed in.
    assert_eq!(suite.get(&client, "auth/me").await.status(), 200);
    assert!(suite.account_exists(account.id).await);
}

#[tokio::test]
async fn the_last_admin_cannot_leave_even_when_two_leave_at_once() {
    let suite = suite().await;
    let others: Vec<Uuid> = sqlx::query_scalar(
        "UPDATE users SET instance_admin = FALSE WHERE instance_admin RETURNING id",
    )
    .fetch_all(&suite.db)
    .await
    .unwrap();
    let mut admins = Vec::new();
    for _ in 0..2 {
        let (client, email) = suite.sign_up_with_email().await;
        sqlx::query("UPDATE users SET instance_admin = TRUE WHERE email = $1")
            .bind(&email)
            .execute(&suite.db)
            .await
            .unwrap();
        let receipt =
            common::reauthentication_receipt(&suite.base, &client, common::TEST_PASSWORD).await;
        admins.push((client, receipt));
    }
    let (first, second) = tokio::join!(
        suite.delete_account(&admins[0].0, &admins[0].1),
        suite.delete_account(&admins[1].0, &admins[1].1),
    );
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM users WHERE instance_admin")
        .fetch_one(&suite.db)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE users SET instance_admin = (id = ANY($1)) WHERE instance_admin OR id = ANY($1)",
    )
    .bind(&others)
    .execute(&suite.db)
    .await
    .unwrap();

    let refused = if first.status() == StatusCode::OK {
        second
    } else {
        assert_eq!(second.status(), 200);
        first
    };
    assert_refused(refused, 409, "last_admin").await;
    assert_eq!(left, 1);
}

/// Every path that changes a form locks the form first and may then want its
/// owner's or a member's `users` row. Deletion has to queue behind the form,
/// not hold the `users` row and deadlock with it.
#[tokio::test]
async fn deleting_an_account_waits_for_work_on_its_forms_instead_of_deadlocking() {
    let suite = suite().await;
    let (owner, owner_account) = suite.sign_up().await;
    let form_id = id_of(&data(suite.create_form(&owner).await).await["id"]);
    let (member, member_account) = suite.sign_up().await;
    suite.add_editor(form_id, member_account.id).await;

    // The member first, as a form with other members keeps its owner. An
    // ownership transfer locks the members too; an upload does not.
    for (client, account, lock_members) in [
        (&member, &member_account, true),
        (&owner, &owner_account, false),
    ] {
        let receipt = suite.receipt(client, &account.code).await;
        let mut work = suite.db.begin().await.unwrap();
        sqlx::query("SELECT id FROM forms WHERE id = $1 FOR UPDATE")
            .bind(form_id)
            .execute(&mut *work)
            .await
            .unwrap();
        if lock_members {
            sqlx::query("SELECT id FROM form_members WHERE form_id = $1 ORDER BY id FOR UPDATE")
                .bind(form_id)
                .execute(&mut *work)
                .await
                .unwrap();
        }
        let work = async {
            let mut waiting = false;
            for _ in 0..100 {
                waiting = sqlx::query_scalar(
                    "SELECT EXISTS (SELECT 1 FROM pg_stat_activity
                     WHERE pg_backend_pid() = ANY(pg_blocking_pids(pid)))",
                )
                .fetch_one(&mut *work)
                .await
                .unwrap();
                if waiting {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            assert!(waiting, "deletion never reached the locked rows");
            let locked = sqlx::query("SELECT id FROM users WHERE id = $1 FOR UPDATE")
                .bind(account.id)
                .execute(&mut *work)
                .await;
            work.commit().await.unwrap();
            locked
        };
        let (deleted, locked) = tokio::join!(suite.delete_account(client, &receipt), work);

        assert!(locked.is_ok(), "the other work deadlocked: {locked:?}");
        assert_eq!(deleted.status(), 200);
        assert!(!suite.account_exists(account.id).await);
    }
}
