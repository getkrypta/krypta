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

fn same(a: &SecretKey, b: &SecretKey) -> bool {
    a.to_base64().as_str() == b.to_base64().as_str()
}

#[test]
fn salts_match_for_every_address() {
    let v = vectors();
    for name in [
        "plain",
        "padded_mixed_case",
        "bom_prefixed",
        "accented_leading_space",
    ] {
        let a = &v["account"][name];
        let email = a["email"].as_str().unwrap();
        assert_eq!(derive_vault_salt(email), a["vaultSalt"].as_str().unwrap());
        assert_eq!(
            derive_recovery_salt(email),
            a["recoverySalt"].as_str().unwrap()
        );
    }
}

#[test]
fn canonical_email_trims_exactly_what_javascript_trims() {
    assert_eq!(
        canonical_email("\u{a0}\u{3000}\u{feff} A@B.C \u{2028}\u{205f}"),
        "a@b.c"
    );
    // U+0085 and U+200B are not JavaScript whitespace, so they stay.
    assert_eq!(canonical_email("\u{85}a@b.c"), "\u{85}a@b.c");
    assert_eq!(canonical_email("a@b.c\u{200b}"), "a@b.c\u{200b}");
}

#[test]
fn normalize_base32_keeps_the_next_line_character() {
    assert_eq!(normalize_base32("AB\u{85}CD"), "AB\u{85}CD");
}

#[test]
fn unlock_key_and_verifiers_match() {
    let v = vectors();
    let a = &v["account"];
    let salt = derive_vault_salt(a["plain"]["email"].as_str().unwrap());
    let unlock = derive_unlock_key(a["password"].as_str().unwrap(), &salt).unwrap();
    assert!(same(&unlock, &key(&a["unlockKey"])));
    assert_eq!(
        derive_auth_verifier(&unlock),
        a["authVerifier"].as_str().unwrap()
    );
    assert_eq!(
        derive_recovery_verifier(&unlock),
        a["recoveryVerifier"].as_str().unwrap()
    );
}

#[test]
fn account_key_wrapper_round_trips() {
    let unlock = SecretKey::generate();
    let account = generate_account_key();
    let wrapped = wrap_account_key(&account, &unlock);
    assert!(same(
        &unwrap_account_key(&wrapped, &unlock).unwrap(),
        &account
    ));
    assert!(unwrap_account_key(&wrapped, &SecretKey::generate()).is_err());
}

#[test]
fn recovery_code_normalises_and_derives() {
    let v = vectors();
    let r = &v["recovery"];
    let normalized = r["normalized"].as_str().unwrap();
    assert_eq!(
        normalize_recovery_code(r["messy"].as_str().unwrap()).unwrap(),
        normalized
    );
    assert_eq!(
        normalize_recovery_code(r["code"].as_str().unwrap()).unwrap(),
        normalized
    );
    let unlock =
        derive_recovery_unlock_key(r["messy"].as_str().unwrap(), r["email"].as_str().unwrap())
            .unwrap();
    assert!(same(&unlock, &key(&r["unlockKey"])));
}

#[test]
fn recovery_code_refuses_wrong_length() {
    for e in vectors()["recovery"]["mustFail"].as_array().unwrap() {
        let input = e["input"].as_str().unwrap();
        assert_eq!(normalize_recovery_code(input), Err(Error::InvalidInput));
        assert!(derive_recovery_unlock_key(input, "a@b.c").is_err());
    }
}

#[test]
fn generated_recovery_code_is_well_formed() {
    let code = generate_recovery_code();
    let groups: Vec<&str> = code.split('-').collect();
    assert_eq!(groups.len(), 8);
    assert!(groups.iter().all(|g| g.len() == 4));
    assert_eq!(normalize_recovery_code(&code).unwrap().len(), 32);
    assert_ne!(code.as_str(), generate_recovery_code().as_str());
}

#[test]
fn passkey_salt_and_unlock_key_match() {
    let v = vectors();
    let p = &v["passkey"];
    assert_eq!(
        passkey_prf_salt().to_vec(),
        unb64(p["prfSalt"].as_str().unwrap())
    );
    let unlock = derive_passkey_unlock_key(&unb64(p["prfOutput"].as_str().unwrap())).unwrap();
    assert!(same(&unlock, &key(&p["unlockKey"])));
}

#[test]
fn passkey_refuses_short_prf_output() {
    let short = unb64(vectors()["passkey"]["shortPrfOutput"].as_str().unwrap());
    assert_eq!(short.len(), 31);
    assert!(matches!(
        derive_passkey_unlock_key(&short),
        Err(Error::InvalidInput)
    ));
}

#[test]
fn passkey_wrapper_opens() {
    let v = vectors();
    let p = &v["passkey"];
    let opened =
        unwrap_account_key_for_passkey(p["wrapped"].as_str().unwrap(), &key(&p["unlockKey"]))
            .unwrap();
    assert!(same(&opened, &key(&p["accountKey"])));

    let again = wrap_account_key_for_passkey(&opened, &key(&p["unlockKey"]));
    assert!(same(
        &unwrap_account_key_for_passkey(&again, &key(&p["unlockKey"])).unwrap(),
        &opened
    ));
}

#[test]
fn unlock_key_refuses_a_salt_that_is_not_16_bytes() {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    for len in [15usize, 17] {
        let salt = URL_SAFE_NO_PAD.encode(vec![7u8; len]);
        assert_eq!(
            derive_unlock_key("password", &salt).err(),
            Some(Error::InvalidInput),
            "{len}"
        );
    }
}
