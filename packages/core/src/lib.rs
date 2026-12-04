//! Rust port of the client-side crypto in `packages/crypto/reference/`.
//! Byte-identical with that TypeScript: it opens what the TypeScript wrote and
//! vice versa.
//! It also reads markdown form files (`markdown`) and builds the request that
//! creates a form (`new_form`), for the web app and the CLI.
//! No network, filesystem or async code lives here, and nothing is logged.

mod account_key;
mod answer_key;
mod base32;
mod encoding;
mod error;
mod form_format;
mod grants;
mod keys;
mod markdown;
mod new_form;
mod pad;
mod passkey;
mod recovery;
mod seal;
mod secret;
mod sharing;
mod symmetric;
mod wrap;

pub use account_key::{
    canonical_email, derive_auth_verifier, derive_recovery_salt, derive_recovery_verifier,
    derive_unlock_key, derive_vault_salt, generate_account_key, unwrap_account_key,
    wrap_account_key,
};
pub use answer_key::reconcile_answer_key;
pub use base32::{encode_base32, normalize_base32};
pub use error::{Error, Result};
pub use form_format::{FORM_MARKDOWN_MAX_BYTES, form_format_json};
pub use grants::{MemberGrant, open_member_grant};
pub use keys::{
    SealKeyPair, derive_quiz_key, form_key_commitment, form_key_fingerprint, form_key_pin,
    generate_seal_key_pair, generate_symmetric_key, matches_form_key_commitment,
    matches_form_key_pin, matches_member_approval_tag, member_approval_tag,
    seal_public_key_from_private,
};
pub use markdown::{FontCatalogEntry, ParseContext, parse_form_markdown};
pub use new_form::{NewFormRequest, new_form_request};
pub use pad::{pad, padded_length, unpad};
pub use passkey::{
    derive_passkey_unlock_key, passkey_prf_salt, unwrap_account_key_for_passkey,
    wrap_account_key_for_passkey,
};
pub use recovery::{derive_recovery_unlock_key, generate_recovery_code, normalize_recovery_code};
pub use seal::{seal_box, seal_box_bytes, unseal_box, unseal_box_bytes};
pub use secret::SecretKey;
pub use sharing::{
    AccountSharingKeyRecord, EncryptedFormGrant, FormKeys, create_account_sharing_key,
    open_sealed_form_grant, open_sharing_private_key, seal_form_grant, split_form_keys,
};
pub use symmetric::{
    decrypt_bytes_with_key, decrypt_with_key, encrypt_bytes_with_key, encrypt_with_key,
};
pub use wrap::{unwrap_key, wrap_key};
