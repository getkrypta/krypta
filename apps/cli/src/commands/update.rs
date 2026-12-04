//! `krypta update`: checks the newest release and, if it is newer than this
//! binary, runs the same installer a person runs by hand
//! (`apps/web/public/install`, `install.ps1`), pinned to that release. There
//! is one installer, so the asset names, the checksum check and the install
//! folder live in one place and cannot drift from this command.
//!
//! The newest release is read from the redirect GitHub answers
//! `/releases/latest` with, which names its tag. The redirect is read, never
//! followed, and the tag must be a plain `vX.Y.Z` before it goes anywhere near
//! the installer's environment.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use ureq::Agent;

use crate::server::use_environment_proxy;

pub const RELEASES: &str = "https://github.com/getkrypta/krypta/releases";
#[cfg(not(windows))]
pub const INSTALLER: &str = "https://getkrypta.com/install";
#[cfg(windows)]
pub const INSTALLER: &str = "https://getkrypta.com/install.ps1";
#[cfg(not(windows))]
const INSTALL_COMMAND: &str = "curl -fsSL https://getkrypta.com/install | bash";
#[cfg(windows)]
const INSTALL_COMMAND: &str = "powershell -c \"irm https://getkrypta.com/install.ps1 | iex\"";

/// Where the release list and the installer are fetched from. Production
/// passes `RELEASES` and `INSTALLER`; tests pass a local server.
pub struct Sources<'a> {
    pub releases: &'a str,
    pub installer: &'a str,
}

/// Runs the installer script for `tag`, installing under `install_dir` (the
/// folder that holds `bin`). Returns whether it finished successfully. A
/// trait so the tests can check what would run without running a shell.
pub trait Installer {
    fn run(&mut self, script: &str, tag: &str, install_dir: &Path) -> std::io::Result<bool>;
}

/// The real one: bash on macOS and Linux, PowerShell on Windows, with the
/// installer's own output going straight to the terminal.
pub struct SystemInstaller;

impl Installer for SystemInstaller {
    #[cfg(not(windows))]
    fn run(&mut self, script: &str, tag: &str, install_dir: &Path) -> std::io::Result<bool> {
        let mut child = Command::new("bash")
            .env("KRYPTA_VERSION", tag)
            .env("KRYPTA_INSTALL", install_dir)
            .stdin(Stdio::piped())
            .spawn()?;
        child
            .stdin
            .take()
            .expect("stdin is piped")
            .write_all(script.as_bytes())?;
        Ok(child.wait()?.success())
    }

    #[cfg(windows)]
    fn run(&mut self, script: &str, tag: &str, install_dir: &Path) -> std::io::Result<bool> {
        // PowerShell reads a script from stdin a line at a time and trips on
        // multi-line blocks, so it runs from a file instead.
        let dir = std::env::temp_dir().join(format!("krypta-update-{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        let file = dir.join("install.ps1");
        std::fs::write(&file, script)?;
        let status = Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(&file)
            .env("KRYPTA_VERSION", tag)
            .env("KRYPTA_INSTALL", install_dir)
            .stdin(Stdio::null())
            .status();
        let _ = std::fs::remove_dir_all(&dir);
        Ok(status?.success())
    }
}

/// `krypta update`, or `krypta update --check` when `check_only`. `current` is
/// this binary's version and `exe` its path.
pub fn update(
    check_only: bool,
    current: &str,
    exe: &Path,
    sources: &Sources,
    installer: &mut dyn Installer,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let Some(current_version) = parse_version(current) else {
        let _ = writeln!(
            err,
            "This build has no release version, so it cannot update itself."
        );
        return 1;
    };
    let latest = match latest_tag(&agent_for(sources.releases), sources.releases) {
        Ok(tag) => tag,
        Err(Latest::NoRelease) => {
            let _ = writeln!(err, "No krypta release has been published yet.");
            return 1;
        }
        Err(Latest::Unreadable) => {
            let _ = writeln!(
                err,
                "Could not check for a new version. Check your connection and try again."
            );
            return 1;
        }
    };
    let latest_version = parse_version(&latest).expect("latest_tag returns a parsed tag");
    let latest_plain = &latest[1..];

    if latest_version <= current_version {
        let _ = writeln!(out, "krypta {current} is the latest version.");
        return 0;
    }
    if check_only {
        let _ = writeln!(
            out,
            "krypta {latest_plain} is available (this is {current}). Run: krypta update"
        );
        return 0;
    }

    let Some(install_dir) = install_root(exe) else {
        let _ = writeln!(
            err,
            "krypta {latest_plain} is available, but this copy is at {}, which the installer \
             did not put there. Update it the way you installed it, or install the release \
             with: {INSTALL_COMMAND}",
            exe.display()
        );
        return 1;
    };

    let script = match fetch_installer(&agent_for(sources.installer), sources.installer) {
        Some(script) => script,
        None => {
            let _ = writeln!(
                err,
                "Could not download the installer. Check your connection and try again."
            );
            return 1;
        }
    };

    let _ = writeln!(out, "Updating krypta {current} to {latest_plain}");
    let _ = out.flush();
    let moved = set_aside(exe);
    let finished = installer
        .run(&script, &latest, &install_dir)
        .unwrap_or(false);
    if finished {
        let _ = writeln!(out, "Updated krypta to {latest_plain}.");
        0
    } else {
        restore(exe, moved);
        let _ = writeln!(
            err,
            "The update did not finish, so krypta {current} is still installed."
        );
        1
    }
}

enum Latest {
    NoRelease,
    Unreadable,
}

/// Statuses are read here, redirects are never followed (the release check
/// reads one rather than going where it points), and no request may hang.
fn agent_for(url: &str) -> Agent {
    let mut builder = Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(30)));
    if !use_environment_proxy(url) {
        builder = builder.proxy(None);
    }
    builder.build().into()
}

/// The newest release's tag, from the `Location` of GitHub's redirect.
fn latest_tag(agent: &Agent, releases: &str) -> Result<String, Latest> {
    let url = format!("{}/latest", releases.trim_end_matches('/'));
    let response = agent.get(&url).call().map_err(|_| Latest::Unreadable)?;
    let status = response.status().as_u16();
    if status == 404 {
        return Err(Latest::NoRelease);
    }
    if !(300..400).contains(&status) {
        return Err(Latest::Unreadable);
    }
    let location = response
        .headers()
        .get("location")
        .and_then(|value| value.to_str().ok())
        .ok_or(Latest::Unreadable)?;
    // A repository with no published release redirects to the list itself.
    let Some((_, tag)) = location.trim_end_matches('/').rsplit_once("/tag/") else {
        return Err(Latest::NoRelease);
    };
    parse_version(tag).ok_or(Latest::Unreadable)?;
    Ok(tag.to_string())
}

/// `vX.Y.Z` (or `X.Y.Z`) as three numbers, and nothing else: no suffix, no
/// sign, no other character, since a tag that passes goes into the
/// installer's environment and into the download URL it builds.
pub fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
    let text = text.strip_prefix('v').unwrap_or(text);
    let mut parts = text.split('.');
    let mut next = || -> Option<u64> {
        let part = parts.next()?;
        if part.is_empty() || part.len() > 9 || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        part.parse().ok()
    };
    let version = (next()?, next()?, next()?);
    parts.next().is_none().then_some(version)
}

/// The folder the installer installed into: the binary must be
/// `<root>/bin/krypta`, which is where the installer puts it. A binary built
/// in `target/`, or installed by cargo into `~/.cargo/bin`, is not the
/// installer's to replace.
pub fn install_root(exe: &Path) -> Option<PathBuf> {
    let bin = exe.parent()?;
    if bin.file_name()? != "bin" {
        return None;
    }
    let root = bin.parent()?;
    if root.file_name()? == ".cargo" {
        return None;
    }
    Some(root.to_path_buf())
}

fn fetch_installer(agent: &Agent, url: &str) -> Option<String> {
    let mut response = agent.get(url).call().ok()?;
    if response.status().as_u16() != 200 {
        return None;
    }
    let script = response.body_mut().read_to_string().ok()?;
    (!script.trim().is_empty()).then_some(script)
}

/// Windows will not overwrite a running program, but it will rename one, so
/// the running binary steps aside for the new one and is put back if the
/// installer fails. Elsewhere a running binary can be replaced in place.
#[cfg(windows)]
fn set_aside(exe: &Path) -> Option<PathBuf> {
    let old = exe.with_extension("exe.old");
    let _ = std::fs::remove_file(&old);
    std::fs::rename(exe, &old).ok().map(|_| old)
}

#[cfg(not(windows))]
fn set_aside(_exe: &Path) -> Option<PathBuf> {
    None
}

fn restore(exe: &Path, moved: Option<PathBuf>) {
    if let Some(old) = moved
        && !exe.exists()
    {
        let _ = std::fs::rename(old, exe);
    }
}
