mod common;

use common::vectors;
use krypta_core::*;

fn key(v: &serde_json::Value) -> SecretKey {
    SecretKey::from_base64(v.as_str().unwrap()).unwrap()
}

fn unb64(s: &str) -> Vec<u8> {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    URL_SAFE_NO_PAD.decode(s).unwrap()
}

fn s(v: &serde_json::Value) -> &str {
    v.as_str().unwrap()
}

#[test]
fn public_key_from_seed_matches() {
    let k = &vectors()["sealKeys"];
    let public = seal_public_key_from_private(&key(&k["privateKey"]));
    assert_eq!(public, s(&k["publicKey"]));
    assert_eq!(unb64(&public).len(), 1216);
}

#[test]
fn commitment_fingerprint_quiz_key_match() {
    let k = &vectors()["sealKeys"];
    let private = key(&k["privateKey"]);
    assert_eq!(
        form_key_commitment(s(&k["publicKey"])).unwrap(),
        s(&k["commitment"])
    );
    assert!(matches_form_key_commitment(
        s(&k["publicKey"]),
        s(&k["commitment"])
    ));
    assert!(!matches_form_key_commitment(
        s(&k["publicKey"]),
        "not a commitment!"
    ));
    assert_eq!(form_key_fingerprint(&private), s(&k["fingerprint"]));
    assert_eq!(
        derive_quiz_key(&private).to_base64().as_str(),
        s(&k["quizKey"])
    );
}

#[test]
fn approval_tag_matches_and_verifies() {
    let a = &vectors()["approval"];
    let private = key(&a["formPrivateKey"]);
    let (id, email, tag) = (s(&a["formId"]), s(&a["email"]), s(&a["tag"]));
    assert_eq!(member_approval_tag(&private, id, email), tag);
    assert!(matches_member_approval_tag(tag, &private, id, email));
    assert!(!matches_member_approval_tag(
        tag,
        &private,
        id,
        "other@example.com"
    ));
    assert!(!matches_member_approval_tag(
        tag,
        &private,
        "another-form-id",
        email
    ));
    assert!(!matches_member_approval_tag("***", &private, id, email));
}

#[test]
fn pin_matches_and_verifies() {
    let p = &vectors()["pin"];
    let account = key(&p["accountKey"]);
    let (id, fp, pin) = (s(&p["formId"]), s(&p["fingerprint"]), s(&p["pin"]));
    assert_eq!(form_key_pin(&account, id, fp), pin);
    assert!(matches_form_key_pin(pin, &account, id, fp));
    assert!(!matches_form_key_pin(
        pin,
        &account,
        id,
        "another-fingerprint"
    ));
    assert!(!matches_form_key_pin(pin, &account, "another-form-id", fp));
    assert!(!matches_form_key_pin("***", &account, id, fp));
}

#[test]
fn unseals_typescript_text_and_bytes() {
    let b = &vectors()["sealBox"];
    let private = key(&b["privateKey"]);
    let text = unseal_box(s(&b["text"]["sealed"]), &private).unwrap();
    assert_eq!(text.as_str(), s(&b["text"]["plaintext"]));
    let bytes = unseal_box_bytes(&unb64(s(&b["bytes"]["sealed"])), &private).unwrap();
    assert_eq!(bytes, unb64(s(&b["bytes"]["bytes"])));
}

#[test]
fn seal_round_trips_and_has_k2_layout() {
    let pair = generate_seal_key_pair();
    let input = b"some file bytes";
    let sealed = seal_box_bytes(input, &pair.public_key).unwrap();
    assert!(sealed.starts_with(b"K2"));
    assert_eq!(sealed.len(), 2 + 1120 + 24 + 16 + input.len());
    assert_eq!(unseal_box_bytes(&sealed, &pair.private_key).unwrap(), input);
    let text = seal_box("héllo", &pair.public_key).unwrap();
    assert_eq!(
        unseal_box(&text, &pair.private_key).unwrap().as_str(),
        "héllo"
    );
}

#[test]
fn refuses_tampered_kem_ciphertext() {
    let v = vectors();
    let f = &v["mustFail"]["flipped_kem_byte"];
    assert_eq!(s(&f["kind"]), "unsealBox");
    let result = unseal_box(s(&f["input"]), &key(&f["privateKey"]));
    assert_eq!(result.err(), Some(Error::Open));
}

#[test]
fn refuses_unknown_tag() {
    let v = vectors();
    let f = &v["mustFail"]["wrong_seal_tag"];
    let result = unseal_box(s(&f["input"]), &key(&f["privateKey"]));
    assert_eq!(result.err(), Some(Error::Unsupported));
}

#[test]
fn refuses_short_input_and_bad_public_key() {
    let pair = generate_seal_key_pair();
    assert_eq!(
        unseal_box_bytes(&[0u8; 10], &pair.private_key).err(),
        Some(Error::Malformed)
    );
    let short = {
        use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
        URL_SAFE_NO_PAD.encode(vec![0u8; 1215])
    };
    assert!(seal_box_bytes(b"x", &short).is_err());
}
