//! Accounts: everything about a person rather than a product. Signing up and
//! in, sessions, passkeys, two-factor, recovery, email verification, the
//! instance administration that manages accounts, and billing. Any krypta
//! product builds on this; nothing here imports a product module.

pub mod admin;
pub mod auth;
pub mod billing;
pub mod deletion;
pub mod email_verify;
pub mod identity;
pub mod known_device;
pub mod passkey;
pub mod password;
pub mod pow;
pub mod recovery;
pub mod session;
pub mod sharing_key;
pub mod totp;
