use std::io::{self, Write};
use std::path::PathBuf;

use clap::{Parser, Subcommand};
use krypta_cli::commands::update::{INSTALLER, RELEASES, Sources, SystemInstaller};
use krypta_cli::commands::{forms_list, import, login, logout, update};
use krypta_cli::config::config_dir;
use krypta_cli::prompt::TerminalPrompt;
use krypta_cli::store::KeychainStore;

#[derive(Parser)]
#[command(name = "krypta", version, about = "Command line for krypta")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Sign in and keep the session in the system keychain
    Login {
        /// The server to sign in to. Defaults to the one used last, or https://getkrypta.com
        #[arg(long)]
        server: Option<String>,
    },
    /// Sign out and forget the stored session
    Logout,
    /// Create a form from a markdown file, read and encrypted on this machine
    Import {
        /// The markdown file the form is written in
        file: PathBuf,
    },
    /// Install the newest release, if this one is older
    Update {
        /// Only report whether a newer release exists
        #[arg(long)]
        check: bool,
    },
    /// Work with forms
    Forms {
        #[command(subcommand)]
        command: FormsCommand,
    },
}

#[derive(Subcommand)]
enum FormsCommand {
    /// List the forms you can open
    List,
}

fn main() {
    let cli = Cli::parse();
    let dir = config_dir();
    let store = KeychainStore;
    let (mut out, mut err) = (io::stdout().lock(), io::stderr().lock());
    let code = match cli.command {
        Command::Login { server } => login(
            server.as_deref(),
            &mut TerminalPrompt,
            &store,
            &dir,
            &mut out,
            &mut err,
        ),
        Command::Logout => logout(&store, &dir, &mut out, &mut err),
        Command::Import { file } => import(&file, &store, &dir, &mut out, &mut err),
        Command::Forms {
            command: FormsCommand::List,
        } => forms_list(&store, &dir, &mut out, &mut err),
        Command::Update { check } => match std::env::current_exe() {
            Ok(exe) => update(
                check,
                env!("CARGO_PKG_VERSION"),
                &exe,
                &Sources {
                    releases: RELEASES,
                    installer: INSTALLER,
                },
                &mut SystemInstaller,
                &mut out,
                &mut err,
            ),
            Err(_) => {
                let _ = writeln!(err, "Could not find where krypta is installed.");
                1
            }
        },
    };
    std::process::exit(code);
}
