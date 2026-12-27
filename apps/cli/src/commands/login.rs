use std::io::{self, Write};
use std::path::Path;

use krypta_core::{
    canonical_email, derive_auth_verifier, derive_code_unlock_key, derive_code_verifier,
    derive_unlock_key, derive_vault_salt, normalize_account_code, unwrap_account_key,
};
use zeroize::Zeroizing;

use super::report;
use crate::api::{ApiClient, ApiError, LoginOutcome};
use crate::config::{Config, clear_config, load_config, resolve_server, save_config};
use crate::forms::sanitize;
use crate::prompt::Prompt;
use crate::server::parse_server;
use crate::store::{SecretStore, Session};

/// Asked hidden, because an account code is a whole credential and this is
/// where a person with one types it. Only a prompt that hides everything can
/// promise that no code is ever shown; an address is shown back in the
/// password question, where a typing mistake can be seen.
const IDENTITY: &str = "Account code or email (hidden as you type): ";

const SECOND_FACTOR_REFUSED: &str = "That code was not accepted. Run krypta login again.";

enum Identity {
    Email(String),
    /// The 32 characters, without their grouping.
    Code(Zeroizing<String>),
}

/// Tells an address from an account code, or `None` for neither.
///
/// Anything as long as a code and without a dot is held to be one, so a code
/// with a slip in it, such as `@` for a shifted 2, is refused here rather than
/// sent and shown as an address.
fn identify(answer: &str) -> Option<Identity> {
    if let Ok(code) = normalize_account_code(answer).map(Zeroizing::new) {
        // The core checks the length alone. It has already folded I, L and O.
        if code
            .chars()
            .all(|c| c.is_ascii_digit() || (c.is_ascii_uppercase() && c != 'U'))
        {
            return Some(Identity::Code(code));
        }
        if !answer.contains('.') {
            return None;
        }
    }
    answer
        .contains('@')
        .then(|| Identity::Email(canonical_email(answer)))
}

/// Whether an answer has the shape of a two-factor code (six digits) or a
/// two-factor recovery code (ten letters and digits, in two groups).
fn is_second_factor(answer: &str) -> bool {
    let typed = || answer.chars().filter(|c| !c.is_whitespace() && *c != '-');
    match typed().count() {
        6 => typed().all(|c| c.is_ascii_digit()),
        10 => typed().all(|c| c.is_ascii_alphanumeric()),
        _ => false,
    }
}

/// What the server and the web app call a private account: the end of its
/// id, which is neither secret nor a way in. `None` for an id that is not one,
/// since this goes to the terminal and names the keychain entry.
pub(super) fn private_account_label(user_id: &str) -> Option<String> {
    let end = user_id.get(user_id.len().checked_sub(8)?..)?;
    end.chars()
        .all(|c| c.is_ascii_hexdigit())
        .then(|| format!("Private account {end}"))
}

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

    let answer = match prompt.secret(IDENTITY) {
        Ok(answer) => Zeroizing::new(answer),
        Err(e) => return prompt_failed(&e, err),
    };
    let Some(identity) = identify(&answer) else {
        let _ = writeln!(err, "That is not an email address or an account code.");
        return 1;
    };
    drop(answer);
    // `email` is `None` from here on for a private account.
    let (email, unlock_key, verifier, refused, unopened) = match identity {
        Identity::Email(email) => {
            let refused = "Wrong email or password.";
            let label = format!("Password for {}: ", sanitize(&email));
            let password = match prompt.secret(&label) {
                Ok(password) => Zeroizing::new(password),
                Err(e) => return prompt_failed(&e, err),
            };
            let Ok(unlock_key) = derive_unlock_key(&password, &derive_vault_salt(&email)) else {
                let _ = writeln!(err, "{refused}");
                return 1;
            };
            let verifier = derive_auth_verifier(&unlock_key);
            let unopened = "The server's reply could not be opened with this password.";
            (Some(email), unlock_key, verifier, refused, unopened)
        }
        Identity::Code(code) => {
            let refused = "That account code was not accepted.";
            let (Ok(unlock_key), Ok(verifier)) =
                (derive_code_unlock_key(&code), derive_code_verifier(&code))
            else {
                let _ = writeln!(err, "{refused}");
                return 1;
            };
            let unopened = "The server's reply could not be opened with this account code.";
            (None, unlock_key, verifier, refused, unopened)
        }
    };

    // Presenting the session this address already has on this server makes the
    // server end it as it signs in, so the old token is not left alive. With a
    // code, whose account it is comes only with the reply, and showing the
    // server another account's session beside it would link the two.
    let presented = signed_in_account(config_dir)
        .filter(|(old_server, old)| *old_server == server && Some(old) == email.as_ref())
        .and_then(|(old_server, old)| store.load(&old_server, &old).ok().flatten())
        .map(|old| old.session_token);
    let client = ApiClient::new(&server, presented);
    let reply = match &email {
        Some(email) => client.login(email, &verifier),
        None => client.login_with_code(&verifier),
    };
    let outcome = match reply {
        Ok(outcome) => outcome,
        Err(ApiError::Unauthorized) => {
            let _ = writeln!(err, "{refused}");
            return 1;
        }
        Err(e) => {
            report(&e, &server, err);
            return 1;
        }
    };

    let (session_token, wrapped_account_key, user_id) = match outcome {
        LoginOutcome::SignedIn {
            session_token,
            wrapped_account_key,
            user_id,
        } => (session_token, wrapped_account_key, user_id),
        LoginOutcome::TotpRequired { pending_token } => {
            // Just after the account code, a question for another code invites
            // the same one again, so this is hidden as well.
            let answer = match &email {
                Some(_) => prompt.line("Two-factor code: "),
                None => prompt.secret("Two-factor code (hidden as you type): "),
            };
            let code = match answer.map(Zeroizing::new) {
                Ok(answer) => Zeroizing::new(answer.trim().to_string()),
                Err(e) => return prompt_failed(&e, err),
            };
            // Anything else is likely the account code, perhaps mistyped, which
            // must not reach the server.
            if email.is_none() && !is_second_factor(&code) {
                let _ = writeln!(err, "{SECOND_FACTOR_REFUSED}");
                return 1;
            }
            // The pending token is single use: a rejected code means starting
            // over, so there is no second attempt here.
            match client.verify_totp(&pending_token, &code) {
                Ok(LoginOutcome::SignedIn {
                    session_token,
                    wrapped_account_key,
                    user_id,
                }) => (session_token, wrapped_account_key, user_id),
                Ok(LoginOutcome::TotpRequired { .. }) => {
                    report(&ApiError::Server, &server, err);
                    return 1;
                }
                Err(ApiError::Unauthorized) => {
                    let _ = writeln!(err, "{SECOND_FACTOR_REFUSED}");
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
        let _ = writeln!(err, "{unopened}");
        return 1;
    };
    // By code, the session this one replaces was not presented, so it is still
    // alive on the server and is ended once the new one is safely kept.
    let by_code = email.is_none();
    let Some(account) = email.or_else(|| user_id.as_deref().and_then(private_account_label)) else {
        abandon(&session_token);
        report(&ApiError::Server, &server, err);
        return 1;
    };
    let replaced = by_code
        .then(|| store.load(&server, &account).ok().flatten())
        .flatten();

    let session = Session {
        server: server.clone(),
        account: account.clone(),
        session_token,
        account_key: Zeroizing::new(account_key.to_base64().to_string()),
    };
    // At most one session is stored, and it is the one the config names. The
    // previous one is read before the config is overwritten.
    let previous = signed_in_account(config_dir)
        .filter(|(old_server, old)| *old_server != server || *old != account);
    if let Err(e) = store.save(&session) {
        abandon(&session.session_token);
        let _ = writeln!(err, "{e}");
        return 1;
    }
    if let Some(replaced) = replaced {
        abandon(&replaced.session_token);
    }
    let config = Config {
        server: server.clone(),
        account: Some(account.clone()),
    };
    if save_config(config_dir, &config).is_err() {
        // A keychain entry nothing points at could never be signed out, and
        // clearing the config leaves the previous account's entry unpointed too.
        let _ = store.delete(&server, &account);
        abandon(&session.session_token);
        if let Some((old_server, old)) = &previous {
            retire(old_server, old, store);
        }
        clear_config(config_dir);
        let _ = writeln!(err, "Could not save krypta's settings.");
        return 1;
    }
    if let Some((old_server, old)) = &previous {
        retire(old_server, old, store);
    }
    let _ = writeln!(out, "Signed in as {account} on {server}.");
    0
}

/// Ends a session this sign-in replaces: the server is told as a courtesy and
/// whatever it answers, the keychain entry goes.
fn retire(server: &str, account: &str, store: &dyn SecretStore) {
    if let Ok(Some(session)) = store.load(server, account) {
        let _ = ApiClient::new(server, Some(session.session_token)).logout();
    }
    let _ = store.delete(server, account);
}

/// The server and account the config says are signed in, if any.
fn signed_in_account(config_dir: &Path) -> Option<(String, String)> {
    let config = load_config(config_dir)?;
    Some((config.server, config.account?))
}
