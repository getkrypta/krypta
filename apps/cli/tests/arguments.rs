//! What the built binary says about arguments it does not take. Every case
//! stops before a command runs, so none reaches the real keychain.

use std::process::{Command, Output, Stdio};

const CODE: &str = "0123-4567-89AB-CDEF-GHJK-MNPQ-RSTV-WXYZ";

fn krypta(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_krypta"))
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

#[test]
fn a_code_given_as_an_argument_is_refused_and_never_repeated() {
    let assigned = format!("--code={CODE}");
    let option = format!("--{CODE}");
    let checked = format!("--check={CODE}");
    for args in [
        &["login", CODE][..],
        &["login", "--code", CODE],
        &["login", &assigned],
        &["login", &option],
        &["login", "--", CODE],
        &["login", "--server", "https://k.example", CODE],
        &["update", &checked],
        &["logout", CODE],
        &["forms", CODE],
        &[CODE],
    ] {
        let output = krypta(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        let err = String::from_utf8(output.stderr).unwrap();
        assert!(!err.contains("0123"), "{args:?}: {err}");
        assert!(err.contains("krypta login asks for it"), "{args:?}: {err}");
    }
}

#[test]
fn a_code_given_as_the_server_is_not_repeated() {
    // `login` refuses the address before it asks anything or opens a store.
    let output = krypta(&["login", "--server", CODE]);
    assert_eq!(output.status.code(), Some(1));
    let err = String::from_utf8(output.stderr).unwrap();
    assert!(!err.contains("0123"), "{err}");
}

#[test]
fn help_and_the_version_still_print() {
    for args in [&["--help"][..], &["login", "--help"], &["--version"]] {
        let output = krypta(args);
        assert_eq!(output.status.code(), Some(0), "{args:?}");
        assert!(!output.stdout.is_empty(), "{args:?}");
    }
    let bare = String::from_utf8(krypta(&[]).stderr).unwrap();
    assert!(bare.contains("Usage: krypta"), "{bare}");
}
