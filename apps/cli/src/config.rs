//! The non-secret facts the CLI remembers between runs: which server it talks
//! to, and which account the keychain entry belongs to while signed in.

use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

const FILE: &str = "config.json";

/// Where `krypta login` signs in when no `--server` was ever given.
pub const DEFAULT_SERVER: &str = "https://getkrypta.com";

#[derive(Serialize, Deserialize)]
pub struct Config {
    pub server: String,
    /// The signed-in address, or a private account's label. Absent after
    /// signing out, which forgets the account and keeps the server. Stored
    /// under the name the file has always used.
    #[serde(default, rename = "email")]
    pub account: Option<String>,
}

/// The server a sign-in should use: the one asked for, else the one
/// remembered, else the default.
pub fn resolve_server(flag: Option<&str>, saved: Option<&Config>) -> String {
    match (flag, saved) {
        (Some(flag), _) => flag.to_string(),
        (None, Some(config)) => config.server.clone(),
        (None, None) => DEFAULT_SERVER.to_string(),
    }
}

/// `None` when the file is missing or unreadable as a config, so a damaged
/// file reads as "not signed in, default server" rather than as an error.
pub fn load_config(dir: &Path) -> Option<Config> {
    let raw = std::fs::read_to_string(dir.join(FILE)).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn save_config(dir: &Path, config: &Config) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let raw = serde_json::to_string(config).map_err(std::io::Error::other)?;
    std::fs::write(dir.join(FILE), raw)
}

pub fn clear_config(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(FILE));
}

/// Forgets the signed-in account and keeps the server, so the next sign-in
/// goes to the same place without being told again.
pub fn forget_account(dir: &Path, server: &str) {
    let kept = Config {
        server: server.to_string(),
        account: None,
    };
    if save_config(dir, &kept).is_err() {
        // A config still naming an account whose entry is gone would read as
        // signed out anyway; removing it is the tidier failure.
        clear_config(dir);
    }
}

/// The per-user configuration directory. Without a home directory the
/// platform offers no location, so fall back to a hidden folder in the working
/// directory rather than failing.
pub fn config_dir() -> PathBuf {
    ProjectDirs::from("", "", "krypta")
        .map(|dirs| dirs.config_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from(".krypta"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_round_trips_and_missing_or_corrupt_file_is_none() {
        let dir = tempfile::tempdir().unwrap();
        assert!(load_config(dir.path()).is_none());
        let config = Config {
            server: "https://k.example".into(),
            account: Some("a@b.example".into()),
        };
        save_config(dir.path(), &config).unwrap();
        let loaded = load_config(dir.path()).unwrap();
        assert_eq!(loaded.server, config.server);
        assert_eq!(loaded.account, config.account);
        std::fs::write(dir.path().join("config.json"), "garbage").unwrap();
        assert!(load_config(dir.path()).is_none());
        save_config(dir.path(), &config).unwrap();
        clear_config(dir.path());
        assert!(load_config(dir.path()).is_none());
    }

    #[test]
    fn forgetting_the_account_keeps_the_server() {
        let dir = tempfile::tempdir().unwrap();
        let config = Config {
            server: "https://k.example".into(),
            account: Some("a@b.example".into()),
        };
        save_config(dir.path(), &config).unwrap();
        forget_account(dir.path(), &config.server);
        let loaded = load_config(dir.path()).unwrap();
        assert_eq!(loaded.server, "https://k.example");
        assert!(loaded.account.is_none());
    }

    #[test]
    fn a_config_written_by_an_earlier_version_still_names_the_account() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("config.json"),
            r#"{"server":"https://k.example","email":"a@b.example"}"#,
        )
        .unwrap();
        let loaded = load_config(dir.path()).unwrap();
        assert_eq!(loaded.account.as_deref(), Some("a@b.example"));
    }

    #[test]
    fn a_config_written_without_an_address_still_loads() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("config.json"),
            r#"{"server":"https://k.example"}"#,
        )
        .unwrap();
        let loaded = load_config(dir.path()).unwrap();
        assert_eq!(loaded.server, "https://k.example");
        assert!(loaded.account.is_none());
    }

    #[test]
    fn the_server_is_the_flag_then_the_remembered_one_then_the_default() {
        let saved = Config {
            server: "https://saved.example".into(),
            account: None,
        };
        assert_eq!(
            resolve_server(Some("https://flag.example"), Some(&saved)),
            "https://flag.example"
        );
        assert_eq!(resolve_server(None, Some(&saved)), "https://saved.example");
        assert_eq!(resolve_server(None, None), "https://getkrypta.com");
        assert_eq!(DEFAULT_SERVER, "https://getkrypta.com");
    }
}
