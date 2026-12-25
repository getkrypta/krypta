//! Rust port of the client-side crypto in `packages/crypto/reference/`.
//! Byte-identical with that TypeScript: it opens what the TypeScript wrote and
//! vice versa.
//! It holds what any krypta product needs: the account key and its unlocking,
//! sealing, padding, and the sharing keys and grants. The forms product's own
//! logic is in krypta-forms-core, built on this.
//! No network, filesystem or async code lives here, and nothing is logged.

mod account_code;
mod account_key;
mod base32;
mod encoding;
mod error;
mod keys;
mod pad;
mod passkey;
mod pow;
mod recovery;
mod seal;
mod secret;
mod sharing;
mod symmetric;
mod wrap;

pub use account_code::{
    derive_code_unlock_key, derive_code_verifier, generate_account_code, normalize_account_code,
};
pub use account_key::{
    canonical_email, derive_auth_verifier, derive_recovery_salt, derive_recovery_verifier,
    derive_text_salt, derive_unlock_key, derive_vault_salt, derive_verifier, generate_account_key,
    unwrap_account_key, wrap_account_key,
};
pub use base32::{encode_base32, normalize_base32};
pub use encoding::is_js_whitespace;
pub use error::{Error, Result};
pub use keys::{
    SealKeyPair, derive_subkey, domain_digest, generate_seal_key_pair, generate_symmetric_key,
    keyed_tag, seal_public_key_from_private, tags_match,
};
pub use pad::{pad, padded_length, unpad};
pub use passkey::{
    derive_passkey_unlock_key, passkey_prf_salt, unwrap_account_key_for_passkey,
    wrap_account_key_for_passkey,
};
pub use pow::solve_pow;
pub use recovery::{derive_recovery_unlock_key, generate_recovery_code, normalize_recovery_code};
pub use seal::{seal_box, seal_box_bytes, unseal_box, unseal_box_bytes};
pub use secret::SecretKey;
pub use sharing::{
    AccountSharingKeyRecord, EncryptedFormGrant, FormKeys, create_account_sharing_key,
    open_sealed_form_grant, open_sharing_private_key, seal_form_grant, split_form_keys,
    unwrap_form_keys, wrap_form_keys,
};
pub use symmetric::{
    decrypt_bytes_with_key, decrypt_with_key, encrypt_bytes_with_key, encrypt_with_key,
};
pub use wrap::{unwrap_key, wrap_key};
