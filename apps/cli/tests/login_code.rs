//! Signing in to a private account, with its account code. The code goes only
//! in the scripted hidden answers, so a login that asked for it visibly would
//! run out of script and fail.

use std::path::Path;

use krypta_cli::commands::{forms_list, login, logout};
use krypta_cli::config::{Config, load_config, save_config};
use krypta_cli::store::{MemoryStore, SecretStore, Session, StoreError};
use krypta_core::{
    derive_code_unlock_key, derive_code_verifier, generate_account_key, wrap_account_key,
};
use serde_json::{Value, json};

mod common;
use common::{Requests, Scripted, http, serve};

/// Holds a 0 and a 1, the two digits people write as letters.
const CODE: &str = "0123-4567-89AB-CDEF-GHJK-MNPQ-RSTV-WXYZ";
const OTHER_CODE: &str = "ZYXW-VTSR-QPNM-KJHG-FEDC-BA98-7654-3210";
const USER_ID: &str = "3f9a1c2e-7b1d-4c55-9a2e-0d6f1b2c3d4e";
const LABEL: &str = "Private account 1b2c3d4e";
const TOKEN: &str = "tok-new-secret-session";
const OLD_TOKEN: &str = "tok-old-secret-session";
const PENDING: &str = "pend-secret-handle";
const TOTP: &str = "123456";
const IDENTITY: &str = "Account code or email (hidden as you type): ";
const SECOND_FACTOR: &str = "Two-factor code (hidden as you type): ";
const MALFORMED: &str = "That is not an email address or an account code.\n";

#[derive(Clone, Copy)]
struct Behaviour {
    totp: bool,
    unopenable: bool,
    user_id: &'static str,
    login_status: Option<&'static str>,
}

const NORMAL: Behaviour = Behaviour {
    totp: false,
    unopenable: false,
    user_id: USER_ID,
    login_status: None,
};

struct Stub {
    origin: String,
    seen: Requests,
    account_key: String,
}

fn envelope(data: Value) -> String {
    json!({"success": true, "data": data, "error": null}).to_string()
}

fn sent(request: &str) -> Value {
    let body = request.split("\r\n\r\n").nth(1).unwrap_or_default();
    serde_json::from_str(body).unwrap_or(Value::Null)
}

fn stub(behaviour: Behaviour) -> Stub {
    let account_key = generate_account_key();
    let opens_with = if behaviour.unopenable {
        OTHER_CODE
    } else {
        CODE
    };
    let wrapped = wrap_account_key(&account_key, &derive_code_unlock_key(opens_with).unwrap());
    let verifier = derive_code_verifier(CODE).unwrap();
    let cookie = format!("Set-Cookie: __Host-session={TOKEN}; Path=/; HttpOnly; Secure\r\n");
    let signed_in = envelope(json!({
        "user_id": behaviour.user_id, "wrapped_account_key": wrapped,
    }));
    let (origin, seen) = serve(move |request| {
        let refused = || http("401 Unauthorized", "", &envelope(Value::Null));
        let line = request.lines().next().unwrap_or_default();
        let sent = sent(request);
        if line.starts_with("POST /api/v1/auth/code/login ") {
            if let Some(status) = behaviour.login_status {
                return http(status, "", &envelope(Value::Null));
            }
            if sent != json!({"code_verifier": verifier}) {
                return refused();
            }
            if behaviour.totp {
                let data = json!({"totp_required": true, "pending_token": PENDING});
                return http("200 OK", "", &envelope(data));
            }
            http("200 OK", &cookie, &signed_in)
        } else if line.starts_with("POST /api/v1/auth/2fa/verify ") {
            if sent != json!({"pending_token": PENDING, "code": TOTP}) {
                return refused();
            }
            http("200 OK", &cookie, &signed_in)
        } else if line.starts_with("GET /api/v1/forms ") {
            http("200 OK", "", &envelope(json!({"forms": []})))
        } else if line.starts_with("GET /api/v1/account/sharing-key ")
            || line.starts_with("POST /api/v1/auth/logout ")
        {
            http("200 OK", "", &envelope(json!({})))
        } else {
            http("404 Not Found", "", &envelope(Value::Null))
        }
    });
    Stub {
        origin,
        seen,
        account_key: account_key.to_base64().to_string(),
    }
}

struct Ran {
    code: i32,
    out: String,
    err: String,
}

fn ran(command: impl FnOnce(&mut Vec<u8>, &mut Vec<u8>) -> i32) -> Ran {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = command(&mut out, &mut err);
    Ran {
        code,
        out: String::from_utf8(out).unwrap(),
        err: String::from_utf8(err).unwrap(),
    }
}

fn run_login(origin: &str, prompt: &mut Scripted, store: &dyn SecretStore, dir: &Path) -> Ran {
    ran(|out, err| login(Some(origin), prompt, store, dir, out, err))
}

fn sign_in(origin: &str, code: &str, store: &dyn SecretStore, dir: &Path) -> Ran {
    run_login(origin, &mut Scripted::new(&[], &[code]), store, dir)
}

/// A session an earlier sign-in left behind.
fn keep_session(origin: &str, account: &str, store: &MemoryStore, dir: &Path) {
    store
        .save(&Session {
            server: origin.into(),
            account: account.into(),
            session_token: OLD_TOKEN.into(),
            account_key: generate_account_key().to_base64(),
        })
        .unwrap();
    let config = Config {
        server: origin.into(),
        account: Some(account.into()),
    };
    save_config(dir, &config).unwrap();
}

fn requests_to(seen: &Requests, line_start: &str) -> Vec<String> {
    let seen = seen.lock().unwrap();
    seen.iter()
        .filter(|r| r.starts_with(line_start))
        .cloned()
        .collect()
}

fn has_cookie(request: &str, token: &str) -> bool {
    request
        .to_ascii_lowercase()
        .contains(&format!("cookie: __host-session={token}"))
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
fn a_code_signs_in_and_every_command_finds_the_account() {
    let stub = stub(NORMAL);
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    let mut prompt = Scripted::new(&[], &[CODE]);
    let signed_in = run_login(&stub.origin, &mut prompt, &store, dir.path());
    assert_eq!(signed_in.code, 0, "{}", signed_in.err);
    assert_eq!(
        signed_in.out,
        format!("Signed in as {LABEL} on {}.\n", stub.origin)
    );
    assert_eq!(prompt.asked, [IDENTITY], "a code has no password");
    let session = store.load(&stub.origin, LABEL).unwrap().unwrap();
    assert_eq!(session.session_token, TOKEN);
    assert_eq!(*session.account_key, stub.account_key);
    let config = load_config(dir.path()).unwrap();
    assert_eq!(config.account.as_deref(), Some(LABEL));

    let listed = ran(|out, err| forms_list(&store, dir.path(), out, err));
    assert_eq!((listed.code, listed.out.as_str()), (0, "No forms yet.\n"));
    let signed_out = ran(|out, err| logout(&store, dir.path(), out, err));
    assert_eq!(
        (signed_out.code, signed_out.out.as_str()),
        (0, "Signed out.\n")
    );
    assert!(store.is_empty());
    assert!(load_config(dir.path()).unwrap().account.is_none());
}

#[test]
fn a_code_typed_the_way_people_type_it_signs_in() {
    let stub = stub(NORMAL);
    for typed in [
        "0123456789ABCDEFGHJKMNPQRSTVWXYZ",
        "0123-4567-89ab-cdef-ghjk-mnpq-rstv-wxyz",
        "  0123 4567 89AB CDEF GHJK MNPQ RSTV WXYZ ",
        "O123-4567-89AB-CDEF-GHJK-MNPQ-RSTV-WXYZ",
        "ol23 4567 89ab cdef ghjk mnpq rstv wxyz",
    ] {
        let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
        let ran = sign_in(&stub.origin, typed, &store, dir.path());
        assert_eq!(ran.code, 0, "{typed}: {}", ran.err);
    }
}

#[test]
fn a_code_and_a_second_factor_sign_in() {
    let stub = stub(Behaviour {
        totp: true,
        ..NORMAL
    });
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    let mut prompt = Scripted::new(&[], &[CODE, TOTP]);
    let ran = run_login(&stub.origin, &mut prompt, &store, dir.path());
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert_eq!(prompt.asked, [IDENTITY, SECOND_FACTOR]);
    assert!(store.load(&stub.origin, LABEL).unwrap().is_some());
}

#[test]
fn the_account_code_typed_as_the_second_factor_is_not_sent() {
    let missing_one = &CODE[..CODE.len() - 1];
    let one_extra = format!("{CODE}7");
    let twice = format!("{CODE}{CODE}");
    for answer in [CODE, missing_one, &one_extra, &twice] {
        let stub = stub(Behaviour {
            totp: true,
            ..NORMAL
        });
        let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
        let mut prompt = Scripted::new(&[], &[CODE, answer]);
        let ran = run_login(&stub.origin, &mut prompt, &store, dir.path());
        assert_eq!(
            (ran.code, ran.err.as_str()),
            (1, "That code was not accepted. Run krypta login again.\n")
        );
        assert!(requests_to(&stub.seen, "POST /api/v1/auth/2fa/verify ").is_empty());
        assert!(store.is_empty());
    }
}

#[test]
fn a_two_factor_recovery_code_is_sent() {
    let stub = stub(Behaviour {
        totp: true,
        ..NORMAL
    });
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    let mut prompt = Scripted::new(&[], &[CODE, "ABCDE-FGH23"]);
    run_login(&stub.origin, &mut prompt, &store, dir.path());
    let sent = requests_to(&stub.seen, "POST /api/v1/auth/2fa/verify ");
    assert_eq!(sent.len(), 1);
    assert!(sent[0].contains("ABCDE-FGH23"));
}

#[test]
fn a_rejected_second_factor_leaves_the_earlier_session_alone() {
    let stub = stub(Behaviour {
        totp: true,
        ..NORMAL
    });
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    keep_session(&stub.origin, LABEL, &store, dir.path());
    let mut prompt = Scripted::new(&[], &[CODE, "000000"]);
    let ran = run_login(&stub.origin, &mut prompt, &store, dir.path());
    assert_eq!(ran.code, 1);
    assert_eq!(
        ran.err,
        "That code was not accepted. Run krypta login again.\n"
    );
    let kept = store.load(&stub.origin, LABEL).unwrap().unwrap();
    assert_eq!(kept.session_token, OLD_TOKEN);
    assert!(
        stub.seen
            .lock()
            .unwrap()
            .iter()
            .all(|r| !has_cookie(r, OLD_TOKEN))
    );
}

#[test]
fn a_wrong_code_stores_nothing() {
    let stub = stub(NORMAL);
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    let ran = sign_in(&stub.origin, OTHER_CODE, &store, dir.path());
    assert_eq!(
        (ran.code, ran.err.as_str()),
        (1, "That account code was not accepted.\n")
    );
    assert!(store.is_empty());
    assert!(load_config(dir.path()).is_none());
}

#[test]
fn a_malformed_code_is_refused_before_any_request() {
    let stub = stub(NORMAL);
    for typed in [
        "",
        "0123-4567",
        "0123-4567-89AB-CDEF-GHJK-MNPQ-RSTV-WXYZ-0",
        // U is not in the alphabet, and neither is anything accented.
        "U123-4567-89AB-CDEF-GHJK-MNPQ-RSTV-WXYZ",
        "É123-4567-89AB-CDEF-GHJK-MNPQ-RSTV-WXYZ",
        // Shift held down on the 2: this must not go out as an address.
        "01@3-4567-89AB-CDEF-GHJK-MNPQ-RSTV-WXYZ",
    ] {
        let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
        let mut prompt = Scripted::new(&[], &[typed]);
        let ran = run_login(&stub.origin, &mut prompt, &store, dir.path());
        assert_eq!((ran.code, ran.err.as_str()), (1, MALFORMED), "{typed}");
        assert_eq!(prompt.asked, [IDENTITY], "{typed}");
        assert!(store.is_empty());
    }
    assert!(stub.seen.lock().unwrap().is_empty());
}

#[test]
fn signing_in_again_ends_the_session_it_replaces() {
    let stub = stub(NORMAL);
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    keep_session(&stub.origin, LABEL, &store, dir.path());
    let ran = sign_in(&stub.origin, CODE, &store, dir.path());
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert_eq!(store.len(), 1);
    let kept = store.load(&stub.origin, LABEL).unwrap().unwrap();
    assert_eq!(kept.session_token, TOKEN);
    // Whose code it is is not known until the server answers, so the old
    // session is not shown to it with the login.
    let logins = requests_to(&stub.seen, "POST /api/v1/auth/code/login ");
    assert!(!has_cookie(&logins[0], OLD_TOKEN));
    let logouts = requests_to(&stub.seen, "POST /api/v1/auth/logout ");
    assert_eq!(logouts.len(), 1);
    assert!(has_cookie(&logouts[0], OLD_TOKEN));
}

#[test]
fn a_code_replaces_an_email_accounts_session() {
    let stub = stub(NORMAL);
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    keep_session(&stub.origin, "test@example.com", &store, dir.path());
    let ran = sign_in(&stub.origin, CODE, &store, dir.path());
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert_eq!(store.len(), 1);
    assert!(store.load(&stub.origin, LABEL).unwrap().is_some());
    let logouts = requests_to(&stub.seen, "POST /api/v1/auth/logout ");
    assert_eq!(logouts.len(), 1);
    assert!(has_cookie(&logouts[0], OLD_TOKEN));
}

#[test]
fn a_reply_that_names_no_account_ends_the_new_session() {
    for user_id in ["", "u", "\u{1b}[2J\u{1b}[2J", "ééééé-not-an-id"] {
        let stub = stub(Behaviour { user_id, ..NORMAL });
        let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
        let ran = sign_in(&stub.origin, CODE, &store, dir.path());
        assert_eq!(
            (ran.code, ran.err.as_str()),
            (1, "The server returned an unexpected reply.\n")
        );
        assert!(store.is_empty());
        let logouts = requests_to(&stub.seen, "POST /api/v1/auth/logout ");
        assert!(has_cookie(&logouts[0], TOKEN));
    }
}

#[test]
fn the_code_is_in_no_output_request_or_stored_value() {
    let unlock_key = derive_code_unlock_key(CODE).unwrap().to_base64();
    let verifier = derive_code_verifier(CODE).unwrap();
    let normalized = CODE.replace('-', "");
    // Slices as well, so a message quoting part of the code is caught.
    let code_forms = [
        CODE,
        &normalized,
        "01234567",
        "0123-4567",
        "RSTVWXYZ",
        "RSTV-WXYZ",
    ];
    let check = |what: &str, text: &str| {
        let upper = text.to_uppercase();
        for form in code_forms {
            assert!(!upper.contains(form), "{what} holds the code");
        }
        assert!(!text.contains(unlock_key.as_str()), "{what} holds the key");
    };
    let down = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        format!("http://{}", listener.local_addr().unwrap())
    };
    let changed = |change: fn(&mut Behaviour)| {
        let mut behaviour = NORMAL;
        change(&mut behaviour);
        stub(behaviour)
    };
    let stubs = [
        (stub(NORMAL), TOTP, 0),
        (changed(|b| b.totp = true), TOTP, 0),
        (changed(|b| b.totp = true), "000000", 1),
        (changed(|b| b.unopenable = true), TOTP, 1),
        (
            changed(|b| b.login_status = Some("400 Bad Request")),
            TOTP,
            1,
        ),
        (
            changed(|b| b.login_status = Some("401 Unauthorized")),
            TOTP,
            1,
        ),
        (
            changed(|b| b.login_status = Some("429 Too Many Requests")),
            TOTP,
            1,
        ),
    ];
    let store = MemoryStore::default();
    for (stub, totp, expected) in &stubs {
        let dir = tempfile::tempdir().unwrap();
        let mut prompt = Scripted::new(&[], &[CODE, totp]);
        let ran = run_login(&stub.origin, &mut prompt, &store, dir.path());
        assert_eq!(ran.code, *expected, "{}", ran.err);
        for text in [&ran.out, &ran.err, &prompt.asked.concat()] {
            check("output", text);
            for secret in [&verifier, TOKEN, PENDING, &stub.account_key] {
                assert!(!text.contains(secret));
            }
        }
        for request in stub.seen.lock().unwrap().iter() {
            check("a request", request);
        }
        if let Ok(config) = std::fs::read_to_string(dir.path().join("config.json")) {
            check("the settings file", &config);
        }
        if let Some(session) = store.load(&stub.origin, LABEL).unwrap() {
            let raw = serde_json::to_string(&session).unwrap();
            check("the keychain entry", &raw);
            assert!(!raw.contains(&verifier));
        }
    }

    let dir = tempfile::tempdir().unwrap();
    let malformed = format!("{CODE}-0");
    for ran in [
        sign_in(&stubs[0].0.origin, CODE, &UnavailableStore, dir.path()),
        sign_in(&stubs[0].0.origin, &malformed, &store, dir.path()),
        sign_in(&down, CODE, &store, dir.path()),
        sign_in("http://k.example", CODE, &store, dir.path()),
    ] {
        assert_eq!(ran.code, 1);
        check("output", &ran.out);
        check("output", &ran.err);
    }
}
