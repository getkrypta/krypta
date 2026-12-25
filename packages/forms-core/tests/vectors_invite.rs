mod common;

use common::vectors;
use krypta_core::*;
use krypta_forms_core::*;

fn key(v: &serde_json::Value) -> SecretKey {
    SecretKey::from_base64(v.as_str().unwrap()).unwrap()
}

fn s(v: &serde_json::Value) -> &str {
    v.as_str().unwrap()
}

fn text(key: &SecretKey) -> String {
    key.to_base64().to_string()
}

#[test]
fn secret_token_and_tag_match() {
    let i = &vectors()["invite"];
    let form_id = s(&i["formId"]);
    let secret = invite_link_secret(&key(&i["accountKey"]), form_id, s(&i["nonce"])).unwrap();
    assert_eq!(text(&secret), s(&i["secret"]));
    assert_eq!(invite_link_token(&secret), s(&i["token"]));
    let recipient = key(&i["recipientPrivateKey"]);
    let tag = invite_accept_tag(&secret, form_id, &recipient).unwrap();
    assert_eq!(tag, s(&i["acceptTag"]));
    let public_key = s(&i["recipientPublicKey"]);
    assert_eq!(
        verify_invite_accept_tag(&secret, form_id, public_key, &tag),
        Ok(true)
    );
}

#[test]
fn the_secret_changes_with_account_key_form_and_nonce() {
    let account = SecretKey::generate();
    let nonce = text(&SecretKey::generate());
    let secret = |account: &SecretKey, form: &str, nonce: &str| {
        text(&invite_link_secret(account, form, nonce).unwrap())
    };
    let base = secret(&account, "form", &nonce);
    assert_eq!(base, secret(&account, "form", &nonce));
    assert_ne!(base, secret(&SecretKey::generate(), "form", &nonce));
    assert_ne!(base, secret(&account, "form2", &nonce));
    assert_ne!(
        base,
        secret(&account, "form", &text(&SecretKey::generate()))
    );
}

#[test]
fn a_nonce_of_the_wrong_size_and_a_separator_in_the_form_id_are_refused() {
    let account = SecretKey::generate();
    let nonce = text(&SecretKey::generate());
    for bad in ["", "AAAA", "***", &format!("{nonce}AAAA")] {
        assert!(invite_link_secret(&account, "form", bad).is_err(), "{bad}");
    }
    let split = "form\0id";
    assert!(matches!(
        invite_link_secret(&account, split, &nonce),
        Err(Error::InvalidInput)
    ));
    let secret = SecretKey::generate();
    assert_eq!(
        invite_accept_tag(&secret, split, &SecretKey::generate()),
        Err(Error::InvalidInput)
    );
    assert_eq!(
        verify_invite_accept_tag(&secret, split, "key", "tag"),
        Err(Error::InvalidInput)
    );
}

#[test]
fn the_token_is_not_the_secret_and_cannot_stand_in_for_it() {
    let secret = SecretKey::generate();
    let token = invite_link_token(&secret);
    assert_ne!(token, text(&secret));
    let pair = generate_seal_key_pair();
    // What the server could forge from everything it holds.
    let as_secret = SecretKey::from_base64(&token).unwrap();
    let forged = invite_accept_tag(&as_secret, "form", &pair.private_key).unwrap();
    assert_eq!(
        verify_invite_accept_tag(&secret, "form", &pair.public_key, &forged),
        Ok(false)
    );
}

#[test]
fn the_tag_holds_only_for_its_secret_form_and_key() {
    let secret = SecretKey::generate();
    let recipient = generate_seal_key_pair();
    let tag = invite_accept_tag(&secret, "form", &recipient.private_key).unwrap();
    let check = |secret: &SecretKey, form: &str, public: &str, tag: &str| {
        verify_invite_accept_tag(secret, form, public, tag).unwrap()
    };
    assert!(check(&secret, "form", &recipient.public_key, &tag));
    assert!(!check(
        &SecretKey::generate(),
        "form",
        &recipient.public_key,
        &tag
    ));
    assert!(!check(&secret, "form2", &recipient.public_key, &tag));
    let substituted = generate_seal_key_pair().public_key;
    assert!(!check(&secret, "form", &substituted, &tag));
    for bad in ["", "***", &tag[..42], &invite_link_token(&secret)] {
        assert!(!check(&secret, "form", &recipient.public_key, bad), "{bad}");
    }
    assert!(!check(&secret, "form", "***", &tag));
}
