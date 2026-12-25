//! Invitations to a form that travel as a link rather than an email: the
//! secret in the link, the token the API knows it by, and the tag in which the
//! recipient vouches for their own sharing key. Built on krypta-core's
//! derivations, as the approval tags and key pins in `keys.rs` are.

use krypta_core::{
    Error, Result, SecretKey, derive_subkey, derive_verifier, keyed_tag,
    seal_public_key_from_private, tags_match,
};
use zeroize::Zeroizing;

// Frozen, all five. Changing one makes every pending link invitation, and
// every member still waiting for keys, impossible to confirm.
const INVITE_LINK_KEY_DOMAIN: &str = "krypta:invite-link-key:v1";
const INVITE_LINK_MESSAGE_DOMAIN: &str = "krypta:invite-link:v1";
const INVITE_TOKEN_DOMAIN: &str = "krypta:invite-token:v1";
const INVITE_ACCEPT_KEY_DOMAIN: &str = "krypta:invite-accept-key:v1";
const INVITE_ACCEPT_MESSAGE_DOMAIN: &str = "krypta:invite-accept:v1";

/// The form id may not hold the separator, so no two pairs share a message.
fn message(domain: &str, form_id: &str, last: &str) -> Result<String> {
    if form_id.contains('\0') {
        return Err(Error::InvalidInput);
    }
    Ok(format!("{domain}\0{form_id}\0{last}"))
}

/// The secret in an invitation link. Keyed from the owner's account key and
/// not a form key: every member holds the form keys, so a viewer could
/// otherwise work out the link of a pending editor invitation. The nonce is 32
/// random bytes as base64, stored with the invitation; its size is checked so
/// that a missing one cannot give every invitation to a form the same link.
pub fn invite_link_secret(
    account_key: &SecretKey,
    form_id: &str,
    nonce: &str,
) -> Result<SecretKey> {
    SecretKey::from_base64(nonce)?;
    let key = derive_subkey(INVITE_LINK_KEY_DOMAIN, account_key);
    let message = message(INVITE_LINK_MESSAGE_DOMAIN, form_id, nonce)?;
    SecretKey::from_base64(&Zeroizing::new(keyed_tag(&key, &message)))
}

/// What the API is given in place of the secret. It hashes the secret under a
/// domain of its own, so it is of no use for making a tag.
pub fn invite_link_token(secret: &SecretKey) -> String {
    derive_verifier(INVITE_TOKEN_DOMAIN, secret)
}

fn accept_tag(secret: &SecretKey, form_id: &str, public_key: &str) -> Result<String> {
    let key = derive_subkey(INVITE_ACCEPT_KEY_DOMAIN, secret);
    let message = message(INVITE_ACCEPT_MESSAGE_DOMAIN, form_id, public_key)?;
    Ok(keyed_tag(&key, &message))
}

/// The recipient's statement of which sharing key accepted the invitation. It
/// takes the private key so the public one is never the server's copy, which
/// would have the recipient vouch for a swapped key.
pub fn invite_accept_tag(
    secret: &SecretKey,
    form_id: &str,
    recipient_private_key: &SecretKey,
) -> Result<String> {
    let public_key = seal_public_key_from_private(recipient_private_key);
    accept_tag(secret, form_id, &public_key)
}

/// Whether the holder of the link vouched for this exact public key, which is
/// the one the owner must then seal to. A malformed key or tag matches nothing.
pub fn verify_invite_accept_tag(
    secret: &SecretKey,
    form_id: &str,
    recipient_public_key: &str,
    tag: &str,
) -> Result<bool> {
    let expected = accept_tag(secret, form_id, recipient_public_key)?;
    Ok(tags_match(&expected, tag))
}
