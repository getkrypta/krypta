//! The commands. Each returns the process exit code and writes only to
//! the writers it is given, so tests can read what a person would see.

mod forms_list;
mod import;
mod login;
mod logout;
mod signup;
pub mod update;

use std::io::Write;
use std::path::Path;

use krypta_core::SecretKey;

use crate::api::ApiError;
use crate::config::load_config;
use crate::store::{SecretStore, Session};

const NOT_SIGNED_IN: &str = "Not signed in. Run krypta login.";

/// Who the config says is signed in, with their stored session and account
/// key.
struct SignedIn {
    server: String,
    account: String,
    session: Session,
    account_key: SecretKey,
}

/// The signed-in account, or `None` after saying why there is none.
fn signed_in(store: &dyn SecretStore, config_dir: &Path, err: &mut dyn Write) -> Option<SignedIn> {
    let signed_in = load_config(config_dir).and_then(|c| Some((c.server, c.account?)));
    let Some((server, account)) = signed_in else {
        let _ = writeln!(err, "{NOT_SIGNED_IN}");
        return None;
    };
    let session = match store.load(&server, &account) {
        Ok(Some(session)) => session,
        Ok(None) => {
            let _ = writeln!(err, "{NOT_SIGNED_IN}");
            return None;
        }
        Err(e) => {
            let _ = writeln!(err, "{e}");
            return None;
        }
    };
    let Ok(account_key) = SecretKey::from_base64(&session.account_key) else {
        let _ = writeln!(err, "{NOT_SIGNED_IN}");
        return None;
    };
    Some(SignedIn {
        server,
        account,
        session,
        account_key,
    })
}

pub use forms_list::forms_list;
pub use import::import;
pub use login::login;
pub use logout::logout;
pub use signup::signup;
pub use update::update;

/// The sentence for a failed request. `Unauthorized` is worded for a session
/// that has ended; `login` words its own, because there the cause is the
/// credentials.
fn report(error: &ApiError, server: &str, err: &mut dyn Write) {
    let message = match error {
        ApiError::Unauthorized => "Your session has ended. Run krypta login.".to_string(),
        ApiError::RateLimited => "Too many attempts. Wait a while and try again.".to_string(),
        ApiError::Network => format!("Could not reach {server}."),
        ApiError::Server => "The server returned an unexpected reply.".to_string(),
    };
    let _ = writeln!(err, "{message}");
}
