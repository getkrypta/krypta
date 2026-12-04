//! The one import test that needs the system time zone, in a binary of its
//! own: `TZ` is set before anything in the process reads the zone or the
//! environment, and no other test thread exists to race the change.

use krypta_cli::commands::import;
use krypta_cli::store::MemoryStore;
use serde_json::{Value, json};

mod common;
use common::import_fixture::{NEW_ID, body_of, envelope, signed_in};
use common::{http, serve};

#[test]
fn a_skipped_local_time_is_refused() {
    // SAFETY: this binary has a single test, so no other thread is running
    // when the variable changes.
    unsafe { std::env::set_var("TZ", "America/New_York") };

    let (origin, seen) = serve(|request| {
        if request.starts_with("POST /api/v1/forms ") {
            http("200 OK", "", &envelope(json!({"id": NEW_ID})))
        } else {
            http("404 Not Found", "", &envelope(Value::Null))
        }
    });
    let (store, dir) = (MemoryStore::default(), tempfile::tempdir().unwrap());
    signed_in(&origin, &store, dir.path());
    let files = tempfile::tempdir().unwrap();
    let run = |source: &str| {
        let path = files.path().join("form.md");
        std::fs::write(&path, source).unwrap();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = import(&path, &store, dir.path(), &mut out, &mut err);
        (code, String::from_utf8(err).unwrap())
    };

    // 2:30 on 10 March 2030 never happens in New York: the clock goes from
    // 1:59 to 3:00.
    let (code, err) = run("---\ncloses: 2030-03-10 02:30\n---\n# Spring\n## Name\n");
    assert_eq!(code, 1);
    assert_eq!(
        err,
        "line 2: \"2030-03-10 02:30\" is not a date that exists. Write it as YYYY-MM-DD, or YYYY-MM-DD HH:MM for a time, like 2030-12-31 17:00.\n"
    );
    let posts = || -> Vec<String> {
        let seen = seen.lock().unwrap();
        seen.iter()
            .filter(|r| r.starts_with("POST "))
            .cloned()
            .collect()
    };
    assert!(posts().is_empty());

    // 1:30 on 3 November 2030 happens twice; the first, still on daylight
    // time, is the one a browser's `new Date()` picks.
    let (code, err) = run("---\ncloses: 2030-11-03 01:30\n---\n# Autumn\n## Name\n");
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(
        body_of(&posts()[0])["closes_at"],
        json!("2030-11-03T05:30:00.000Z")
    );
}
