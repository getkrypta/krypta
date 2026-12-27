//! Creating a private account: its code goes to a file, and nowhere else.

use std::fs;
use std::path::Path;
use std::sync::Mutex;

use krypta_cli::commands::{forms_list, login, logout, signup};
use krypta_cli::config::{Config, load_config, save_config};
use krypta_cli::store::{MemoryStore, SecretStore, Session, StoreError};
use krypta_core::{
    SecretKey, derive_code_unlock_key, derive_code_verifier, solve_pow, unwrap_account_key,
};
use serde_json::{Value, json};

mod common;
use common::{Requests, Scripted, http, serve};

const USER_ID: &str = "3f9a1c2e-7b1d-4c55-9a2e-0d6f1b2c3d4e";
const LABEL: &str = "Private account 1b2c3d4e";
const TOKEN: &str = "tok-new-secret-session";
/// Sixteen zero bytes, and the smallest answer to them at `DIFFICULTY`.
const CHALLENGE: &str = "AAAAAAAAAAAAAAAAAAAAAA";
const DIFFICULTY: u32 = 2;

fn envelope(data: Value) -> String {
    json!({"success": true, "data": data, "error": null}).to_string()
}

fn refusal(code: &str) -> String {
    json!({"success": false, "data": null, "error": {"code": code, "message": "no"}}).to_string()
}

fn sent(request: &str) -> Value {
    let body = request.split("\r\n\r\n").nth(1).unwrap_or_default();
    serde_json::from_str(body).unwrap_or(Value::Null)
}

/// Answers each registration with the next of `replies`, the last one from
/// then on. `None` is success.
fn stub(replies: &[Option<(&'static str, &'static str)>]) -> (String, Requests) {
    let mut replies = replies.to_vec();
    replies.reverse();
    let replies = Mutex::new(replies);
    let account = Mutex::new(Value::Null);
    serve(move |request| {
        let cookie = format!("Set-Cookie: __Host-session={TOKEN}; Path=/; HttpOnly; Secure\r\n");
        let signed_in = |account: &Value| {
            let data =
                json!({"user_id": USER_ID, "wrapped_account_key": account["wrapped_account_key"]});
            http("200 OK", &cookie, &envelope(data))
        };
        let line = request.lines().next().unwrap_or_default();
        if line.starts_with("POST /api/v1/auth/code/challenge ") {
            let data = json!({
                "challenge": CHALLENGE, "difficulty": DIFFICULTY, "expires_in_seconds": 600,
            });
            http("200 OK", "", &envelope(data))
        } else if line.starts_with("POST /api/v1/auth/code/register ") {
            let mut replies = replies.lock().unwrap();
            let reply = if replies.len() > 1 {
                replies.pop().unwrap()
            } else {
                replies[0]
            };
            if let Some((status, code)) = reply {
                return http(status, "", &refusal(code));
            }
            let mut account = account.lock().unwrap();
            *account = sent(request);
            signed_in(&account)
        } else if line.starts_with("POST /api/v1/auth/code/login ") {
            let account = account.lock().unwrap();
            if sent(request)["code_verifier"] != account["code_verifier"] {
                return http("401 Unauthorized", "", &refusal("unauthorized"));
            }
            signed_in(&account)
        } else if line.starts_with("GET /api/v1/forms ") {
            http("200 OK", "", &envelope(json!({"forms": []})))
        } else {
            http("200 OK", "", &envelope(json!({})))
        }
    })
}

struct Ran {
    code: i32,
    out: String,
    err: String,
}

fn run(origin: &str, store: &dyn SecretStore, dir: &Path) -> Ran {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = signup(Some(origin), store, dir, &mut out, &mut err);
    Ran {
        code,
        out: String::from_utf8(out).unwrap(),
        err: String::from_utf8(err).unwrap(),
    }
}

fn code_in(file: &Path) -> String {
    let text = fs::read_to_string(file).unwrap();
    text.lines().nth(2).unwrap().to_string()
}

fn registrations(seen: &Requests) -> Vec<String> {
    let seen = seen.lock().unwrap();
    seen.iter()
        .filter(|r| r.starts_with("POST /api/v1/auth/code/register "))
        .cloned()
        .collect()
}

#[test]
fn an_account_is_made_and_its_code_is_only_in_the_file() {
    let (origin, seen) = stub(&[None]);
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    let ran = run(&origin, &store, dir.path());
    assert_eq!(ran.code, 0, "{}", ran.err);

    let file = dir.path().join("account-code.txt");
    assert!(ran.out.contains(&file.display().to_string()), "{}", ran.out);
    assert!(ran.out.contains(LABEL), "{}", ran.out);
    let code = code_in(&file);
    assert_eq!(code.len(), 39);

    let request = sent(&registrations(&seen)[0]);
    let answer = solve_pow(&[0; 16], DIFFICULTY, 0, 1000).unwrap().unwrap();
    assert_eq!(request["challenge"], CHALLENGE);
    assert_eq!(request["answer"], answer);
    assert_eq!(
        request["code_verifier"],
        derive_code_verifier(&code).unwrap()
    );

    // The code opens the very key the stored session holds.
    let session = store.load(&origin, LABEL).unwrap().unwrap();
    let opened = unwrap_account_key(
        request["wrapped_account_key"].as_str().unwrap(),
        &derive_code_unlock_key(&code).unwrap(),
    )
    .unwrap();
    assert_eq!(*opened.to_base64(), *session.account_key);
    assert!(SecretKey::from_base64(&session.account_key).is_ok());

    let settings = fs::read_to_string(dir.path().join("config.json")).unwrap();
    let requests = seen.lock().unwrap().join("\n");
    for place in [&ran.out, &ran.err, &settings, &requests] {
        for secret in [code.as_str(), &code.replace('-', "")] {
            assert!(!place.contains(secret));
        }
        assert!(!place.contains(session.account_key.as_str()));
    }
    assert!(!ran.out.contains(TOKEN) && !settings.contains(TOKEN));
}

#[cfg(unix)]
#[test]
fn only_the_user_can_read_the_file() {
    use std::os::unix::fs::PermissionsExt;
    let (origin, _) = stub(&[None]);
    let dir = tempfile::tempdir().unwrap();
    run(&origin, &MemoryStore::default(), dir.path());
    let file = fs::metadata(dir.path().join("account-code.txt")).unwrap();
    assert_eq!(file.permissions().mode() & 0o777, 0o600);
}

#[test]
fn the_new_account_works_at_once_and_its_code_signs_back_in() {
    let (origin, _) = stub(&[None]);
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    run(&origin, &store, dir.path());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    assert_eq!(forms_list(&store, dir.path(), &mut out, &mut err), 0);
    assert_eq!(logout(&store, dir.path(), &mut out, &mut err), 0);

    let code = code_in(&dir.path().join("account-code.txt"));
    let mut prompt = Scripted::new(&[], &[&code]);
    let status = login(
        Some(&origin),
        &mut prompt,
        &store,
        dir.path(),
        &mut out,
        &mut err,
    );
    assert_eq!(status, 0, "{}", String::from_utf8_lossy(&err));
}

#[test]
fn an_earlier_accounts_file_is_never_overwritten() {
    let (origin, _) = stub(&[None]);
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("account-code.txt"), "earlier").unwrap();
    let ran = run(&origin, &MemoryStore::default(), dir.path());
    assert!(ran.out.contains("account-code-2.txt"), "{}", ran.out);
    let earlier = fs::read_to_string(dir.path().join("account-code.txt")).unwrap();
    assert_eq!(earlier, "earlier");
}

#[test]
fn a_rejected_puzzle_is_solved_again_with_the_same_code() {
    let (origin, seen) = stub(&[Some(("400 Bad Request", "puzzle_rejected")), None]);
    let dir = tempfile::tempdir().unwrap();
    let ran = run(&origin, &MemoryStore::default(), dir.path());
    assert_eq!(ran.code, 0, "{}", ran.err);
    let sent: Vec<Value> = registrations(&seen).iter().map(|r| sent(r)).collect();
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0]["code_verifier"], sent[1]["code_verifier"]);
}

#[test]
fn a_refusal_leaves_no_file_and_no_session() {
    for (status, code, says) in [
        ("403 Forbidden", "code_accounts_disabled", "does not accept"),
        ("429 Too Many Requests", "rate_limited", "Too many attempts"),
        ("400 Bad Request", "puzzle_rejected", "Try again"),
    ] {
        let (origin, _) = stub(&[Some((status, code))]);
        let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
        let ran = run(&origin, &store, dir.path());
        assert_eq!(ran.code, 1);
        assert!(ran.err.contains(says), "{}", ran.err);
        assert!(!dir.path().join("account-code.txt").exists(), "{status}");
        assert!(load_config(dir.path()).is_none());
    }
}

#[test]
fn an_unclear_answer_keeps_the_code() {
    let (origin, _) = stub(&[Some(("502 Bad Gateway", "bad_gateway"))]);
    let dir = tempfile::tempdir().unwrap();
    let ran = run(&origin, &MemoryStore::default(), dir.path());
    assert_eq!(ran.code, 1);
    let file = dir.path().join("account-code.txt");
    assert!(ran.err.contains(&file.display().to_string()), "{}", ran.err);
    assert!(!ran.err.contains(&code_in(&file)));
}

#[test]
fn a_signed_in_account_is_not_replaced() {
    let (origin, seen) = stub(&[None]);
    let dir = tempfile::tempdir().unwrap();
    let config = Config {
        server: origin.clone(),
        account: Some("a@example.com".into()),
    };
    save_config(dir.path(), &config).unwrap();
    let ran = run(&origin, &MemoryStore::default(), dir.path());
    assert_eq!(ran.code, 1);
    assert!(ran.err.contains("krypta logout"), "{}", ran.err);
    assert!(seen.lock().unwrap().is_empty());
}

/// A keychain that is absent, or that can be read and not written.
struct BrokenStore {
    readable: bool,
}

impl SecretStore for BrokenStore {
    fn save(&self, _: &Session) -> Result<(), StoreError> {
        Err(StoreError::Unavailable)
    }
    fn load(&self, _: &str, _: &str) -> Result<Option<Session>, StoreError> {
        if self.readable {
            Ok(None)
        } else {
            Err(StoreError::Unavailable)
        }
    }
    fn delete(&self, _: &str, _: &str) -> Result<(), StoreError> {
        Ok(())
    }
}

#[test]
fn without_a_keychain_nothing_is_created() {
    let (origin, seen) = stub(&[None]);
    let dir = tempfile::tempdir().unwrap();
    let ran = run(&origin, &BrokenStore { readable: false }, dir.path());
    assert_eq!(ran.code, 1);
    assert!(seen.lock().unwrap().is_empty());
    assert!(!dir.path().join("account-code.txt").exists());
}

#[test]
fn a_session_that_cannot_be_kept_still_says_where_the_code_is() {
    let (origin, seen) = stub(&[None]);
    let dir = tempfile::tempdir().unwrap();
    let ran = run(&origin, &BrokenStore { readable: true }, dir.path());
    assert_eq!(ran.code, 1);
    assert!(ran.out.contains("account-code.txt"), "{}", ran.out);
    assert!(ran.out.contains("not signed in"), "{}", ran.out);
    assert!(load_config(dir.path()).is_none());
    let seen = seen.lock().unwrap();
    assert!(
        seen.iter()
            .any(|r| r.starts_with("POST /api/v1/auth/logout "))
    );
}
