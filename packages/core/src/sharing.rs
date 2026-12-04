//! The account sharing key record and sealed form grants, ported from
//! `packages/crypto/reference/sharing.ts`.

use zeroize::Zeroizing;

use crate::encoding::{b64, unb64};
use crate::error::{Error, Result};
use crate::keys::generate_seal_key_pair;
use crate::seal::{seal_box, unseal_box};
use crate::secret::SecretKey;
use crate::wrap::{unwrap_key, wrap_key};

/// What the API stores for an account's sharing keypair: the public key and the
/// private key wrapped under the account key.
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
        wrapped_sharing_private_key: wrap_key(&pair.private_key, account_key),
        version: 1,
    }
}

pub fn open_sharing_private_key(
    record: &AccountSharingKeyRecord,
    account_key: &SecretKey,
) -> Result<SecretKey> {
    unwrap_key(&record.wrapped_sharing_private_key, account_key)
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
    let mut both = Zeroizing::new([0u8; FORM_KEY_BYTES * 2]);
    both[..FORM_KEY_BYTES].copy_from_slice(form_private_key.as_bytes());
    both[FORM_KEY_BYTES..].copy_from_slice(form_data_key.as_bytes());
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
    let both = Zeroizing::new(unb64(text)?);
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
