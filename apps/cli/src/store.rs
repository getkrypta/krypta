//! Where the signed-in session lives: the operating system's keychain. The
//! session holds the account key, so it never goes in a plain file.

use std::collections::HashMap;
use std::fmt;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

const SERVICE: &str = "krypta";

/// Deliberately has no `Debug` or `Display`: every field is either a bearer
/// credential or the account key. The account key is wiped when the session
/// is dropped.
#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct Session {
    pub server: String,
    /// The address, or for a private account its label ("Private account
    /// 1b2c3d4e"). Stored under the name entries have always used, so a session
    /// kept by an earlier version still loads.
    #[serde(rename = "email")]
    pub account: String,
    pub session_token: String,
    pub account_key: Zeroizing<String>,
}

#[derive(Debug)]
pub enum StoreError {
    Unavailable,
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("No system keychain is available, so krypta cannot stay signed in.")
    }
}

impl std::error::Error for StoreError {}

pub trait SecretStore {
    fn save(&self, session: &Session) -> Result<(), StoreError>;
    fn load(&self, server: &str, account: &str) -> Result<Option<Session>, StoreError>;
    fn delete(&self, server: &str, account: &str) -> Result<(), StoreError>;
}

/// Turns a stored value back into a session. A value that is not one (a
/// different version, a damaged entry) is `None`, which reads as signed out.
pub fn parse_session(raw: &str) -> Option<Session> {
    serde_json::from_str(raw).ok()
}

fn entry_name(server: &str, account: &str) -> String {
    format!("{account} {server}")
}

/// The operating system keychain, through the `keyring` crate.
pub struct KeychainStore;

impl KeychainStore {
    fn entry(server: &str, account: &str) -> Result<keyring::Entry, StoreError> {
        keyring::Entry::new(SERVICE, &entry_name(server, account))
            .map_err(|_| StoreError::Unavailable)
    }
}

impl SecretStore for KeychainStore {
    fn save(&self, session: &Session) -> Result<(), StoreError> {
        let raw = serde_json::to_string(session).map_err(|_| StoreError::Unavailable)?;
        Self::entry(&session.server, &session.account)?
            .set_password(&raw)
            .map_err(|_| StoreError::Unavailable)
    }

    fn load(&self, server: &str, account: &str) -> Result<Option<Session>, StoreError> {
        match Self::entry(server, account)?.get_password() {
            Ok(raw) => Ok(parse_session(&raw)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err(StoreError::Unavailable),
        }
    }

    fn delete(&self, server: &str, account: &str) -> Result<(), StoreError> {
        match Self::entry(server, account)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(StoreError::Unavailable),
        }
    }
}

/// An in-process store for tests of the commands, so they never touch the
/// real keychain.
#[derive(Default)]
pub struct MemoryStore {
    sessions: Mutex<HashMap<String, Session>>,
}

impl MemoryStore {
    /// How many sessions are held, so tests can assert there is only one.
    pub fn len(&self) -> usize {
        self.sessions.lock().map_or(0, |sessions| sessions.len())
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl SecretStore for MemoryStore {
    fn save(&self, session: &Session) -> Result<(), StoreError> {
        let mut sessions = self.sessions.lock().map_err(|_| StoreError::Unavailable)?;
        sessions.insert(
            entry_name(&session.server, &session.account),
            session.clone(),
        );
        Ok(())
    }

    fn load(&self, server: &str, account: &str) -> Result<Option<Session>, StoreError> {
        let sessions = self.sessions.lock().map_err(|_| StoreError::Unavailable)?;
        Ok(sessions.get(&entry_name(server, account)).cloned())
    }

    fn delete(&self, server: &str, account: &str) -> Result<(), StoreError> {
        let mut sessions = self.sessions.lock().map_err(|_| StoreError::Unavailable)?;
        sessions.remove(&entry_name(server, account));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> Session {
        Session {
            server: "https://k.example".into(),
            account: "a@b.example".into(),
            session_token: "tok".into(),
            account_key: Zeroizing::new("key".into()),
        }
    }

    #[test]
    fn memory_store_round_trips_and_deletes() {
        let store = MemoryStore::default();
        assert!(
            store
                .load("https://k.example", "a@b.example")
                .unwrap()
                .is_none()
        );
        store.save(&session()).unwrap();
        let loaded = store
            .load("https://k.example", "a@b.example")
            .unwrap()
            .unwrap();
        assert!(loaded == session());
        store.delete("https://k.example", "a@b.example").unwrap();
        assert!(
            store
                .load("https://k.example", "a@b.example")
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn an_entry_kept_by_an_earlier_version_still_loads() {
        let raw = r#"{"server":"https://k.example","email":"a@b.example","session_token":"tok","account_key":"key"}"#;
        assert!(parse_session(raw).unwrap() == session());
        assert_eq!(serde_json::to_string(&session()).unwrap(), raw);
        assert_eq!(
            entry_name("https://k.example", "a@b.example"),
            "a@b.example https://k.example"
        );
    }

    #[test]
    fn unparseable_stored_value_loads_as_none() {
        assert!(parse_session("not json").is_none());
        assert!(parse_session(r#"{"server":"s","email":"e"}"#).is_none());
    }
}
