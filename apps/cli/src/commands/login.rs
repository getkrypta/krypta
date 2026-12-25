use std::io::{self, Write};
use std::path::Path;

use krypta_core::{
    canonical_email, derive_auth_verifier, derive_unlock_key, derive_vault_salt, unwrap_account_key,
};
use zeroize::Zeroizing;

use super::report;
use crate::api::{ApiClient, ApiError, LoginOutcome};
use crate::config::{Config, clear_config, load_config, resolve_server, save_config};
use crate::prompt::Prompt;
use crate::server::parse_server;
use crate::store::{SecretStore, Session};

/// What a failed prompt says. Only the terminal refusal has words of its own;
/// anything else is not worth passing on.
fn prompt_failed(error: &io::Error, err: &mut dyn Write) -> i32 {
    let message = if error.kind() == io::ErrorKind::Unsupported {
        error.to_string()
    } else {
        "Could not read your answer.".to_string()
    };
    let _ = writeln!(err, "{message}");
    1
}

pub fn login(
    server_flag: Option<&str>,
    prompt: &mut dyn Prompt,
    store: &dyn SecretStore,
    config_dir: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let requested = resolve_server(server_flag, load_config(config_dir).as_ref());
    let server = match parse_server(&requested) {
        Ok(server) => server,
        Err(message) => {
            let _ = writeln!(err, "{message}");
            return 1;
        }
    };

    let email = match prompt.line("Email: ") {
        Ok(email) => canonical_email(&email),
        Err(e) => return prompt_failed(&e, err),
    };
    let password = match prompt.secret("Password: ") {
        Ok(password) => Zeroizing::new(password),
        Err(e) => return prompt_failed(&e, err),
    };
    let Ok(unlock_key) = derive_unlock_key(&password, &derive_vault_salt(&email)) else {
        let _ = writeln!(err, "Wrong email or password.");
        return 1;
    };
    drop(password);
    let verifier = derive_auth_verifier(&unlock_key);

    // Presenting the session this address already has on this server makes the
    // server end it as it signs in, so the old token is not left alive.
    let presented = signed_in_account(config_dir)
        .filter(|(old_server, old_email)| *old_server == server && *old_email == email)
        .and_then(|(old_server, old_email)| store.load(&old_server, &old_email).ok().flatten())
        .map(|old| old.session_token);
    let client = ApiClient::new(&server, presented);
    let outcome = match client.login(&email, &verifier) {
        Ok(outcome) => outcome,
        Err(ApiError::Unauthorized) => {
            let _ = writeln!(err, "Wrong email or password.");
            return 1;
        }
        Err(e) => {
            report(&e, &server, err);
            return 1;
        }
    };

    let (session_token, wrapped_account_key) = match outcome {
        LoginOutcome::SignedIn {
            session_token,
            wrapped_account_key,
        } => (session_token, wrapped_account_key),
        LoginOutcome::TotpRequired { pending_token } => {
            let code = match prompt.line("Two-factor code: ") {
                Ok(code) => Zeroizing::new(code.trim().to_string()),
                Err(e) => return prompt_failed(&e, err),
            };
            // The pending token is single use: a rejected code means starting
            // over, so there is no second attempt here.
            match client.verify_totp(&pending_token, &code) {
                Ok(LoginOutcome::SignedIn {
                    session_token,
                    wrapped_account_key,
                }) => (session_token, wrapped_account_key),
                Ok(LoginOutcome::TotpRequired { .. }) => {
                    report(&ApiError::Server, &server, err);
                    return 1;
                }
                Err(ApiError::Unauthorized) => {
                    let _ = writeln!(err, "That code was not accepted. Run krypta login again.");
                    return 1;
                }
                Err(e) => {
                    report(&e, &server, err);
                    return 1;
                }
            }
        }
    };

    // From here the server holds a session this client may fail to keep, so
    // each local failure ends it again.
    let abandon = |token: &str| {
        let _ = ApiClient::new(&server, Some(token.to_string())).logout();
    };
    let Ok(account_key) = unwrap_account_key(&wrapped_account_key, &unlock_key) else {
        abandon(&session_token);
        let _ = writeln!(
            err,
            "The server's reply could not be opened with this password."
        );
        return 1;
    };

    let session = Session {
        server: server.clone(),
        account: email.clone(),
        session_token,
        account_key: Zeroizing::new(account_key.to_base64().to_string()),
    };
    // At most one session is stored, and it is the one the config names. The
    // previous one is read before the config is overwritten.
    let previous = signed_in_account(config_dir)
        .filter(|(old_server, old_email)| *old_server != server || *old_email != email);
    if let Err(e) = store.save(&session) {
        abandon(&session.session_token);
        let _ = writeln!(err, "{e}");
        return 1;
    }
    let config = Config {
        server: server.clone(),
        account: Some(email.clone()),
    };
    if save_config(config_dir, &config).is_err() {
        // A keychain entry nothing points at could never be signed out, and
        // clearing the config leaves the previous account's entry unpointed too.
        let _ = store.delete(&server, &email);
        abandon(&session.session_token);
        if let Some((old_server, old_email)) = &previous {
            retire(old_server, old_email, store);
        }
        clear_config(config_dir);
        let _ = writeln!(err, "Could not save krypta's settings.");
        return 1;
    }
    if let Some((old_server, old_email)) = &previous {
        retire(old_server, old_email, store);
    }
    let _ = writeln!(out, "Signed in as {email} on {server}.");
    0
}

/// Ends a session this sign-in replaces: the server is told as a courtesy and
/// whatever it answers, the keychain entry goes.
fn retire(server: &str, email: &str, store: &dyn SecretStore) {
    if let Ok(Some(session)) = store.load(server, email) {
        let _ = ApiClient::new(server, Some(session.session_token)).logout();
    }
    let _ = store.delete(server, email);
}

/// The server and account the config says are signed in, if any.
fn signed_in_account(config_dir: &Path) -> Option<(String, String)> {
    let config = load_config(config_dir)?;
    Some((config.server, config.account?))
}
