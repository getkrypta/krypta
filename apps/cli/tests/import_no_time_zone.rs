//! The import with a system time zone that cannot be read, in a binary of its
//! own: `TZ` names no zone and is set before anything in the process reads
//! the zone or the environment, and no other test thread exists to race it.

use krypta_cli::commands::import;
use krypta_cli::store::MemoryStore;
use serde_json::{Value, json};

mod common;
use common::import_fixture::{NEW_ID, envelope, signed_in};
use common::{http, serve};

#[test]
fn a_close_date_with_no_readable_zone_is_refused_and_nothing_is_created() {
    // SAFETY: this binary has a single test, so no other thread is running
    // when the variable changes.
    unsafe { std::env::set_var("TZ", "Not/A_Zone") };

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
    let posts = || {
        seen.lock()
            .unwrap()
            .iter()
            .filter(|r| r.starts_with("POST "))
            .count()
    };

    let (code, err) = run("---\ncloses: 2030-12-31 17:00\n---\n# Winter\n## Name\n");
    assert_eq!(code, 1);
    assert_eq!(
        err,
        "The system time zone could not be read, so the closing date in this file cannot be placed. Set the TZ environment variable and try again.\n"
    );
    assert_eq!(posts(), 0);

    // A file with no close date has nothing to place, and imports.
    let (code, err) = run("# Winter\n## Name\n");
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(posts(), 1);
}
