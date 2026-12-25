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

fn opt(v: &serde_json::Value) -> Option<String> {
    v.as_str().map(str::to_owned)
}

fn member_grant(v: &serde_json::Value) -> MemberGrant {
    MemberGrant {
        membership_state: s(&v["membership_state"]).to_owned(),
        key_scheme: opt(&v["key_scheme"]),
        encrypted_form_data_key: opt(&v["encrypted_form_data_key"]),
        encrypted_form_private_key: opt(&v["encrypted_form_private_key"]),
        key_pin: opt(&v["key_pin"]),
    }
}

fn same(a: &SecretKey, b: &SecretKey) -> bool {
    a.to_base64().as_str() == b.to_base64().as_str()
}

#[test]
fn opens_typescript_sharing_key_record() {
    let v = &vectors()["sharing"];
    let record = AccountSharingKeyRecord {
        sharing_public_key: s(&v["record"]["sharingPublicKey"]).to_owned(),
        wrapped_sharing_private_key: s(&v["record"]["wrappedSharingPrivateKey"]).to_owned(),
        version: v["record"]["version"].as_u64().unwrap() as u8,
    };
    let opened = open_sharing_private_key(&record, &key(&v["accountKey"])).unwrap();
    assert!(same(&opened, &key(&v["sharingPrivateKey"])));
    assert_eq!(
        seal_public_key_from_private(&opened),
        record.sharing_public_key
    );
    let planted = AccountSharingKeyRecord {
        wrapped_sharing_private_key: s(&v["accountKeyWrap"]).to_owned(),
        ..record
    };
    assert!(open_sharing_private_key(&planted, &key(&v["accountKey"])).is_err());
}

#[test]
fn created_sharing_key_record_opens() {
    let account_key = generate_account_key();
    let record = create_account_sharing_key(&account_key);
    assert_eq!(record.version, 2);
    let private = open_sharing_private_key(&record, &account_key).unwrap();
    assert_eq!(
        seal_public_key_from_private(&private),
        record.sharing_public_key
    );
}

#[test]
fn opens_typescript_sealed_grant() {
    let v = &vectors()["sealedGrant"];
    let grant = EncryptedFormGrant {
        encrypted_form_data_key: s(&v["grant"]["encryptedFormDataKey"]).to_owned(),
        encrypted_form_private_key: s(&v["grant"]["encryptedFormPrivateKey"]).to_owned(),
    };
    let keys = open_sealed_form_grant(&grant, &key(&v["recipientPrivateKey"])).unwrap();
    assert!(same(&keys.form_data_key, &key(&v["formDataKey"])));
    assert!(same(&keys.form_private_key, &key(&v["formPrivateKey"])));
}

#[test]
fn sealed_grant_round_trips() {
    let recipient = generate_seal_key_pair();
    let data = generate_symmetric_key();
    let private = generate_symmetric_key();
    let grant = seal_form_grant(&data, &private, &recipient.public_key).unwrap();
    let keys = open_sealed_form_grant(&grant, &recipient.private_key).unwrap();
    assert!(same(&keys.form_data_key, &data));
    assert!(same(&keys.form_private_key, &private));
}

#[test]
fn member_grant_cases_match_their_labels() {
    let v = &vectors()["memberGrants"];
    let account_key = key(&v["accountKey"]);
    let sharing = key(&v["sharingPrivateKey"]);
    let form_id = s(&v["formId"]);
    for (name, case) in v["cases"].as_object().unwrap() {
        let result = open_member_grant(
            &member_grant(&case["grant"]),
            &account_key,
            Some(&sharing),
            form_id,
        );
        match s(&case["expect"]) {
            "ok" => {
                let keys = result.unwrap_or_else(|e| panic!("{name}: {e:?}"));
                assert!(
                    same(&keys.form_data_key, &key(&case["formDataKey"])),
                    "{name}"
                );
                assert!(
                    same(&keys.form_private_key, &key(&case["formPrivateKey"])),
                    "{name}"
                );
            }
            "key_mismatch" => assert_eq!(result.err(), Some(Error::KeyMismatch), "{name}"),
            "not_ready" => assert_eq!(result.err(), Some(Error::NotReady), "{name}"),
            "unsupported" => assert_eq!(result.err(), Some(Error::Unsupported), "{name}"),
            other => panic!("unknown expectation {other}"),
        }
    }
}

#[test]
fn sealed_grant_without_sharing_key_is_not_ready() {
    let v = &vectors()["memberGrants"];
    let case = &v["cases"]["collaborator_pinned"]["grant"];
    let result = open_member_grant(
        &member_grant(case),
        &key(&v["accountKey"]),
        None,
        s(&v["formId"]),
    );
    assert_eq!(result.err(), Some(Error::NotReady));
}

#[test]
fn owner_grant_opens_without_sharing_key() {
    let v = &vectors()["memberGrants"];
    let case = &v["cases"]["owner_master_wrap"];
    let keys = open_member_grant(
        &member_grant(&case["grant"]),
        &key(&v["accountKey"]),
        None,
        s(&v["formId"]),
    )
    .unwrap();
    assert!(same(&keys.form_data_key, &key(&case["formDataKey"])));
}

#[test]
fn empty_string_keys_are_not_ready() {
    let v = &vectors()["memberGrants"];
    let mut grant = member_grant(&v["cases"]["owner_master_wrap"]["grant"]);
    let account_key = key(&v["accountKey"]);
    grant.encrypted_form_data_key = Some(String::new());
    assert_eq!(
        open_member_grant(&grant, &account_key, None, s(&v["formId"])).err(),
        Some(Error::NotReady)
    );
    let mut grant = member_grant(&v["cases"]["owner_master_wrap"]["grant"]);
    grant.encrypted_form_private_key = Some(String::new());
    assert_eq!(
        open_member_grant(&grant, &account_key, None, s(&v["formId"])).err(),
        Some(Error::NotReady)
    );
}
