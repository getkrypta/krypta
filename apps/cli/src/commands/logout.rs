use std::io::Write;
use std::path::Path;

use crate::api::ApiClient;
use crate::config::{forget_account, load_config};
use crate::store::SecretStore;

pub fn logout(
    store: &dyn SecretStore,
    config_dir: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let signed_in = load_config(config_dir).and_then(|c| Some((c.server, c.account?)));
    let Some((server, account)) = signed_in else {
        let _ = writeln!(out, "Not signed in.");
        return 0;
    };
    // Ending the session on the server is a courtesy: whatever it answers, the
    // local copies go.
    if let Ok(Some(session)) = store.load(&server, &account) {
        let _ = ApiClient::new(&server, Some(session.session_token)).logout();
    }
    if let Err(e) = store.delete(&server, &account) {
        // Keep the account so a second `logout` can find the entry again.
        let _ = writeln!(err, "{e}");
        return 1;
    }
    // The server is not a secret and is remembered for the next sign-in.
    forget_account(config_dir, &server);
    let _ = writeln!(out, "Signed out.");
    0
}
