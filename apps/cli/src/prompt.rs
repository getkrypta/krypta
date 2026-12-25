//! Asking the person at the terminal. The commands take a `Prompt` so tests can
//! script the answers.

use std::io::{self, IsTerminal, Write};

pub trait Prompt {
    /// A question whose answer is shown as it is typed.
    fn line(&mut self, label: &str) -> io::Result<String>;
    /// A question whose answer is not shown (a password or an account code).
    fn secret(&mut self, label: &str) -> io::Result<String>;
}

/// The real terminal. It refuses when standard input is not one, so a secret
/// piped in from a script or a file is never read: that would put it in a shell
/// history, a process listing or a file on disk.
pub struct TerminalPrompt;

pub const NEEDS_TERMINAL: &str =
    "krypta login needs a terminal to ask for your password or account code.";

fn require_terminal() -> io::Result<()> {
    if io::stdin().is_terminal() {
        Ok(())
    } else {
        Err(io::Error::new(io::ErrorKind::Unsupported, NEEDS_TERMINAL))
    }
}

impl Prompt for TerminalPrompt {
    fn line(&mut self, label: &str) -> io::Result<String> {
        require_terminal()?;
        let mut stderr = io::stderr();
        write!(stderr, "{label}")?;
        stderr.flush()?;
        let mut answer = String::new();
        io::stdin().read_line(&mut answer)?;
        Ok(answer.trim_end_matches(['\r', '\n']).to_string())
    }

    fn secret(&mut self, label: &str) -> io::Result<String> {
        require_terminal()?;
        rpassword::prompt_password(label)
    }
}
