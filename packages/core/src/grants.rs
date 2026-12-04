//! Opening a member's grant for a form, ported from `openMemberGrant` in
//! `apps/web/lib/form-grants.ts`.

use crate::error::{Error, Result};
use crate::keys::{form_key_fingerprint, matches_form_key_pin};
use crate::secret::SecretKey;
use crate::sharing::{EncryptedFormGrant, FormKeys, open_sealed_form_grant};
use crate::wrap::unwrap_key;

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
/// An owner's grant is wrapped under their own account key, which nobody else
/// can produce, so it is trusted as it opens. A collaborator's grant is sealed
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
        Some("master_wrap_v1") => Ok(FormKeys {
            form_data_key: unwrap_key(data_key, account_key)?,
            form_private_key: unwrap_key(private_key, account_key)?,
        }),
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
