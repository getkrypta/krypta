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
fn form_access_verifiers_match() {
    let v = vectors();
    let cases = v["formAccess"]["cases"].as_array().unwrap();
    assert!(!cases.is_empty());
    for c in cases {
        assert_eq!(
            derive_form_access_verifier(s(&c["formId"]), s(&c["password"])).unwrap(),
            s(&c["verifier"])
        );
    }
}
