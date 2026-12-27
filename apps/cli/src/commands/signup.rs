//! Creates a private account. Its code is written to a file and never
//! printed: whatever runs this command may keep its output, an AI agent and
//! its provider among them, and the code is the whole way into the account.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use krypta_core::{
    derive_code_unlock_key, derive_code_verifier, generate_account_code, generate_account_key,
    solve_pow, wrap_account_key,
};
use zeroize::Zeroizing;

use super::login::private_account_label;
use super::report;
use crate::api::{ApiClient, ApiError, LoginOutcome, Puzzle, SignupError};
use crate::config::{Config, load_config, resolve_server, save_config};
use crate::server::parse_server;
use crate::store::{SecretStore, Session};

/// The same number the web app makes: a puzzle can expire, or be judged too
/// easy by the time its answer arrives.
const ATTEMPTS: u32 = 3;
const TRIES_PER_CHUNK: u32 = 64;

pub fn signup(
    server_flag: Option<&str>,
    store: &dyn SecretStore,
    config_dir: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let config = load_config(config_dir);
    if let Some(account) = config.as_ref().and_then(|c| c.account.as_ref()) {
        let _ = writeln!(
            err,
            "Already signed in as {account}. Run krypta logout first."
        );
        return 1;
    }
    let server = match parse_server(&resolve_server(server_flag, config.as_ref())) {
        Ok(server) => server,
        Err(message) => {
            let _ = writeln!(err, "{message}");
            return 1;
        }
    };
    // Asked before anything is made: without a keychain the new account could
    // not be used from here.
    if let Err(e) = store.load(&server, "signup") {
        let _ = writeln!(err, "{e}");
        return 1;
    }

    let _ = writeln!(out, "Creating a private account. This can take a minute.");
    let _ = out.flush();
    let client = ApiClient::new(&server, None);
    let mut answer = match solved_puzzle(&client) {
        Ok(answer) => answer,
        Err(e) => return refused(&e, &server, err),
    };

    let code = generate_account_code();
    let (Ok(unlock_key), Ok(verifier)) =
        (derive_code_unlock_key(&code), derive_code_verifier(&code))
    else {
        let _ = writeln!(err, "Could not make an account code.");
        return 1;
    };
    let account_key = generate_account_key();
    let wrapped = wrap_account_key(&account_key, &unlock_key);

    // Saved before the account exists, so no account is ever made whose code
    // was lost with this process.
    let Ok(file) = save_code(config_dir, &server, &code) else {
        let _ = writeln!(
            err,
            "Could not save the account code in {}, so no account was created.",
            config_dir.display()
        );
        return 1;
    };

    let mut attempt = 1;
    let registered = loop {
        match client.register_code_account(&answer.0, answer.1, &verifier, &wrapped) {
            Err(SignupError::PuzzleRejected) if attempt < ATTEMPTS => attempt += 1,
            other => break other,
        }
        answer = match solved_puzzle(&client) {
            Ok(answer) => answer,
            Err(e) => {
                let _ = fs::remove_file(&file);
                return refused(&e, &server, err);
            }
        };
    };
    let (session_token, user_id) = match registered {
        Ok(LoginOutcome::SignedIn {
            session_token,
            user_id,
            ..
        }) => (session_token, user_id),
        Ok(LoginOutcome::TotpRequired { .. }) | Err(SignupError::Unknown) => {
            return may_exist(&file, &server, err);
        }
        Err(e) => {
            // The server said no, so the code opens nothing.
            let _ = fs::remove_file(&file);
            return refused(&e, &server, err);
        }
    };

    let Some(account) = user_id.as_deref().and_then(private_account_label) else {
        let _ = ApiClient::new(&server, Some(session_token)).logout();
        return may_exist(&file, &server, err);
    };
    let session = Session {
        server: server.clone(),
        account: account.clone(),
        session_token,
        account_key: Zeroizing::new(account_key.to_base64().to_string()),
    };
    let kept = match store.save(&session) {
        Err(e) => Err(e.to_string()),
        Ok(()) => save_config(
            config_dir,
            &Config {
                server: server.clone(),
                account: Some(account.clone()),
            },
        )
        .map_err(|_| {
            // An entry the settings do not name could never be signed out.
            let _ = store.delete(&server, &account);
            "Could not save krypta's settings.".to_string()
        }),
    };
    if let Err(message) = &kept {
        let _ = ApiClient::new(&server, Some(session.session_token)).logout();
        let _ = writeln!(err, "{message}");
        let _ = writeln!(out, "Created {account} on {server}, but not signed in.");
    } else {
        let _ = writeln!(out, "Created {account} on {server} and signed in.");
    }
    let _ = writeln!(
        out,
        "\nYour account code is in this file:\n  {}\n\n\
         It is the only way back into this account, and nobody can replace it.\n\
         Move it to a password manager, then delete the file. Never paste it into a chat.",
        file.display()
    );
    i32::from(kept.is_err())
}

/// The challenge and its answer. It gives up when the challenge expires, so a
/// difficulty no computer could meet does not run forever.
fn solved_puzzle(client: &ApiClient) -> Result<(String, u64), SignupError> {
    let Puzzle {
        challenge,
        bytes,
        difficulty,
        expires_in,
    } = client.signup_puzzle()?;
    let started = Instant::now();
    let mut start = 0;
    while started.elapsed() < Duration::from_secs(expires_in) {
        match solve_pow(&bytes, difficulty, start, TRIES_PER_CHUNK) {
            Ok(Some(answer)) => return Ok((challenge, answer)),
            Ok(None) => start += u64::from(TRIES_PER_CHUNK),
            Err(_) => return Err(SignupError::Failed(ApiError::Server)),
        }
    }
    Err(SignupError::PuzzleRejected)
}

fn refused(error: &SignupError, server: &str, err: &mut dyn Write) -> i32 {
    let message = match error {
        SignupError::Closed => format!("{server} does not accept new private accounts."),
        SignupError::PuzzleRejected => {
            "The server did not accept the sign-up puzzle. Try again.".to_string()
        }
        SignupError::Failed(e) => {
            report(e, server, err);
            return 1;
        }
        SignupError::Unknown => "The server returned an unexpected reply.".to_string(),
    };
    let _ = writeln!(err, "{message}");
    1
}

/// No clear answer came back, so the code is kept: it may be the only way
/// into an account that now exists.
fn may_exist(file: &Path, server: &str, err: &mut dyn Write) -> i32 {
    let _ = writeln!(
        err,
        "{server} gave no clear answer, so the account may or may not exist.\n\
         Its code is in this file:\n  {}\n\
         Try it with krypta login. If it is not accepted, delete the file and run krypta signup again.",
        file.display()
    );
    1
}

/// Writes the code to a new file only this user can read. It goes beside
/// krypta's settings and not in the working directory, which is often a
/// repository. An earlier account's file is never overwritten.
fn save_code(dir: &Path, server: &str, code: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let text = Zeroizing::new(format!(
        "krypta account code\n\n{code}\n\nServer: {server}\n\n\
         This code signs you in to your private account and opens everything in\n\
         it. Keep it somewhere only you can reach. If you lose it and have no\n\
         passkey, nobody can recover the account.\n"
    ));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut number = 1;
    loop {
        let path = dir.join(match number {
            1 => "account-code.txt".to_string(),
            n => format!("account-code-{n}.txt"),
        });
        match options.open(&path) {
            Ok(mut file) => {
                let written = file
                    .write_all(text.as_bytes())
                    .and_then(|()| file.sync_all());
                if let Err(e) = written {
                    let _ = fs::remove_file(&path);
                    return Err(e);
                }
                return Ok(path);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => number += 1,
            Err(e) => return Err(e),
        }
    }
}
