//! Opening a member's grant for a form, ported from `openMemberGrant` in
//! `apps/web/lib/form-grants.ts`.

use krypta_core::{
    EncryptedFormGrant, Error, FormKeys, Result, SecretKey, derive_subkey, keyed_tag,
    open_sealed_form_grant, unwrap_form_keys, wrap_form_keys,
};
use zeroize::Zeroizing;

use crate::keys::{form_key_fingerprint, matches_form_key_pin};

// Frozen, both. Changing one makes every form unreadable to its owner.
const OWNER_GRANT_KEY_DOMAIN: &str = "krypta:owner-grant-key:v1";
const OWNER_GRANT_MESSAGE_DOMAIN: &str = "krypta:owner-grant:v1";

/// The key an owner's grant for `form_id` is wrapped under. One per form, so a
/// grant copied from another form, or anything else wrapped under the account
/// key itself, does not open in its place.
fn owner_grant_key(account_key: &SecretKey, form_id: &str) -> Result<SecretKey> {
    if form_id.is_empty() || form_id.contains('\0') {
        return Err(Error::InvalidInput);
    }
    let key = derive_subkey(OWNER_GRANT_KEY_DOMAIN, account_key);
    let message = format!("{OWNER_GRANT_MESSAGE_DOMAIN}\0{form_id}");
    SecretKey::from_base64(&Zeroizing::new(keyed_tag(&key, &message)))
}

/// An owner's own grant: both keys in one box, wrapped for this form alone.
///
/// Wrapped one by one under the account key, as they were before, nothing said
/// which key was which or which form it opened. Someone who could write the
/// database and held a form's link, which carries its data key, could swap the
/// two columns and have the owner's browser take the data key for the private
/// one, accept an approval tag made with it, and hand over the form.
pub fn seal_owner_grant(
    form_data_key: &SecretKey,
    form_private_key: &SecretKey,
    account_key: &SecretKey,
    form_id: &str,
) -> Result<EncryptedFormGrant> {
    let key = owner_grant_key(account_key, form_id)?;
    Ok(wrap_form_keys(form_data_key, form_private_key, &key))
}

/// Anything but both keys wrapped for this form is `KeyMismatch`: a grant moved
/// from another form, swapped columns, and the older shape alike. There is no
/// fallback to that shape: the scheme column is plaintext, so a second accepted
/// one would let the database choose the weaker.
fn open_owner_grant(sealed: &str, account_key: &SecretKey, form_id: &str) -> Result<FormKeys> {
    let key = owner_grant_key(account_key, form_id)?;
    unwrap_form_keys(sealed, &key).map_err(|e| {
        if e == Error::Open {
            Error::KeyMismatch
        } else {
            e
        }
    })
}

/// A member's grant as the API serves it. `key_pin` is this member's pin of the
/// form's key, made when they accepted.
pub struct MemberGrant {
    pub membership_state: String,
    pub key_scheme: Option<String>,
    pub encrypted_form_data_key: Option<String>,
    pub encrypted_form_private_key: Option<String>,
    pub key_pin: Option<String>,
}

/// Opens this member's grant for `form_id`.
///
/// An owner's grant is wrapped under a key made from their own account key and
/// this form's id, which nobody else can produce, so it is trusted as it opens. A collaborator's grant is sealed
/// to their public sharing key, and anyone able to write the database can seal
/// a private key of their own to that, so a sealed grant opens only when the
/// key inside matches the pin the member made on accepting, from the key
/// fingerprint in their invitation email. A sealed grant with no pin is refused
/// too: a missing pin is what a planted grant would look like, and there is no
/// fallback that trusts what was served. Both refusals are `KeyMismatch`, so
/// the workspace says the form cannot be trusted.
///
/// `sharing_private_key` is `None` for an account with no sharing key yet:
/// owner grants still open, sealed grants return `NotReady`.
pub fn open_member_grant(
    grant: &MemberGrant,
    account_key: &SecretKey,
    sharing_private_key: Option<&SecretKey>,
    form_id: &str,
) -> Result<FormKeys> {
    let (Some(data_key), Some(private_key)) = (
        grant
            .encrypted_form_data_key
            .as_deref()
            .filter(|k| !k.is_empty()),
        grant
            .encrypted_form_private_key
            .as_deref()
            .filter(|k| !k.is_empty()),
    ) else {
        return Err(Error::NotReady);
    };
    if grant.membership_state != "active" {
        return Err(Error::NotReady);
    }

    match grant.key_scheme.as_deref() {
        Some("master_wrap_v1") => open_owner_grant(private_key, account_key, form_id),
        Some("account_sealed_box_v1") => {
            let sharing_private_key = sharing_private_key.ok_or(Error::NotReady)?;
            let opened = open_sealed_form_grant(
                &EncryptedFormGrant {
                    encrypted_form_data_key: data_key.to_owned(),
                    encrypted_form_private_key: private_key.to_owned(),
                },
                sharing_private_key,
            )
            // An unknown seal tag is a bad payload here. `Unsupported` is
            // reserved for an unknown key scheme.
            .map_err(|e| {
                if e == Error::Unsupported {
                    Error::Malformed
                } else {
                    e
                }
            })?;
            let pinned = grant.key_pin.as_deref().is_some_and(|pin| {
                matches_form_key_pin(
                    pin,
                    account_key,
                    form_id,
                    &form_key_fingerprint(&opened.form_private_key),
                )
            });
            if pinned {
                Ok(opened)
            } else {
                Err(Error::KeyMismatch)
            }
        }
        _ => Err(Error::Unsupported),
    }
}
