//! The `krypta` CLI as a library: the commands, and the plumbing they stand on
//! (server address rules, the API client, the session store). `main` is a thin
//! wrapper so the integration tests can call the commands directly.

pub mod api;
pub mod commands;
pub mod config;
pub mod forms;
pub mod import_messages;
pub mod prompt;
pub mod server;
pub mod store;
