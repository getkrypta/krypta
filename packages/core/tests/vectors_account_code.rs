mod common;

use common::vectors;
use krypta_core::*;

fn s(v: &serde_json::Value) -> &str {
    v.as_str().unwrap()
}

#[test]
fn verifier_and_unlock_key_match_for_every_spelling() {
    let c = &vectors()["accountCode"];
    for spelling in [&c["code"], &c["messy"], &c["normalized"]] {
        assert_eq!(
            normalize_account_code(s(spelling)).unwrap(),
            s(&c["normalized"])
        );
        assert_eq!(
            derive_code_verifier(s(spelling)).unwrap(),
            s(&c["verifier"])
        );
        let unlock = derive_code_unlock_key(s(spelling)).unwrap();
        assert_eq!(unlock.to_base64().as_str(), s(&c["unlockKey"]));
    }
    assert_ne!(s(&c["verifier"]), s(&c["unlockKey"]));
}

#[test]
fn spaces_dashes_case_and_confusable_letters_fold_to_one_code() {
    let expected = "0011".repeat(8);
    for group in ["OoIl", "0 0-1 1", "oOLi", "\u{feff}00\t11\n"] {
        assert_eq!(normalize_account_code(&group.repeat(8)).unwrap(), expected);
    }
    // U is outside the alphabet and is kept, not folded: it finds no account.
    assert_eq!(
        normalize_account_code(&"u".repeat(32)).unwrap(),
        "U".repeat(32)
    );
}

#[test]
fn a_code_of_the_wrong_length_is_refused() {
    let v = vectors();
    let cases = v["accountCode"]["mustFail"].as_array().unwrap();
    let lengths: Vec<usize> = cases.iter().map(|c| s(&c["input"]).len()).collect();
    assert_eq!(lengths, [31, 33]);
    for input in cases.iter().map(|c| s(&c["input"])).chain([""]) {
        assert_eq!(normalize_account_code(input), Err(Error::InvalidInput));
        assert_eq!(derive_code_verifier(input), Err(Error::InvalidInput));
        assert!(matches!(
            derive_code_unlock_key(input),
            Err(Error::InvalidInput)
        ));
    }
}

#[test]
fn a_generated_code_is_eight_groups_of_four_and_wraps_an_account_key() {
    let code = generate_account_code();
    let groups: Vec<&str> = code.split('-').collect();
    assert_eq!(groups.len(), 8);
    assert!(groups.iter().all(|g| g.len() == 4));
    assert_ne!(code.as_str(), generate_account_code().as_str());

    let account_key = generate_account_key();
    let wrapped = wrap_account_key(&account_key, &derive_code_unlock_key(&code).unwrap());
    let typed = code.to_lowercase().replace('-', " ");
    let opened = unwrap_account_key(&wrapped, &derive_code_unlock_key(&typed).unwrap()).unwrap();
    assert_eq!(
        opened.to_base64().as_str(),
        account_key.to_base64().as_str()
    );
}
