//! The account sharing key record and sealed form grants, ported from
//! `packages/crypto/reference/sharing.ts`.

use zeroize::Zeroizing;

use crate::encoding::{b64, unb64};
use crate::error::{Error, Result};
use crate::keys::{derive_subkey, generate_seal_key_pair};
use crate::seal::{seal_box, unseal_box};
use crate::secret::SecretKey;
use crate::symmetric::{secretbox_open, secretbox_seal};
use crate::wrap::{unwrap_key, wrap_key};

// Frozen. Changing it makes every account's sharing key unreadable to it.
const SHARING_WRAP_DOMAIN: &str = "krypta:sharing-key-wrap:v1";

/// The version the API stores beside the key, raised when the wrapping
/// changed so that a page loaded before then is refused rather than stored.
pub const SHARING_KEY_VERSION: u8 = 2;

/// The sharing private key has a wrapping key of its own. Under the account
/// key itself, anything else that key ever wrapped could stand in for it, a
/// form's data key included, which everyone with the form's link holds.
fn sharing_wrap_key(account_key: &SecretKey) -> SecretKey {
    derive_subkey(SHARING_WRAP_DOMAIN, account_key)
}

/// What the API stores for an account's sharing keypair: the public key and the
/// private key wrapped under a key derived from the account key.
pub struct AccountSharingKeyRecord {
    pub sharing_public_key: String,
    pub wrapped_sharing_private_key: String,
    pub version: u8,
}

/// A form's keys sealed to a recipient's public sharing key. The private-key
/// box holds both keys; see [`seal_form_grant`].
pub struct EncryptedFormGrant {
    pub encrypted_form_data_key: String,
    pub encrypted_form_private_key: String,
}

const FORM_KEY_BYTES: usize = 32;

pub struct FormKeys {
    pub form_data_key: SecretKey,
    pub form_private_key: SecretKey,
}

pub fn create_account_sharing_key(account_key: &SecretKey) -> AccountSharingKeyRecord {
    let pair = generate_seal_key_pair();
    AccountSharingKeyRecord {
        sharing_public_key: pair.public_key,
        wrapped_sharing_private_key: wrap_key(&pair.private_key, &sharing_wrap_key(account_key)),
        version: SHARING_KEY_VERSION,
    }
}

pub fn open_sharing_private_key(
    record: &AccountSharingKeyRecord,
    account_key: &SecretKey,
) -> Result<SecretKey> {
    unwrap_key(
        &record.wrapped_sharing_private_key,
        &sharing_wrap_key(account_key),
    )
}

/// Both form keys travel in one box, in `encrypted_form_private_key`: the
/// base64 of the private key followed by the data key, 64 bytes, as
/// `packages/crypto/reference/sharing.ts` writes it.
///
/// Sealing names no sender, so two separate boxes let someone who can write
/// the database keep a collaborator's genuine private-key box, which their pin
/// accepts, and replace the data-key box with a key of their own. In one box
/// the MAC covers both keys, and replacing it means sealing a private key they
/// do not know. `encrypted_form_data_key` still carries the data key alone,
/// because the API stores both columns, but [`open_sealed_form_grant`] never
/// reads it.
pub fn seal_form_grant(
    form_data_key: &SecretKey,
    form_private_key: &SecretKey,
    recipient_public_key: &str,
) -> Result<EncryptedFormGrant> {
    let both = join_form_keys(form_data_key, form_private_key);
    Ok(EncryptedFormGrant {
        encrypted_form_data_key: seal_box(&form_data_key.to_base64(), recipient_public_key)?,
        encrypted_form_private_key: seal_box(
            &Zeroizing::new(b64(both.as_slice())),
            recipient_public_key,
        )?,
    })
}

/// Opens both keys from the combined box alone. A box that opens to anything
/// but the two keys, which is what every grant sealed before the combined box
/// holds, is refused as `KeyMismatch` rather than read the old way: it binds
/// no data key, and accepting it would leave the swap above open. The member
/// is then told to ask the owner to share the form again.
pub fn open_sealed_form_grant(
    grant: &EncryptedFormGrant,
    sharing_private_key: &SecretKey,
) -> Result<FormKeys> {
    let text = unseal_box(&grant.encrypted_form_private_key, sharing_private_key)?;
    split_form_keys(&text)
}

/// The two keys out of the combined box's text. Shared with the wasm binding,
/// which opens the box itself to keep the reference's error messages.
pub fn split_form_keys(text: &str) -> Result<FormKeys> {
    split_key_bytes(&Zeroizing::new(unb64(text)?))
}

/// Both form keys in one secretbox under `key`, in the same order and with the
/// same two columns as [`seal_form_grant`]: `nonce(24) || secretbox(private key
/// || data key)`, base64url. The data-key column is stored and never read.
pub fn wrap_form_keys(
    form_data_key: &SecretKey,
    form_private_key: &SecretKey,
    key: &SecretKey,
) -> EncryptedFormGrant {
    let both = join_form_keys(form_data_key, form_private_key);
    EncryptedFormGrant {
        encrypted_form_data_key: wrap_key(form_data_key, key),
        encrypted_form_private_key: b64(&secretbox_seal(both.as_slice(), key)),
    }
}

/// Opens what [`wrap_form_keys`] put in the private-key column. A box holding
/// one key alone is `KeyMismatch`, as it is for a sealed grant.
pub fn unwrap_form_keys(wrapped: &str, key: &SecretKey) -> Result<FormKeys> {
    split_key_bytes(&Zeroizing::new(secretbox_open(&unb64(wrapped)?, key)?))
}

fn join_form_keys(
    form_data_key: &SecretKey,
    form_private_key: &SecretKey,
) -> Zeroizing<[u8; FORM_KEY_BYTES * 2]> {
    let mut both = Zeroizing::new([0u8; FORM_KEY_BYTES * 2]);
    both[..FORM_KEY_BYTES].copy_from_slice(form_private_key.as_bytes());
    both[FORM_KEY_BYTES..].copy_from_slice(form_data_key.as_bytes());
    both
}

fn split_key_bytes(both: &[u8]) -> Result<FormKeys> {
    if both.len() != FORM_KEY_BYTES * 2 {
        return Err(Error::KeyMismatch);
    }
    let half = |range: core::ops::Range<usize>| {
        let mut bytes = [0u8; FORM_KEY_BYTES];
        bytes.copy_from_slice(&both[range]);
        let key = SecretKey::from_bytes(bytes);
        zeroize::Zeroize::zeroize(&mut bytes);
        key
    };
    Ok(FormKeys {
        form_private_key: half(0..FORM_KEY_BYTES),
        form_data_key: half(FORM_KEY_BYTES..FORM_KEY_BYTES * 2),
    })
}
