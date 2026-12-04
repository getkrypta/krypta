//! `krypta update` against a local server standing in for GitHub and for the
//! installer's address, with an installer that records what it would run.

mod common;

use std::path::{Path, PathBuf};

use common::{http, serve};
use krypta_cli::commands::update;
use krypta_cli::commands::update::{Installer, Sources, install_root, parse_version};

#[derive(Default)]
struct Recording {
    runs: Vec<(String, String, PathBuf)>,
    succeed: bool,
}

impl Installer for Recording {
    fn run(&mut self, script: &str, tag: &str, install_dir: &Path) -> std::io::Result<bool> {
        self.runs.push((
            script.to_string(),
            tag.to_string(),
            install_dir.to_path_buf(),
        ));
        Ok(self.succeed)
    }
}

const SCRIPT: &str = "#!/usr/bin/env bash\necho installer\n";

/// GitHub's answer to /releases/latest for `latest`, and the installer.
fn github(latest: &'static str) -> (String, common::Requests) {
    serve(move |request| {
        if request.starts_with("GET /releases/latest ") {
            let location =
                format!("Location: https://github.com/getkrypta/krypta/releases/tag/{latest}\r\n");
            http("302 Found", &location, "")
        } else if request.starts_with("GET /install ") {
            http("200 OK", "", SCRIPT)
        } else {
            http("404 Not Found", "", "")
        }
    })
}

fn run(
    check: bool,
    current: &str,
    exe: &Path,
    origin: &str,
    installer: &mut Recording,
) -> (i32, String, String) {
    let releases = format!("{origin}/releases");
    let script = format!("{origin}/install");
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = update(
        check,
        current,
        exe,
        &Sources {
            releases: &releases,
            installer: &script,
        },
        installer,
        &mut out,
        &mut err,
    );
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

fn installed() -> PathBuf {
    PathBuf::from("/home/someone/.krypta/bin/krypta")
}

#[test]
fn an_up_to_date_binary_installs_nothing() {
    let (origin, requests) = github("v0.2.0");
    let mut installer = Recording::default();
    let (code, out, _) = run(false, "0.2.0", &installed(), &origin, &mut installer);
    assert_eq!(code, 0);
    assert!(out.contains("krypta 0.2.0 is the latest version."), "{out}");
    assert!(installer.runs.is_empty());
    // The installer is not even fetched.
    assert_eq!(requests.lock().unwrap().len(), 1);
}

#[test]
fn an_older_latest_release_never_downgrades() {
    let (origin, _) = github("v0.1.9");
    let mut installer = Recording::default();
    let (code, out, _) = run(false, "0.2.0", &installed(), &origin, &mut installer);
    assert_eq!(code, 0);
    assert!(out.contains("is the latest version"), "{out}");
    assert!(installer.runs.is_empty());
}

#[test]
fn check_only_reports_a_newer_release_and_installs_nothing() {
    let (origin, requests) = github("v0.10.0");
    let mut installer = Recording::default();
    let (code, out, _) = run(true, "0.9.3", &installed(), &origin, &mut installer);
    assert_eq!(code, 0);
    assert!(
        out.contains("krypta 0.10.0 is available (this is 0.9.3). Run: krypta update"),
        "{out}"
    );
    assert!(installer.runs.is_empty());
    assert_eq!(requests.lock().unwrap().len(), 1);
}

#[test]
fn a_newer_release_runs_the_installer_pinned_to_that_tag() {
    let (origin, _) = github("v0.3.0");
    let mut installer = Recording {
        succeed: true,
        ..Default::default()
    };
    let (code, out, err) = run(false, "0.2.0", &installed(), &origin, &mut installer);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("Updating krypta 0.2.0 to 0.3.0"), "{out}");
    assert!(out.contains("Updated krypta to 0.3.0."), "{out}");
    assert_eq!(installer.runs.len(), 1);
    let (script, tag, dir) = &installer.runs[0];
    assert_eq!(script, SCRIPT);
    assert_eq!(tag, "v0.3.0");
    assert_eq!(dir, Path::new("/home/someone/.krypta"));
}

#[test]
fn a_failed_installer_says_the_old_version_stays() {
    let (origin, _) = github("v0.3.0");
    let mut installer = Recording::default();
    let (code, _, err) = run(false, "0.2.0", &installed(), &origin, &mut installer);
    assert_eq!(code, 1);
    assert!(
        err.contains("The update did not finish, so krypta 0.2.0 is still installed."),
        "{err}"
    );
}

#[test]
fn a_copy_the_installer_did_not_place_is_left_alone() {
    let (origin, requests) = github("v0.3.0");
    let mut installer = Recording {
        succeed: true,
        ..Default::default()
    };
    for exe in [
        "/work/krypta/apps/cli/target/release/krypta",
        "/home/someone/.cargo/bin/krypta",
    ] {
        let (code, _, err) = run(false, "0.2.0", Path::new(exe), &origin, &mut installer);
        assert_eq!(code, 1);
        assert!(
            err.contains("which the installer did not put there"),
            "{err}"
        );
        assert!(err.contains(exe), "{err}");
    }
    assert!(installer.runs.is_empty());
    // Only the two release checks; the installer is never fetched.
    assert_eq!(requests.lock().unwrap().len(), 2);
}

#[test]
fn no_published_release_is_said_plainly() {
    let (origin, _) = serve(|_| http("404 Not Found", "", ""));
    let mut installer = Recording::default();
    let (code, _, err) = run(false, "0.2.0", &installed(), &origin, &mut installer);
    assert_eq!(code, 1);
    assert!(
        err.contains("No krypta release has been published yet."),
        "{err}"
    );
}

#[test]
fn a_tag_that_is_not_a_plain_version_is_refused() {
    for tag in [
        "v1.2.3;rm%20-rf",
        "v1.2.3-rc1",
        "v1.2",
        "latest",
        "v1.2.3.4",
    ] {
        let (origin, _) = serve(move |_| {
            let location =
                format!("Location: https://github.com/getkrypta/krypta/releases/tag/{tag}\r\n");
            http("302 Found", &location, "")
        });
        let mut installer = Recording {
            succeed: true,
            ..Default::default()
        };
        let (code, _, err) = run(false, "0.2.0", &installed(), &origin, &mut installer);
        assert_eq!(code, 1, "{tag}");
        assert!(
            err.contains("Could not check for a new version"),
            "{tag}: {err}"
        );
        assert!(installer.runs.is_empty(), "{tag}");
    }
}

#[test]
fn an_unreachable_server_is_reported() {
    let mut installer = Recording::default();
    let (code, _, err) = run(
        false,
        "0.2.0",
        &installed(),
        "http://127.0.0.1:9",
        &mut installer,
    );
    assert_eq!(code, 1);
    assert!(err.contains("Check your connection"), "{err}");
}

#[test]
fn versions_parse_strictly() {
    assert_eq!(parse_version("v0.2.0"), Some((0, 2, 0)));
    assert_eq!(parse_version("1.10.3"), Some((1, 10, 3)));
    for bad in [
        "",
        "v",
        "v1",
        "v1.2",
        "v1.2.3.4",
        "v1.2.x",
        "v1.2.3-rc1",
        "v+1.2.3",
        "v1..3",
    ] {
        assert_eq!(parse_version(bad), None, "{bad}");
    }
}

#[test]
fn the_install_root_is_the_folder_holding_bin() {
    assert_eq!(
        install_root(Path::new("/home/a/.krypta/bin/krypta")),
        Some(PathBuf::from("/home/a/.krypta"))
    );
    assert_eq!(install_root(Path::new("/x/target/release/krypta")), None);
    assert_eq!(install_root(Path::new("/home/a/.cargo/bin/krypta")), None);
}

/// The real installer runner: the script goes to bash on stdin, with the
/// pinned tag and the install folder in its environment and nothing else
/// changed.
#[cfg(unix)]
#[test]
fn the_system_installer_hands_bash_the_tag_and_folder() {
    use krypta_cli::commands::update::SystemInstaller;

    let dir = tempfile::tempdir().unwrap();
    let seen = dir.path().join("seen");
    let script = format!(
        "printf '%s %s' \"$KRYPTA_VERSION\" \"$KRYPTA_INSTALL\" > '{}'\n",
        seen.display()
    );
    let ok = SystemInstaller
        .run(&script, "v0.3.0", Path::new("/home/someone/.krypta"))
        .unwrap();
    assert!(ok);
    assert_eq!(
        std::fs::read_to_string(&seen).unwrap(),
        "v0.3.0 /home/someone/.krypta"
    );
    let failed = SystemInstaller
        .run("exit 3\n", "v0.3.0", dir.path())
        .unwrap();
    assert!(!failed);
}
