use std::path::Path;

use krypta_cli::commands::import;
use krypta_cli::store::{MemoryStore, SecretStore};
use krypta_core::{SecretKey, decrypt_with_key};
use krypta_forms_core::FORM_MARKDOWN_MAX_BYTES;
use krypta_forms_core::{MemberGrant, open_member_grant};
use serde_json::{Value, json};

mod common;
use common::import_fixture::{EMAIL, NEW_ID, TOKEN, body_of, catalogue, envelope, signed_in};
use common::{Requests, http, serve};

const EXAMPLE: &str = include_str!("../../web/public/form-example.md");

/// Two problems, on lines 3 and 7, none of whose lines a message quotes.
const PROBLEMS: &str =
    "# Survey\n## Colour\ntype: colour picker\n## Size\ntype: multiple choice\n- Small\n- Small\n";

#[derive(Clone, Copy)]
struct Server {
    catalogue: bool,
    create_status: &'static str,
}

const NORMAL: Server = Server {
    catalogue: true,
    create_status: "200 OK",
};

fn server(behaviour: Server) -> (String, Requests) {
    serve(move |request| {
        let line = request.lines().next().unwrap_or_default();
        if line.starts_with("GET /fonts/catalog.json ") && behaviour.catalogue {
            http("200 OK", "", &catalogue())
        } else if line.starts_with("POST /api/v1/forms ") {
            if behaviour.create_status.is_empty() {
                // The request arrives and the reply is lost: the connection
                // closes with nothing written.
                return String::new();
            }
            let data = if behaviour.create_status == "200 OK" {
                json!({"id": NEW_ID})
            } else {
                Value::Null
            };
            http(behaviour.create_status, "", &envelope(data))
        } else {
            http("404 Not Found", "", &envelope(Value::Null))
        }
    })
}

fn creates(seen: &Requests) -> Vec<String> {
    seen.lock()
        .unwrap()
        .iter()
        .filter(|r| r.starts_with("POST /api/v1/forms "))
        .cloned()
        .collect()
}

struct Ran {
    code: i32,
    out: String,
    err: String,
}

fn run(file: &Path, store: &dyn SecretStore, dir: &Path) -> Ran {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = import(file, store, dir, &mut out, &mut err);
    Ran {
        code,
        out: String::from_utf8(out).unwrap(),
        err: String::from_utf8(err).unwrap(),
    }
}

/// Writes `bytes` to a file in a fresh directory and keeps the directory alive.
fn file(bytes: &[u8]) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("form.md");
    std::fs::write(&path, bytes).unwrap();
    (dir, path)
}

const CREATE_FIELDS: [&str; 12] = [
    "id",
    "title_ciphertext",
    "schema_ciphertext",
    "form_public_key",
    "wrapped_form_private_key",
    "wrapped_form_data_key",
    "allow_response_editing",
    "accepting_responses",
    "closes_at",
    "max_responses",
    "notify_on_response",
    "answer_key_ciphertext",
];

fn data_key_of(body: &Value, key: &SecretKey) -> SecretKey {
    let field = |name: &str| body[name].as_str().map(str::to_owned);
    let grant = MemberGrant {
        membership_state: "active".into(),
        key_scheme: Some("master_wrap_v1".into()),
        encrypted_form_data_key: field("wrapped_form_data_key"),
        encrypted_form_private_key: field("wrapped_form_private_key"),
        key_pin: None,
    };
    open_member_grant(&grant, key, None, body["id"].as_str().unwrap())
        .unwrap()
        .form_data_key
}

fn title_of(body: &Value, key: &SecretKey) -> String {
    let data_key = data_key_of(body, key);
    decrypt_with_key(body["title_ciphertext"].as_str().unwrap(), &data_key).unwrap()
}

#[test]
fn imports_the_example_file_and_prints_the_dashboard_link() {
    let (origin, seen) = server(NORMAL);
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    let key = signed_in(&origin, &store, dir.path());
    let (_keep, path) = file(EXAMPLE.as_bytes());

    let ran = run(&path, &store, dir.path());

    assert_eq!(ran.err, "");
    assert_eq!(ran.code, 0);
    assert_eq!(
        ran.out,
        format!("Created \"Event feedback\". Open it at {origin}/dashboard/{NEW_ID}\n")
    );
    let posts = creates(&seen);
    assert_eq!(posts.len(), 1);
    assert!(posts[0].contains(&format!("__Host-session={TOKEN}")));
    let body = body_of(&posts[0]);
    for field in CREATE_FIELDS {
        assert!(body.get(field).is_some(), "the request has no {field}");
    }
    assert_eq!(body["max_responses"], json!(200));
    assert!(
        body["closes_at"]
            .as_str()
            .unwrap()
            .starts_with("2030-12-31T")
    );
    assert_eq!(title_of(&body, &key), "Event feedback");
}

#[test]
fn a_leading_byte_order_mark_is_ignored() {
    let (origin, seen) = server(NORMAL);
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    let key = signed_in(&origin, &store, dir.path());
    let (_keep, path) = file(b"\xEF\xBB\xBF# Plain\n## Your name\n");

    let ran = run(&path, &store, dir.path());

    assert_eq!((ran.code, ran.err.as_str()), (0, ""));
    assert_eq!(title_of(&body_of(&creates(&seen)[0]), &key), "Plain");
}

#[test]
fn a_file_with_problems_creates_nothing_and_lists_them_all() {
    let (origin, seen) = server(NORMAL);
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    signed_in(&origin, &store, dir.path());
    let (_keep, path) = file(PROBLEMS.as_bytes());

    let ran = run(&path, &store, dir.path());

    assert_eq!(ran.code, 1);
    assert_eq!(ran.out, "");
    assert_eq!(
        ran.err,
        "line 3: \"colour picker\" is not a question type. Use one listed in the format guide, such as \"short text\" or \"multiple choice\".\n\
         line 7: The choice \"Small\" appears twice in this question. Remove one, or change its text.\n"
    );
    assert!(creates(&seen).is_empty());
}

#[test]
fn a_font_with_no_catalogue_is_a_problem_not_a_crash() {
    let (origin, seen) = server(Server {
        catalogue: false,
        ..NORMAL
    });
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    signed_in(&origin, &store, dir.path());
    let (_keep, path) = file(b"---\nheader-font: Inter\n---\n# Fonts\n## Your name\n");

    let ran = run(&path, &store, dir.path());

    assert_eq!(ran.code, 1);
    assert_eq!(
        ran.err,
        "line 2: The list of fonts could not be loaded, so font and style settings cannot be checked. Try again, or remove those lines.\n"
    );
    assert!(creates(&seen).is_empty());
}

#[test]
fn a_file_over_the_limit_is_refused_before_parsing() {
    let (origin, seen) = server(NORMAL);
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    signed_in(&origin, &store, dir.path());
    let mut big = b"# Big\n## Question\n".to_vec();
    big.resize(FORM_MARKDOWN_MAX_BYTES + 1, b'\n');
    let (_keep, path) = file(&big);

    let ran = run(&path, &store, dir.path());

    assert_eq!(ran.code, 1);
    assert_eq!(
        ran.err,
        "This file is larger than 100 KB, which is more than a form file needs. Check that you picked the right file.\n"
    );
    // Not even the font catalogue was asked for.
    assert!(seen.lock().unwrap().is_empty());

    // Exactly the limit is not too large.
    big.truncate(FORM_MARKDOWN_MAX_BYTES);
    let (_keep, path) = file(&big);
    assert_eq!(run(&path, &store, dir.path()).code, 0);
}

#[test]
fn a_binary_file_is_refused_as_not_text() {
    let (origin, seen) = server(NORMAL);
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    signed_in(&origin, &store, dir.path());
    let (_keep, path) = file(b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\xff\xfe");

    let ran = run(&path, &store, dir.path());

    assert_eq!(ran.code, 1);
    assert_eq!(
        ran.err,
        "This file can't be read as UTF-8 text. Save the markdown file the form is written in as plain text with UTF-8 encoding, then pick it again.\n"
    );
    assert!(seen.lock().unwrap().is_empty());
}

#[test]
fn a_file_that_cannot_be_read_says_so() {
    let (origin, seen) = server(NORMAL);
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    signed_in(&origin, &store, dir.path());
    let missing = dir.path().join("missing.md");

    let ran = run(&missing, &store, dir.path());

    assert_eq!(ran.code, 1);
    assert_eq!(ran.err, format!("Could not read {}.\n", missing.display()));
    assert!(seen.lock().unwrap().is_empty());
}

#[test]
fn a_title_with_control_characters_is_sanitised() {
    let (origin, _seen) = server(NORMAL);
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    signed_in(&origin, &store, dir.path());
    let (_keep, path) = file("# Bad\u{1b}[31m title\u{202e}x\n## Your name\n".as_bytes());

    let ran = run(&path, &store, dir.path());

    assert_eq!(ran.code, 0, "{}", ran.err);
    assert_eq!(
        ran.out,
        format!("Created \"Bad[31m titlex\". Open it at {origin}/dashboard/{NEW_ID}\n")
    );
}

#[test]
fn signed_out_says_to_log_in() {
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    let (_keep, path) = file(EXAMPLE.as_bytes());

    let ran = run(&path, &store, dir.path());

    assert_eq!(ran.code, 1);
    assert_eq!(ran.out, "");
    assert_eq!(ran.err, "Not signed in. Run krypta login.\n");
}

#[test]
fn a_401_ends_the_session() {
    let (origin, _seen) = server(Server {
        create_status: "401 Unauthorized",
        ..NORMAL
    });
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    signed_in(&origin, &store, dir.path());
    let (_keep, path) = file(EXAMPLE.as_bytes());

    let ran = run(&path, &store, dir.path());

    assert_eq!(ran.code, 1);
    assert_eq!(ran.err, "Your session has ended. Run krypta login.\n");
    assert!(store.load(&origin, EMAIL).unwrap().is_none());
}

#[test]
fn a_create_over_the_limit_prints_the_webs_limit_sentence() {
    // The API answers a create over the plan's form limit or the daily cap
    // with 429 `rate_limited`, as `reserve_form_slot` does.
    let (origin, seen) = server(Server {
        create_status: "429 Too Many Requests",
        ..NORMAL
    });
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    signed_in(&origin, &store, dir.path());
    let (_keep, path) = file(EXAMPLE.as_bytes());

    let ran = run(&path, &store, dir.path());

    assert_eq!(ran.code, 1);
    assert_eq!(
        ran.err,
        "This account is at its limit of open forms. Close another form, then publish this one.\n"
    );
    assert_eq!(creates(&seen).len(), 1);
    // A refusal is not an ended session.
    assert!(store.load(&origin, EMAIL).unwrap().is_some());
}

#[test]
fn a_lost_reply_to_the_create_says_the_form_may_exist() {
    let (origin, seen) = server(Server {
        create_status: "",
        ..NORMAL
    });
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    signed_in(&origin, &store, dir.path());
    let (_keep, path) = file(EXAMPLE.as_bytes());

    let ran = run(&path, &store, dir.path());

    assert_eq!(ran.code, 1);
    assert_eq!(
        ran.err,
        format!(
            "Could not reach {origin}.\nIf the server received the request before the connection failed, the form may already exist: check krypta forms list before trying again.\n"
        )
    );
    assert_eq!(creates(&seen).len(), 1);
}

#[test]
fn the_font_catalogue_is_fetched_without_the_session_cookie() {
    let (origin, seen) = server(NORMAL);
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    signed_in(&origin, &store, dir.path());
    let (_keep, path) = file(EXAMPLE.as_bytes());

    assert_eq!(run(&path, &store, dir.path()).code, 0);

    let seen = seen.lock().unwrap();
    let catalogue: Vec<&String> = seen
        .iter()
        .filter(|r| r.starts_with("GET /fonts/catalog.json "))
        .collect();
    assert_eq!(catalogue.len(), 1);
    let headers = &catalogue[0][..catalogue[0].find("\r\n\r\n").unwrap()];
    assert!(
        !headers
            .lines()
            .any(|line| line.to_ascii_lowercase().starts_with("cookie:")),
        "the catalogue request carries a cookie: {headers}"
    );
    assert!(!catalogue[0].contains(TOKEN));
}

/// Two problems, whose messages quote the values `colour picker` and `Small`
/// as the web's do, beside lines no message would ever quote.
const QUOTED_PROBLEMS: &str = "# Quarterly planning\n\
    Notes about the zebra-crossing quartermaster.\n\
    ## Which secret project are you on?\n\
    type: colour picker\n\
    ## Size\n\
    type: multiple choice\n\
    - Small\n\
    - Small\n";

/// Problem messages may quote the values they are about (`{value}`, `{key}`,
/// `{font}`), as the web's do. Beyond those and the title in the success line,
/// nothing from the file is printed, and no key, token, ciphertext or request
/// or response body is printed at all.
#[test]
fn no_output_contains_file_content_or_secrets() {
    let (origin, seen) = server(NORMAL);
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    let key = signed_in(&origin, &store, dir.path());

    let (_keep, path) = file(QUOTED_PROBLEMS.as_bytes());
    let refused = run(&path, &store, dir.path());
    assert_eq!(refused.out, "");
    // Exactly the two messages: the quoted values are all of the file it holds.
    assert_eq!(
        refused.err,
        "line 4: \"colour picker\" is not a question type. Use one listed in the format guide, such as \"short text\" or \"multiple choice\".\n\
         line 8: The choice \"Small\" appears twice in this question. Remove one, or change its text.\n"
    );
    for line in [
        "Quarterly planning",
        "zebra-crossing quartermaster",
        "Which secret project are you on?",
    ] {
        assert!(!refused.err.contains(line), "printed {line}");
    }

    let (_keep, path) = file(EXAMPLE.as_bytes());
    let created = run(&path, &store, dir.path());
    assert_eq!(created.err, "");
    assert_eq!(
        created.out,
        format!("Created \"Event feedback\". Open it at {origin}/dashboard/{NEW_ID}\n")
    );
    // Every line but the title, which the success line names on purpose.
    for line in EXAMPLE.lines().map(str::trim) {
        if line.len() > 4 && line != "# Event feedback" {
            assert!(
                !created.out.contains(line),
                "printed a line of the file: {line}"
            );
        }
    }

    let printed = [refused.out, refused.err, created.out, created.err].concat();
    let request = creates(&seen).remove(0);
    let request_body = request.split("\r\n\r\n").nth(1).unwrap().to_string();
    let body = body_of(&request);
    let data_key = data_key_of(&body, &key);
    let mut secrets = vec![
        TOKEN.to_string(),
        key.to_base64().to_string(),
        data_key.to_base64().to_string(),
        request_body,
        envelope(json!({"id": NEW_ID})),
        catalogue(),
    ];
    for field in CREATE_FIELDS {
        if let Some(text) = body[field].as_str() {
            secrets.push(text.to_string());
        }
    }
    for secret in secrets {
        assert!(!printed.contains(&secret), "printed a secret or a body");
    }
}
