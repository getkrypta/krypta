//! Writes what the Rust core produces from the inputs in the committed vectors,
//! for `packages/crypto/test/core-output.test.ts` to open with the TypeScript.
//! This is the reverse of the `vectors_*` tests: those prove Rust opens what
//! TypeScript wrote, this proves TypeScript opens what Rust wrote.
//!
//! Usage: emit_vectors <vectors.json> <output.json>
//!
//! Every key in the vectors is a throwaway, and the output holds nothing else.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use krypta_core::*;
use krypta_forms_core::*;
use serde_json::{Value, json};
use std::process::ExitCode;

fn key(v: &Value) -> SecretKey {
    SecretKey::from_base64(v.as_str().expect("a string")).expect("a 32-byte key")
}

fn s(v: &Value) -> &str {
    v.as_str().expect("a string")
}

fn b64(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

fn unb64(text: &str) -> Vec<u8> {
    URL_SAFE_NO_PAD.decode(text).expect("base64url")
}

fn emit(v: &Value) -> Result<Value> {
    let wrapped = wrap_key(&key(&v["wrap"]["rawKey"]), &key(&v["wrap"]["key"]));

    let text_key = key(&v["encryptWithKey"]["key"]);
    let encrypted: Vec<String> = v["encryptWithKey"]["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .map(|case| encrypt_with_key(s(&case["plaintext"]), &text_key))
        .collect();

    let file_bytes = unb64(s(&v["encryptBytes"]["bytes"]));
    let encrypted_bytes = encrypt_bytes_with_key(&file_bytes, &key(&v["encryptBytes"]["key"]));

    let seal = &v["sealBox"];
    let sealed_text = seal_box(s(&seal["text"]["plaintext"]), s(&seal["publicKey"]))?;
    let sealed_bytes = seal_box_bytes(&unb64(s(&seal["bytes"]["bytes"])), s(&seal["publicKey"]))?;

    let pair = generate_seal_key_pair();
    let generated_plaintext = "sealed to a key Rust generated";
    let generated_sealed = seal_box(generated_plaintext, &pair.public_key)?;

    let account_key = key(&v["sharing"]["accountKey"]);
    let record = create_account_sharing_key(&account_key);
    let sharing_private = open_sharing_private_key(&record, &account_key)?;

    let g = &v["sealedGrant"];
    let grant = seal_form_grant(
        &key(&g["formDataKey"]),
        &key(&g["formPrivateKey"]),
        s(&g["recipientPublicKey"]),
    )?;

    let m = &v["memberGrants"];
    let opened = &m["cases"]["owner_master_wrap"];
    let owner_grant = seal_owner_grant(
        &key(&opened["formDataKey"]),
        &key(&opened["formPrivateKey"]),
        &key(&m["accountKey"]),
        s(&m["formId"]),
    )?;

    let pin = form_key_pin(
        &key(&v["pin"]["accountKey"]),
        s(&v["pin"]["formId"]),
        s(&v["pin"]["fingerprint"]),
    );
    let approval = member_approval_tag(
        &key(&v["approval"]["formPrivateKey"]),
        s(&v["approval"]["formId"]),
        s(&v["approval"]["email"]),
    );

    let i = &v["invite"];
    let invite_secret =
        invite_link_secret(&key(&i["accountKey"]), s(&i["formId"]), s(&i["nonce"]))?;
    let invite_tag = invite_accept_tag(
        &invite_secret,
        s(&i["formId"]),
        &key(&i["recipientPrivateKey"]),
    )?;

    let account_code = generate_account_code();
    let challenge = unb64(s(&v["pow"]["hashes"][0]["challenge"]));

    Ok(json!({
        "wrap": { "wrapped": wrapped },
        "encryptWithKey": encrypted,
        "encryptBytes": b64(&encrypted_bytes),
        "sealBox": { "text": sealed_text, "bytes": b64(&sealed_bytes) },
        "generated": {
            "privateKey": pair.private_key.to_base64().as_str(),
            "publicKey": pair.public_key,
            "plaintext": generated_plaintext,
            "sealed": generated_sealed,
        },
        "sharing": {
            "record": {
                "sharingPublicKey": record.sharing_public_key,
                "wrappedSharingPrivateKey": record.wrapped_sharing_private_key,
                "version": record.version,
            },
            "sharingPrivateKey": sharing_private.to_base64().as_str(),
        },
        "grant": {
            "keyScheme": "account_sealed_box_v1",
            "encryptedFormDataKey": grant.encrypted_form_data_key,
            "encryptedFormPrivateKey": grant.encrypted_form_private_key,
        },
        "ownerGrant": owner_grant.encrypted_form_private_key,
        "pin": pin,
        "approval": approval,
        "recoveryCode": generate_recovery_code().as_str(),
        "invite": {
            "secret": invite_secret.to_base64().as_str(),
            "token": invite_link_token(&invite_secret),
            "acceptTag": invite_tag,
        },
        "accountCode": {
            "code": account_code.as_str(),
            "verifier": derive_code_verifier(&account_code)?,
            "unlockKey": derive_code_unlock_key(&account_code)?.to_base64().as_str(),
        },
        "powAnswer": solve_pow(&challenge, 3, 2000, 1000)?,
    }))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let [_, vectors_path, output_path] = args.as_slice() else {
        eprintln!("usage: emit_vectors <vectors.json> <output.json>");
        return ExitCode::from(2);
    };
    let text = std::fs::read_to_string(vectors_path).expect("the vectors file is readable");
    let vectors: Value = serde_json::from_str(&text).expect("the vectors file is JSON");
    let out = match emit(&vectors) {
        Ok(out) => out,
        Err(_) => {
            eprintln!("the core refused a vector input");
            return ExitCode::FAILURE;
        }
    };
    std::fs::write(output_path, out.to_string()).expect("the output file is writable");
    ExitCode::SUCCESS
}
