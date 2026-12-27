use std::path::Path;
use std::sync::{Mutex, OnceLock};

use krypta_cli::commands::{forms_list, login, logout};
use krypta_cli::config::{Config, load_config, save_config};
use krypta_cli::store::{MemoryStore, SecretStore, Session, StoreError};
use krypta_core::{
    SecretKey, canonical_email, create_account_sharing_key, derive_auth_verifier,
    derive_unlock_key, derive_vault_salt, encrypt_with_key, generate_account_key,
    generate_seal_key_pair, generate_symmetric_key, wrap_account_key,
};
use serde_json::{Value, json};

mod common;
use common::{Requests, Scripted, http, serve};

const EMAIL: &str = "test@example.com";
const PASSWORD: &str = "hunter2 correct horse battery";
const TOKEN: &str = "tok-9f8e7d6c-secret-session";
const CODE: &str = "123456";
const IDENTITY: &str = "Account code or email (hidden as you type): ";
const PASSWORD_FOR: &str = "Password for test@example.com: ";
const OTHER_EMAIL: &str = "other@example.com";

/// Argon2id costs 256 MiB, so the commands that derive a key take turns.
static ARGON: Mutex<()> = Mutex::new(());

struct Account {
    account_key: String,
    wrapped: String,
    verifier: String,
}

fn account() -> &'static Account {
    static ACCOUNT: OnceLock<Account> = OnceLock::new();
    ACCOUNT.get_or_init(|| make_account(EMAIL))
}

fn other_account() -> &'static Account {
    static ACCOUNT: OnceLock<Account> = OnceLock::new();
    ACCOUNT.get_or_init(|| make_account(OTHER_EMAIL))
}

fn make_account(email: &'static str) -> Account {
    let _guard = ARGON.lock().unwrap_or_else(|e| e.into_inner());
    let unlock = derive_unlock_key(PASSWORD, &derive_vault_salt(email)).unwrap();
    let account_key = generate_account_key();
    Account {
        account_key: account_key.to_base64().to_string(),
        wrapped: wrap_account_key(&account_key, &unlock),
        verifier: derive_auth_verifier(&unlock),
    }
}

fn account_key() -> SecretKey {
    SecretKey::from_base64(&account().account_key).unwrap()
}

fn form_json(id: &str, title: &str, archived: Option<&str>) -> Value {
    let key = account_key();
    let data_key = generate_symmetric_key();
    let private_key = generate_seal_key_pair().private_key;
    let grant = krypta_forms_core::seal_owner_grant(&data_key, &private_key, &key, id).unwrap();
    json!({
        "id": id, "role": "owner", "membership_state": "active",
        "title_ciphertext": encrypt_with_key(title, &data_key),
        "key_scheme": "master_wrap_v1",
        "encrypted_form_data_key": grant.encrypted_form_data_key,
        "encrypted_form_private_key": grant.encrypted_form_private_key,
        "key_pin": null,
        // What the API emits for a `time::OffsetDateTime`: year, ordinal day
        // (63 is 4 March in 2026), hour, minute, second, nanosecond and the
        // offset's hours, minutes and seconds.
        "created_at": [2026, 63, 10, 0, 0, 123456789, 0, 0, 0],
        "archived_at": archived, "version": 1
    })
}

fn envelope(data: Value) -> String {
    json!({"success": true, "data": data, "error": null}).to_string()
}

#[derive(Clone, Copy)]
struct Behaviour {
    totp: bool,
    wrapped_from_other_key: bool,
    login_status: &'static str,
    forms_status: &'static str,
}

const NORMAL: Behaviour = Behaviour {
    totp: false,
    wrapped_from_other_key: false,
    login_status: "200 OK",
    forms_status: "200 OK",
};

fn server(behaviour: Behaviour) -> (String, Requests) {
    server_for(account(), behaviour)
}

fn server_for(account: &Account, behaviour: Behaviour) -> (String, Requests) {
    let wrapped = if behaviour.wrapped_from_other_key {
        wrap_account_key(&generate_account_key(), &generate_symmetric_key())
    } else {
        account.wrapped.clone()
    };
    let sharing = create_account_sharing_key(&account_key());
    let forms = envelope(json!({"forms": [
        form_json("f1", "Quarterly survey", None),
        form_json("f2", "Old archived form", Some("2026-04-01T00:00:00Z")),
    ]}));
    let sharing_body = envelope(json!({
        "user_id": "u",
        "sharing_public_key": sharing.sharing_public_key,
        "wrapped_sharing_private_key": sharing.wrapped_sharing_private_key,
        "sharing_key_version": sharing.version,
    }));
    let verifier = account.verifier.clone();
    let cookie = format!("Set-Cookie: __Host-session={TOKEN}; Path=/; HttpOnly; Secure\r\n");
    let signed_in = envelope(json!({"user_id": "u", "wrapped_account_key": wrapped}));
    serve(move |request| {
        let line = request.lines().next().unwrap_or_default();
        let body = request.split("\r\n\r\n").nth(1).unwrap_or_default();
        let sent: Value = serde_json::from_str(body).unwrap_or(Value::Null);
        if line.starts_with("POST /api/v1/auth/login ") {
            if behaviour.login_status != "200 OK" || sent["verifier"] != verifier.as_str() {
                return http("401 Unauthorized", "", &envelope(Value::Null));
            }
            if behaviour.totp {
                return http(
                    "200 OK",
                    "",
                    &envelope(json!({"totp_required": true, "pending_token": "pend"})),
                );
            }
            http("200 OK", &cookie, &signed_in)
        } else if line.starts_with("POST /api/v1/auth/2fa/verify ") {
            if sent["code"] == CODE && sent["pending_token"] == "pend" {
                http("200 OK", &cookie, &signed_in)
            } else {
                http("401 Unauthorized", "", &envelope(Value::Null))
            }
        } else if line.starts_with("GET /api/v1/forms ") {
            http(behaviour.forms_status, "", &forms)
        } else if line.starts_with("GET /api/v1/account/sharing-key ") {
            http("200 OK", "", &sharing_body)
        } else if line.starts_with("POST /api/v1/auth/logout ") {
            http("200 OK", "", &envelope(json!({})))
        } else {
            http("404 Not Found", "", &envelope(Value::Null))
        }
    })
}

fn has_cookie(request: &str, token: &str) -> bool {
    request
        .to_ascii_lowercase()
        .contains(&format!("cookie: __host-session={token}").to_ascii_lowercase())
}

fn requests_to(seen: &Requests, line_start: &str) -> Vec<String> {
    seen.lock()
        .unwrap()
        .iter()
        .filter(|r| r.starts_with(line_start))
        .cloned()
        .collect()
}

struct Ran {
    code: i32,
    out: String,
    err: String,
}

fn run_login(
    server_flag: Option<&str>,
    prompt: &mut Scripted,
    store: &dyn SecretStore,
    dir: &Path,
) -> Ran {
    let _guard = ARGON.lock().unwrap_or_else(|e| e.into_inner());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = login(server_flag, prompt, store, dir, &mut out, &mut err);
    Ran {
        code,
        out: String::from_utf8(out).unwrap(),
        err: String::from_utf8(err).unwrap(),
    }
}

fn run_forms(store: &dyn SecretStore, dir: &Path) -> Ran {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = forms_list(store, dir, &mut out, &mut err);
    Ran {
        code,
        out: String::from_utf8(out).unwrap(),
        err: String::from_utf8(err).unwrap(),
    }
}

fn run_logout(store: &dyn SecretStore, dir: &Path) -> Ran {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = logout(store, dir, &mut out, &mut err);
    Ran {
        code,
        out: String::from_utf8(out).unwrap(),
        err: String::from_utf8(err).unwrap(),
    }
}

/// What a successful login would have left behind.
fn signed_in(origin: &str, store: &MemoryStore, dir: &Path) {
    store
        .save(&Session {
            server: origin.into(),
            account: EMAIL.into(),
            session_token: TOKEN.into(),
            account_key: zeroize::Zeroizing::new(account().account_key.clone()),
        })
        .unwrap();
    save_config(
        dir,
        &Config {
            server: origin.into(),
            account: Some(EMAIL.into()),
        },
    )
    .unwrap();
}

fn stored(store: &MemoryStore, origin: &str) -> Option<Session> {
    store.load(origin, EMAIL).unwrap()
}

struct UnavailableStore;

impl SecretStore for UnavailableStore {
    fn save(&self, _: &Session) -> Result<(), StoreError> {
        Err(StoreError::Unavailable)
    }
    fn load(&self, _: &str, _: &str) -> Result<Option<Session>, StoreError> {
        Ok(None)
    }
    fn delete(&self, _: &str, _: &str) -> Result<(), StoreError> {
        Ok(())
    }
}

#[test]
fn login_without_totp_stores_session_and_config() {
    let (origin, _seen) = server(NORMAL);
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    let mut prompt = Scripted::new(&[], &[EMAIL, PASSWORD]);
    let ran = run_login(Some(&origin), &mut prompt, &store, dir.path());
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert_eq!(ran.out, format!("Signed in as {EMAIL} on {origin}.\n"));
    assert_eq!(prompt.asked, [IDENTITY, PASSWORD_FOR]);
    let session = stored(&store, &origin).unwrap();
    assert_eq!(session.session_token, TOKEN);
    assert_eq!(*session.account_key, account().account_key);
    let config = load_config(dir.path()).unwrap();
    assert_eq!(
        (config.server.as_str(), config.account.as_deref().unwrap()),
        (origin.as_str(), EMAIL)
    );
}

#[test]
fn login_with_totp_prompts_for_code() {
    let (origin, seen) = server(Behaviour {
        totp: true,
        ..NORMAL
    });
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    let mut prompt = Scripted::new(&[CODE], &[EMAIL, PASSWORD]);
    let ran = run_login(Some(&origin), &mut prompt, &store, dir.path());
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert_eq!(prompt.asked, [IDENTITY, PASSWORD_FOR, "Two-factor code: "]);
    assert!(stored(&store, &origin).is_some());
    assert!(
        seen.lock()
            .unwrap()
            .iter()
            .any(|r| r.contains("/auth/2fa/verify"))
    );
}

#[test]
fn login_sends_trimmed_lowercased_address() {
    let (origin, seen) = server(NORMAL);
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    let mut prompt = Scripted::new(&[], &["  Test@Example.com ", PASSWORD]);
    let ran = run_login(Some(&origin), &mut prompt, &store, dir.path());
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert_eq!(canonical_email("  Test@Example.com "), EMAIL);
    let request = seen.lock().unwrap()[0].clone();
    let sent: Value = serde_json::from_str(request.split("\r\n\r\n").nth(1).unwrap()).unwrap();
    assert_eq!(sent["email"], EMAIL);
    assert!(stored(&store, &origin).is_some());
}

#[test]
fn login_wrong_password_stores_nothing() {
    let (origin, _seen) = server(NORMAL);
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    let mut prompt = Scripted::new(&[], &[EMAIL, "not the password"]);
    let ran = run_login(Some(&origin), &mut prompt, &store, dir.path());
    assert_eq!(ran.code, 1);
    assert_eq!(ran.err, "Wrong email or password.\n");
    assert!(stored(&store, &origin).is_none());
    assert!(load_config(dir.path()).is_none());
}

#[test]
fn login_rejected_code_stores_nothing() {
    let (origin, _seen) = server(Behaviour {
        totp: true,
        ..NORMAL
    });
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    let mut prompt = Scripted::new(&["000000"], &[EMAIL, PASSWORD]);
    let ran = run_login(Some(&origin), &mut prompt, &store, dir.path());
    assert_eq!(ran.code, 1);
    assert_eq!(
        ran.err,
        "That code was not accepted. Run krypta login again.\n"
    );
    assert!(stored(&store, &origin).is_none());
    assert!(load_config(dir.path()).is_none());
}

#[test]
fn login_unopenable_wrapper_stores_nothing() {
    let (origin, _seen) = server(Behaviour {
        wrapped_from_other_key: true,
        ..NORMAL
    });
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    let mut prompt = Scripted::new(&[], &[EMAIL, PASSWORD]);
    let ran = run_login(Some(&origin), &mut prompt, &store, dir.path());
    assert_eq!(ran.code, 1);
    assert_eq!(
        ran.err,
        "The server's reply could not be opened with this password.\n"
    );
    assert!(stored(&store, &origin).is_none());
    assert!(load_config(dir.path()).is_none());
}

#[test]
fn login_refuses_plain_http_to_a_remote_host() {
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    let mut prompt = Scripted::new(&[], &[EMAIL, PASSWORD]);
    let ran = run_login(Some("http://k.example"), &mut prompt, &store, dir.path());
    assert_eq!(ran.code, 1);
    assert!(ran.err.contains("Plain http"), "{}", ran.err);
    assert!(prompt.asked.is_empty(), "must not ask for a password first");
    assert!(load_config(dir.path()).is_none());
}

#[test]
fn signing_out_keeps_the_server_for_the_next_sign_in() {
    let (origin, _seen) = server(NORMAL);
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    let mut prompt = Scripted::new(&[], &[EMAIL, PASSWORD]);
    assert_eq!(
        run_login(Some(&origin), &mut prompt, &store, dir.path()).code,
        0
    );
    assert_eq!(run_logout(&store, dir.path()).code, 0);
    assert_eq!(run_logout(&store, dir.path()).out, "Not signed in.\n");
    assert_eq!(
        run_forms(&store, dir.path()).err,
        "Not signed in. Run krypta login.\n"
    );

    // No flag this time: the remembered server is the one signed in to.
    let mut prompt = Scripted::new(&[], &[EMAIL, PASSWORD]);
    let ran = run_login(None, &mut prompt, &store, dir.path());
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert_eq!(ran.out, format!("Signed in as {EMAIL} on {origin}.\n"));
    assert!(stored(&store, &origin).is_some());
}

#[test]
fn login_fails_cleanly_when_store_is_unavailable() {
    let (origin, _seen) = server(NORMAL);
    let dir = tempfile::tempdir().unwrap();
    let mut prompt = Scripted::new(&[], &[EMAIL, PASSWORD]);
    let ran = run_login(Some(&origin), &mut prompt, &UnavailableStore, dir.path());
    assert_eq!(ran.code, 1);
    assert_eq!(ran.err, format!("{}\n", StoreError::Unavailable));
    assert!(ran.out.is_empty());
    assert!(load_config(dir.path()).is_none());
}

#[test]
fn forms_list_prints_decrypted_titles() {
    let (origin, seen) = server(NORMAL);
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    signed_in(&origin, &store, dir.path());
    let ran = run_forms(&store, dir.path());
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert!(ran.out.starts_with("TITLE"), "{}", ran.out);
    assert!(ran.out.contains("Quarterly survey"));
    assert!(ran.out.contains("owner"));
    assert!(ran.out.contains("2026-03-04"));
    let requests = seen.lock().unwrap();
    assert!(requests.iter().all(|r| {
        r.to_ascii_lowercase()
            .contains(&format!("cookie: __host-session={TOKEN}").to_ascii_lowercase())
    }));
}

#[test]
fn forms_list_skips_archived_forms() {
    let (origin, _seen) = server(NORMAL);
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    signed_in(&origin, &store, dir.path());
    let ran = run_forms(&store, dir.path());
    assert!(!ran.out.contains("Old archived form"));
}

#[test]
fn forms_list_with_nothing_but_archived_forms_says_none_yet() {
    let sharing = create_account_sharing_key(&account_key());
    let (origin, _seen) = serve(move |request| {
        let line = request.lines().next().unwrap_or_default();
        if line.starts_with("GET /api/v1/forms ") {
            http(
                "200 OK",
                "",
                &envelope(json!({"forms": [form_json("f2", "Old", Some("2026-04-01T00:00:00Z"))]})),
            )
        } else {
            http(
                "200 OK",
                "",
                &envelope(json!({
                    "sharing_public_key": sharing.sharing_public_key,
                    "wrapped_sharing_private_key": sharing.wrapped_sharing_private_key,
                    "sharing_key_version": sharing.version,
                })),
            )
        }
    });
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    signed_in(&origin, &store, dir.path());
    let ran = run_forms(&store, dir.path());
    assert_eq!((ran.code, ran.out.as_str()), (0, "No forms yet.\n"));
}

#[test]
fn forms_list_when_signed_out_says_to_log_in() {
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    let ran = run_forms(&store, dir.path());
    assert_eq!(ran.code, 1);
    assert_eq!(ran.err, "Not signed in. Run krypta login.\n");

    // A config whose keychain entry has gone reads the same way.
    save_config(
        dir.path(),
        &Config {
            server: "http://127.0.0.1:1".into(),
            account: Some(EMAIL.into()),
        },
    )
    .unwrap();
    let ran = run_forms(&store, dir.path());
    assert_eq!(
        (ran.code, ran.err.as_str()),
        (1, "Not signed in. Run krypta login.\n")
    );
}

#[test]
fn forms_list_on_401_wipes_the_session() {
    let (origin, _seen) = server(Behaviour {
        forms_status: "401 Unauthorized",
        ..NORMAL
    });
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    signed_in(&origin, &store, dir.path());
    let ran = run_forms(&store, dir.path());
    assert_eq!(ran.code, 1);
    assert_eq!(ran.err, "Your session has ended. Run krypta login.\n");
    assert!(stored(&store, &origin).is_none());
}

#[test]
fn forms_list_reports_an_unreachable_server() {
    let port = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    let origin = format!("http://127.0.0.1:{port}");
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    signed_in(&origin, &store, dir.path());
    let ran = run_forms(&store, dir.path());
    assert_eq!(ran.code, 1);
    assert_eq!(ran.err, format!("Could not reach {origin}.\n"));
    assert!(stored(&store, &origin).is_some());
}

#[test]
fn logout_calls_the_api_then_wipes_everything() {
    let (origin, seen) = server(NORMAL);
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    signed_in(&origin, &store, dir.path());
    let ran = run_logout(&store, dir.path());
    assert_eq!((ran.code, ran.out.as_str()), (0, "Signed out.\n"));
    assert!(stored(&store, &origin).is_none());
    // The account is forgotten and the server is kept for the next sign-in.
    let config = load_config(dir.path()).unwrap();
    assert_eq!(config.server, origin);
    assert!(config.account.is_none());
    let requests = seen.lock().unwrap();
    assert!(requests[0].starts_with("POST /api/v1/auth/logout "));
}

#[test]
fn logout_wipes_even_when_the_server_is_unreachable() {
    let port = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    let origin = format!("http://127.0.0.1:{port}");
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    signed_in(&origin, &store, dir.path());
    let ran = run_logout(&store, dir.path());
    assert_eq!((ran.code, ran.out.as_str()), (0, "Signed out.\n"));
    assert!(stored(&store, &origin).is_none());
    assert!(load_config(dir.path()).unwrap().account.is_none());
}

#[test]
fn logout_when_nothing_is_stored_says_so() {
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    let ran = run_logout(&store, dir.path());
    assert_eq!((ran.code, ran.out.as_str()), (0, "Not signed in.\n"));
}

#[test]
fn no_command_prints_a_secret() {
    let (origin, _seen) = server(NORMAL);
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    let mut prompt = Scripted::new(&[], &[EMAIL, PASSWORD]);
    let login_run = run_login(Some(&origin), &mut prompt, &store, dir.path());
    let forms_run = run_forms(&store, dir.path());
    let logout_run = run_logout(&store, dir.path());
    assert_eq!(login_run.code, 0);
    assert_eq!(forms_run.code, 0);
    assert!(forms_run.out.contains("Quarterly survey"));
    let secrets = [PASSWORD, TOKEN, &account().account_key, &account().verifier];
    for ran in [&login_run, &forms_run, &logout_run] {
        for secret in secrets {
            assert!(!ran.out.contains(secret) && !ran.err.contains(secret));
        }
    }
    // Failures must stay quiet too.
    let mut bad = Scripted::new(&[], &[EMAIL, PASSWORD]);
    let failed = run_login(Some("http://k.example"), &mut bad, &store, dir.path());
    let mut wrong = Scripted::new(&[], &[EMAIL, "not the password"]);
    let wrong_password = run_login(Some(&origin), &mut wrong, &store, dir.path());
    assert_eq!(wrong_password.code, 1);
    let port = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    let down = format!("http://127.0.0.1:{port}");
    let mut unreachable = Scripted::new(&[], &[EMAIL, PASSWORD]);
    let unreachable_server = run_login(Some(&down), &mut unreachable, &store, dir.path());
    assert_eq!(unreachable_server.code, 1);
    let mut unsaved = Scripted::new(&[], &[EMAIL, PASSWORD]);
    let keychain_failure = run_login(Some(&origin), &mut unsaved, &UnavailableStore, dir.path());
    assert_eq!(keychain_failure.code, 1);
    for ran in [
        &failed,
        &wrong_password,
        &unreachable_server,
        &keychain_failure,
    ] {
        for secret in secrets {
            assert!(!ran.out.contains(secret) && !ran.err.contains(secret));
        }
    }
}

#[test]
fn signing_in_as_another_address_leaves_only_the_new_session() {
    let (origin, seen) = server(NORMAL);
    let (other_origin, _) = server_for(other_account(), NORMAL);
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    let first = run_login(
        Some(&origin),
        &mut Scripted::new(&[], &[EMAIL, PASSWORD]),
        &store,
        dir.path(),
    );
    assert_eq!(first.code, 0, "{}", first.err);
    let second = run_login(
        Some(&other_origin),
        &mut Scripted::new(&[], &[OTHER_EMAIL, PASSWORD]),
        &store,
        dir.path(),
    );
    assert_eq!(second.code, 0, "{}", second.err);
    assert_eq!(store.len(), 1);
    assert!(stored(&store, &origin).is_none());
    assert!(store.load(&other_origin, OTHER_EMAIL).unwrap().is_some());
    let config = load_config(dir.path()).unwrap();
    assert_eq!(
        (config.server.as_str(), config.account.as_deref().unwrap()),
        (other_origin.as_str(), OTHER_EMAIL)
    );
    assert!(
        seen.lock()
            .unwrap()
            .iter()
            .any(|r| r.starts_with("POST /api/v1/auth/logout "))
    );
}

#[test]
fn signing_in_to_another_server_leaves_only_the_new_session() {
    let (first_origin, _) = server(NORMAL);
    let (second_origin, _) = server(NORMAL);
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    for origin in [&first_origin, &second_origin] {
        let ran = run_login(
            Some(origin),
            &mut Scripted::new(&[], &[EMAIL, PASSWORD]),
            &store,
            dir.path(),
        );
        assert_eq!(ran.code, 0, "{}", ran.err);
    }
    assert_eq!(store.len(), 1);
    assert!(stored(&store, &first_origin).is_none());
    assert!(stored(&store, &second_origin).is_some());
}

#[test]
fn signing_in_again_as_the_same_address_replaces_the_entry() {
    let (origin, _) = server(NORMAL);
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    for _ in 0..2 {
        let ran = run_login(
            Some(&origin),
            &mut Scripted::new(&[], &[EMAIL, PASSWORD]),
            &store,
            dir.path(),
        );
        assert_eq!(ran.code, 0, "{}", ran.err);
    }
    assert_eq!(store.len(), 1);
    assert!(stored(&store, &origin).is_some());
}

#[test]
fn a_failed_second_sign_in_leaves_the_first_session_alone() {
    let (origin, _) = server(NORMAL);
    let (other_origin, _) = server_for(other_account(), NORMAL);
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    let first = run_login(
        Some(&origin),
        &mut Scripted::new(&[], &[EMAIL, PASSWORD]),
        &store,
        dir.path(),
    );
    assert_eq!(first.code, 0, "{}", first.err);
    let failed = run_login(
        Some(&other_origin),
        &mut Scripted::new(&[], &[OTHER_EMAIL, "not the password"]),
        &store,
        dir.path(),
    );
    assert_eq!(failed.code, 1);
    let refused = run_login(
        Some("http://k.example"),
        &mut Scripted::new(&[], &[OTHER_EMAIL, PASSWORD]),
        &store,
        dir.path(),
    );
    assert_eq!(refused.code, 1);
    assert_eq!(store.len(), 1);
    assert!(stored(&store, &origin).is_some());
    let config = load_config(dir.path()).unwrap();
    assert_eq!(
        (config.server.as_str(), config.account.as_deref().unwrap()),
        (origin.as_str(), EMAIL)
    );
}

#[test]
fn forms_list_shows_the_date_the_api_really_sends() {
    let (origin, _) = server(NORMAL);
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    signed_in(&origin, &store, dir.path());
    let ran = run_forms(&store, dir.path());
    assert_eq!(ran.code, 0, "{}", ran.err);
    let line = ran.out.lines().find(|l| l.contains("Quarterly")).unwrap();
    assert!(line.ends_with("2026-03-04"), "{line}");
}

#[test]
fn forms_list_keeps_a_row_whose_date_is_unreadable() {
    let sharing = create_account_sharing_key(&account_key());
    let mut form = form_json("f1", "Odd date", None);
    form["created_at"] = json!({"unexpected": true});
    let (origin, _) = serve(move |request| {
        if request.starts_with("GET /api/v1/forms ") {
            http("200 OK", "", &envelope(json!({"forms": [form.clone()]})))
        } else {
            http(
                "200 OK",
                "",
                &envelope(json!({
                    "sharing_public_key": sharing.sharing_public_key,
                    "wrapped_sharing_private_key": sharing.wrapped_sharing_private_key,
                    "sharing_key_version": sharing.version,
                })),
            )
        }
    });
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    signed_in(&origin, &store, dir.path());
    let ran = run_forms(&store, dir.path());
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert!(ran.out.contains("Odd date"), "{}", ran.out);
}

#[test]
fn forms_list_still_lists_owned_forms_when_the_sharing_key_fetch_fails() {
    let form = form_json("f1", "Owned", None);
    let (origin, _) = serve(move |request| {
        if request.starts_with("GET /api/v1/forms ") {
            http("200 OK", "", &envelope(json!({"forms": [form.clone()]})))
        } else {
            http("500 Internal Server Error", "", &envelope(Value::Null))
        }
    });
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    signed_in(&origin, &store, dir.path());
    let ran = run_forms(&store, dir.path());
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert!(ran.out.contains("Owned"), "{}", ran.out);
}

#[test]
fn forms_list_wipes_the_session_when_only_the_sharing_key_fetch_is_refused() {
    let form = form_json("f1", "Owned", None);
    let (origin, _) = serve(move |request| {
        if request.starts_with("GET /api/v1/forms ") {
            http("200 OK", "", &envelope(json!({"forms": [form.clone()]})))
        } else {
            http("401 Unauthorized", "", &envelope(Value::Null))
        }
    });
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    signed_in(&origin, &store, dir.path());
    let ran = run_forms(&store, dir.path());
    assert_eq!(ran.code, 1);
    assert!(stored(&store, &origin).is_none());
}

#[test]
fn signing_in_again_presents_the_old_session_so_the_server_ends_it() {
    let (origin, seen) = server(NORMAL);
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    for _ in 0..2 {
        let ran = run_login(
            Some(&origin),
            &mut Scripted::new(&[], &[EMAIL, PASSWORD]),
            &store,
            dir.path(),
        );
        assert_eq!(ran.code, 0, "{}", ran.err);
    }
    let logins = requests_to(&seen, "POST /api/v1/auth/login ");
    assert_eq!(logins.len(), 2);
    assert!(!has_cookie(&logins[0], TOKEN), "nothing to present yet");
    assert!(has_cookie(&logins[1], TOKEN));
}

#[test]
fn the_second_factor_step_presents_the_old_session_too() {
    let (origin, seen) = server(Behaviour {
        totp: true,
        ..NORMAL
    });
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    signed_in(&origin, &store, dir.path());
    let ran = run_login(
        Some(&origin),
        &mut Scripted::new(&[CODE], &[EMAIL, PASSWORD]),
        &store,
        dir.path(),
    );
    assert_eq!(ran.code, 0, "{}", ran.err);
    let verify = requests_to(&seen, "POST /api/v1/auth/2fa/verify ");
    assert_eq!(verify.len(), 1);
    assert!(has_cookie(&verify[0], TOKEN));
    assert!(has_cookie(
        &requests_to(&seen, "POST /api/v1/auth/login ")[0],
        TOKEN
    ));
}

#[test]
fn a_new_session_is_ended_when_the_wrapper_does_not_open() {
    let (origin, seen) = server(Behaviour {
        wrapped_from_other_key: true,
        ..NORMAL
    });
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    let ran = run_login(
        Some(&origin),
        &mut Scripted::new(&[], &[EMAIL, PASSWORD]),
        &store,
        dir.path(),
    );
    assert_eq!(ran.code, 1);
    let logouts = requests_to(&seen, "POST /api/v1/auth/logout ");
    assert_eq!(logouts.len(), 1);
    assert!(has_cookie(&logouts[0], TOKEN));
}

#[test]
fn a_new_session_is_ended_when_the_keychain_save_fails() {
    let (origin, seen) = server(NORMAL);
    let dir = tempfile::tempdir().unwrap();
    let ran = run_login(
        Some(&origin),
        &mut Scripted::new(&[], &[EMAIL, PASSWORD]),
        &UnavailableStore,
        dir.path(),
    );
    assert_eq!(ran.code, 1);
    let logouts = requests_to(&seen, "POST /api/v1/auth/logout ");
    assert_eq!(logouts.len(), 1);
    assert!(has_cookie(&logouts[0], TOKEN));
}

#[test]
fn a_failed_config_save_ends_the_session_and_leaves_no_keychain_entry() {
    let (origin, seen) = server(NORMAL);
    let store = MemoryStore::default();
    // A regular file where the config directory should be, so saving fails.
    let holder = tempfile::tempdir().unwrap();
    let blocked = holder.path().join("not-a-directory");
    std::fs::write(&blocked, "x").unwrap();
    let ran = run_login(
        Some(&origin),
        &mut Scripted::new(&[], &[EMAIL, PASSWORD]),
        &store,
        &blocked,
    );
    assert_eq!(ran.code, 1);
    assert_eq!(ran.err, "Could not save krypta's settings.\n");
    assert!(store.is_empty());
    let logouts = requests_to(&seen, "POST /api/v1/auth/logout ");
    assert_eq!(logouts.len(), 1);
    assert!(has_cookie(&logouts[0], TOKEN));
}
