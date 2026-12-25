//! Browser bindings for `krypta-core`. One function per entry in the
//! TypeScript API of `packages/crypto`, and nothing else is exported.
//!
//! Keys cross the boundary as base64 strings and bytes as `Uint8Array`, the
//! same shapes the TypeScript functions take. Every binding returns a
//! `JsError`, never a panic message, and no message carries key or plaintext
//! material. Messages the TypeScript reference throws are kept word for word.
//!
//! The markdown reader and the create-form request are not here: they are in
//! `krypta-core-forms-wasm` (`packages/crypto/wasm-forms/`), a second module
//! only a form creator's pages load, so this one stays small for every page
//! that needs it, a respondent's included.
//!
//! Like the core, this runs only in the user's own browser with the user's own
//! key: the KEM makes no constant-time claim (see "Sealing to a public key" in
//! the root CLAUDE.md).

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use js_sys::{Object, Reflect};
use krypta_core::{AccountSharingKeyRecord, Error, FormKeys, SecretKey};
use krypta_forms_core::MemberGrant;
use wasm_bindgen::prelude::*;
use zeroize::Zeroizing;

// getrandom backends: see Cargo.toml. They are linked for their features only.
use getrandom_02 as _;
use getrandom_03 as _;
use getrandom_04 as _;

fn generic(e: Error) -> JsError {
    JsError::new(match e {
        Error::Decode => "invalid encoded value",
        Error::Open => "could not open the data",
        Error::Malformed => "malformed data",
        Error::InvalidInput => "invalid input",
        Error::NotReady => "not ready",
        Error::KeyMismatch => "key mismatch",
        Error::Unsupported => "unsupported",
    })
}

/// Like `generic`, but names what a malformed payload was, as the TypeScript
/// does. A wrong seal tag reads "unsupported seal format".
fn with_malformed(e: Error, message: &'static str) -> JsError {
    match e {
        Error::Malformed => JsError::new(message),
        Error::Unsupported => JsError::new("unsupported seal format"),
        other => generic(other),
    }
}

fn key(b64: &str) -> Result<SecretKey, JsError> {
    SecretKey::from_base64(b64).map_err(generic)
}

fn object(fields: &[(&str, JsValue)]) -> Object {
    let out = Object::new();
    for (name, value) in fields {
        // Setting a property on a fresh plain object cannot fail.
        let _ = Reflect::set(&out, &JsValue::from_str(name), value);
    }
    out
}

fn s(text: &str) -> JsValue {
    JsValue::from_str(text)
}

#[wasm_bindgen(js_name = deriveVaultSalt)]
pub fn derive_vault_salt(email: &str) -> String {
    krypta_core::derive_vault_salt(email)
}

#[wasm_bindgen(js_name = deriveRecoverySalt)]
pub fn derive_recovery_salt(email: &str) -> String {
    krypta_core::derive_recovery_salt(email)
}

#[wasm_bindgen(js_name = deriveUnlockKey)]
pub fn derive_unlock_key(secret: &str, salt_b64: &str) -> Result<String, JsError> {
    let unlock = krypta_core::derive_unlock_key(secret, salt_b64).map_err(generic)?;
    Ok(unlock.to_base64().to_string())
}

#[wasm_bindgen(js_name = deriveAuthVerifier)]
pub fn derive_auth_verifier(unlock_key_b64: &str) -> Result<String, JsError> {
    Ok(krypta_core::derive_auth_verifier(&key(unlock_key_b64)?))
}

#[wasm_bindgen(js_name = deriveRecoveryVerifier)]
pub fn derive_recovery_verifier(unlock_key_b64: &str) -> Result<String, JsError> {
    Ok(krypta_core::derive_recovery_verifier(&key(unlock_key_b64)?))
}

#[wasm_bindgen(js_name = generateSymmetricKey)]
pub fn generate_symmetric_key() -> String {
    krypta_core::generate_symmetric_key()
        .to_base64()
        .to_string()
}

#[wasm_bindgen(js_name = generateAccountKey)]
pub fn generate_account_key() -> String {
    krypta_core::generate_account_key().to_base64().to_string()
}

#[wasm_bindgen(js_name = wrapKey)]
pub fn wrap_key(raw_b64: &str, master_b64: &str) -> Result<String, JsError> {
    Ok(krypta_core::wrap_key(&key(raw_b64)?, &key(master_b64)?))
}

#[wasm_bindgen(js_name = unwrapKey)]
pub fn unwrap_key(wrapped_b64: &str, master_b64: &str) -> Result<String, JsError> {
    let raw = krypta_core::unwrap_key(wrapped_b64, &key(master_b64)?).map_err(generic)?;
    Ok(raw.to_base64().to_string())
}

#[wasm_bindgen(js_name = encodeBase32)]
pub fn encode_base32(bytes: &[u8]) -> String {
    krypta_core::encode_base32(bytes)
}

#[wasm_bindgen(js_name = normalizeBase32)]
pub fn normalize_base32(text: &str) -> String {
    krypta_core::normalize_base32(text)
}

#[wasm_bindgen(js_name = generateRecoveryCode)]
pub fn generate_recovery_code() -> String {
    krypta_core::generate_recovery_code().to_string()
}

#[wasm_bindgen(js_name = normalizeRecoveryCode)]
pub fn normalize_recovery_code(input: &str) -> Result<String, JsError> {
    krypta_core::normalize_recovery_code(input).map_err(|_| JsError::new("invalid recovery code"))
}

#[wasm_bindgen(js_name = deriveRecoveryUnlockKey)]
pub fn derive_recovery_unlock_key(code: &str, email: &str) -> Result<String, JsError> {
    let unlock = krypta_core::derive_recovery_unlock_key(code, email)
        .map_err(|_| JsError::new("invalid recovery code"))?;
    Ok(unlock.to_base64().to_string())
}

#[wasm_bindgen(js_name = generateAccountCode)]
pub fn generate_account_code() -> String {
    krypta_core::generate_account_code().to_string()
}

fn invalid_account_code(_: Error) -> JsError {
    JsError::new("invalid account code")
}

#[wasm_bindgen(js_name = normalizeAccountCode)]
pub fn normalize_account_code(input: &str) -> Result<String, JsError> {
    krypta_core::normalize_account_code(input).map_err(invalid_account_code)
}

#[wasm_bindgen(js_name = deriveCodeVerifier)]
pub fn derive_code_verifier(code: &str) -> Result<String, JsError> {
    krypta_core::derive_code_verifier(code).map_err(invalid_account_code)
}

#[wasm_bindgen(js_name = deriveCodeUnlockKey)]
pub fn derive_code_unlock_key(code: &str) -> Result<String, JsError> {
    let unlock = krypta_core::derive_code_unlock_key(code).map_err(invalid_account_code)?;
    Ok(unlock.to_base64().to_string())
}

/// `start` and the answer are `BigInt` in JavaScript; the wrapper converts.
#[wasm_bindgen(js_name = solvePow)]
pub fn solve_pow(
    challenge_b64: &str,
    difficulty: u32,
    start: u64,
    tries: u32,
) -> Result<Option<u64>, JsError> {
    let challenge = URL_SAFE_NO_PAD
        .decode(challenge_b64)
        .map_err(|_| generic(Error::Decode))?;
    krypta_core::solve_pow(&challenge, difficulty, start, tries).map_err(generic)
}

/// Returns `{ publicKey, privateKey }`.
#[wasm_bindgen(js_name = generateSealKeyPair)]
pub fn generate_seal_key_pair() -> Object {
    let pair = krypta_core::generate_seal_key_pair();
    object(&[
        ("publicKey", s(&pair.public_key)),
        ("privateKey", s(&pair.private_key.to_base64())),
    ])
}

#[wasm_bindgen(js_name = sealPublicKeyFromPrivate)]
pub fn seal_public_key_from_private(private_key_b64: &str) -> Result<String, JsError> {
    Ok(krypta_core::seal_public_key_from_private(&key(
        private_key_b64,
    )?))
}

#[wasm_bindgen(js_name = formKeyCommitment)]
pub fn form_key_commitment(public_key_b64: &str) -> Result<String, JsError> {
    krypta_forms_core::form_key_commitment(public_key_b64).map_err(generic)
}

#[wasm_bindgen(js_name = matchesFormKeyCommitment)]
pub fn matches_form_key_commitment(public_key_b64: &str, commitment: &str) -> bool {
    krypta_forms_core::matches_form_key_commitment(public_key_b64, commitment)
}

#[wasm_bindgen(js_name = formKeyFingerprint)]
pub fn form_key_fingerprint(form_private_key_b64: &str) -> Result<String, JsError> {
    Ok(krypta_forms_core::form_key_fingerprint(&key(
        form_private_key_b64,
    )?))
}

#[wasm_bindgen(js_name = deriveQuizKey)]
pub fn derive_quiz_key(form_private_key_b64: &str) -> Result<String, JsError> {
    Ok(
        krypta_forms_core::derive_quiz_key(&key(form_private_key_b64)?)
            .to_base64()
            .to_string(),
    )
}

#[wasm_bindgen(js_name = memberApprovalTag)]
pub fn member_approval_tag(
    form_private_key_b64: &str,
    form_id: &str,
    email: &str,
) -> Result<String, JsError> {
    Ok(krypta_forms_core::member_approval_tag(
        &key(form_private_key_b64)?,
        form_id,
        email,
    ))
}

#[wasm_bindgen(js_name = matchesMemberApprovalTag)]
pub fn matches_member_approval_tag(
    tag: &str,
    form_private_key_b64: &str,
    form_id: &str,
    email: &str,
) -> bool {
    // An unreadable key can match nothing, as in the TypeScript.
    key(form_private_key_b64)
        .map(|k| krypta_forms_core::matches_member_approval_tag(tag, &k, form_id, email))
        .unwrap_or(false)
}

#[wasm_bindgen(js_name = formKeyPin)]
pub fn form_key_pin(
    account_key_b64: &str,
    form_id: &str,
    key_fingerprint: &str,
) -> Result<String, JsError> {
    Ok(krypta_forms_core::form_key_pin(
        &key(account_key_b64)?,
        form_id,
        key_fingerprint,
    ))
}

#[wasm_bindgen(js_name = matchesFormKeyPin)]
pub fn matches_form_key_pin(
    pin: &str,
    account_key_b64: &str,
    form_id: &str,
    key_fingerprint: &str,
) -> bool {
    key(account_key_b64)
        .map(|k| krypta_forms_core::matches_form_key_pin(pin, &k, form_id, key_fingerprint))
        .unwrap_or(false)
}

// The invitation functions are in this module, not the forms one, because the
// recipient's page and the owner's dashboard load only this module.
#[wasm_bindgen(js_name = inviteLinkSecret)]
pub fn invite_link_secret(
    account_key_b64: &str,
    form_id: &str,
    nonce_b64: &str,
) -> Result<String, JsError> {
    let secret = krypta_forms_core::invite_link_secret(&key(account_key_b64)?, form_id, nonce_b64)
        .map_err(generic)?;
    Ok(secret.to_base64().to_string())
}

#[wasm_bindgen(js_name = inviteLinkToken)]
pub fn invite_link_token(secret_b64: &str) -> Result<String, JsError> {
    Ok(krypta_forms_core::invite_link_token(&key(secret_b64)?))
}

#[wasm_bindgen(js_name = inviteAcceptTag)]
pub fn invite_accept_tag(
    secret_b64: &str,
    form_id: &str,
    recipient_private_key_b64: &str,
) -> Result<String, JsError> {
    krypta_forms_core::invite_accept_tag(
        &key(secret_b64)?,
        form_id,
        &key(recipient_private_key_b64)?,
    )
    .map_err(generic)
}

#[wasm_bindgen(js_name = verifyInviteAcceptTag)]
pub fn verify_invite_accept_tag(
    secret_b64: &str,
    form_id: &str,
    recipient_public_key_b64: &str,
    tag: &str,
) -> Result<bool, JsError> {
    krypta_forms_core::verify_invite_accept_tag(
        &key(secret_b64)?,
        form_id,
        recipient_public_key_b64,
        tag,
    )
    .map_err(generic)
}

// In this module, not the forms one, because a respondent's page derives it
// and respondent pages load only this module.
#[wasm_bindgen(js_name = deriveFormAccessVerifier)]
pub fn derive_form_access_verifier(form_id: &str, password: &str) -> Result<String, JsError> {
    krypta_forms_core::derive_form_access_verifier(form_id, password).map_err(generic)
}

#[wasm_bindgen(js_name = passkeyPrfSalt)]
pub fn passkey_prf_salt() -> Vec<u8> {
    krypta_core::passkey_prf_salt().to_vec()
}

#[wasm_bindgen(js_name = derivePasskeyUnlockKey)]
pub fn derive_passkey_unlock_key(prf_bytes: &[u8]) -> Result<String, JsError> {
    let unlock = krypta_core::derive_passkey_unlock_key(prf_bytes)
        .map_err(|_| JsError::new("passkey PRF output is too short to derive an unlock key"))?;
    Ok(unlock.to_base64().to_string())
}

#[wasm_bindgen(js_name = sealBox)]
pub fn seal_box(plaintext: &str, public_key_b64: &str) -> Result<String, JsError> {
    krypta_core::seal_box(plaintext, public_key_b64).map_err(generic)
}

/// Unseals text step by step so each failure keeps the TypeScript's message:
/// a bad seal is "malformed sealed payload" or "unsupported seal format", and
/// a payload that opens but is badly padded is "malformed padded payload".
fn unseal_text(sealed_b64: &str, private_key: &SecretKey) -> Result<Zeroizing<String>, JsError> {
    let sealed = URL_SAFE_NO_PAD
        .decode(sealed_b64)
        .map_err(|_| generic(Error::Decode))?;
    let opened = Zeroizing::new(
        krypta_core::unseal_box_bytes(&sealed, private_key)
            .map_err(|e| with_malformed(e, "malformed sealed payload"))?,
    );
    let plaintext = Zeroizing::new(
        krypta_core::unpad(&opened).map_err(|e| with_malformed(e, "malformed padded payload"))?,
    );
    let text =
        std::str::from_utf8(&plaintext).map_err(|_| JsError::new("malformed padded payload"))?;
    Ok(Zeroizing::new(text.to_owned()))
}

#[wasm_bindgen(js_name = unsealBox)]
pub fn unseal_box(sealed_b64: &str, private_key_b64: &str) -> Result<String, JsError> {
    unseal_text(sealed_b64, &key(private_key_b64)?).map(|text| text.to_string())
}

#[wasm_bindgen(js_name = sealBoxBytes)]
pub fn seal_box_bytes(bytes: &[u8], public_key_b64: &str) -> Result<Vec<u8>, JsError> {
    krypta_core::seal_box_bytes(bytes, public_key_b64).map_err(generic)
}

#[wasm_bindgen(js_name = unsealBoxBytes)]
pub fn unseal_box_bytes(sealed: &[u8], private_key_b64: &str) -> Result<Vec<u8>, JsError> {
    krypta_core::unseal_box_bytes(sealed, &key(private_key_b64)?)
        .map_err(|e| with_malformed(e, "malformed sealed payload"))
}

#[wasm_bindgen(js_name = encryptWithKey)]
pub fn encrypt_with_key(plaintext: &str, key_b64: &str) -> Result<String, JsError> {
    Ok(krypta_core::encrypt_with_key(plaintext, &key(key_b64)?))
}

#[wasm_bindgen(js_name = decryptWithKey)]
pub fn decrypt_with_key(ciphertext_b64: &str, key_b64: &str) -> Result<String, JsError> {
    krypta_core::decrypt_with_key(ciphertext_b64, &key(key_b64)?)
        .map_err(|e| with_malformed(e, "malformed padded payload"))
}

#[wasm_bindgen(js_name = encryptBytesWithKey)]
pub fn encrypt_bytes_with_key(bytes: &[u8], key_b64: &str) -> Result<Vec<u8>, JsError> {
    Ok(krypta_core::encrypt_bytes_with_key(bytes, &key(key_b64)?))
}

#[wasm_bindgen(js_name = decryptBytesWithKey)]
pub fn decrypt_bytes_with_key(sealed: &[u8], key_b64: &str) -> Result<Vec<u8>, JsError> {
    krypta_core::decrypt_bytes_with_key(sealed, &key(key_b64)?).map_err(generic)
}

/// Returns `{ sharingPublicKey, wrappedSharingPrivateKey, version }`.
#[wasm_bindgen(js_name = createAccountSharingKey)]
pub fn create_account_sharing_key(account_key_b64: &str) -> Result<Object, JsError> {
    let record = krypta_core::create_account_sharing_key(&key(account_key_b64)?);
    Ok(object(&[
        ("sharingPublicKey", s(&record.sharing_public_key)),
        (
            "wrappedSharingPrivateKey",
            s(&record.wrapped_sharing_private_key),
        ),
        ("version", JsValue::from_f64(f64::from(record.version))),
    ]))
}

#[wasm_bindgen(js_name = openSharingPrivateKey)]
pub fn open_sharing_private_key(
    public_key: &str,
    wrapped_private_key: &str,
    version: u8,
    account_key_b64: &str,
) -> Result<String, JsError> {
    let record = AccountSharingKeyRecord {
        sharing_public_key: public_key.to_owned(),
        wrapped_sharing_private_key: wrapped_private_key.to_owned(),
        version,
    };
    let private =
        krypta_core::open_sharing_private_key(&record, &key(account_key_b64)?).map_err(generic)?;
    Ok(private.to_base64().to_string())
}

fn form_keys_object(keys: &FormKeys) -> Object {
    object(&[
        ("formDataKey", s(&keys.form_data_key.to_base64())),
        ("formPrivateKey", s(&keys.form_private_key.to_base64())),
    ])
}

/// Returns `{ encryptedFormDataKey, encryptedFormPrivateKey }`.
#[wasm_bindgen(js_name = sealFormGrant)]
pub fn seal_form_grant(
    data_key_b64: &str,
    private_key_b64: &str,
    recipient_public_key: &str,
) -> Result<Object, JsError> {
    let grant = krypta_core::seal_form_grant(
        &key(data_key_b64)?,
        &key(private_key_b64)?,
        recipient_public_key,
    )
    .map_err(generic)?;
    Ok(object(&[
        ("encryptedFormDataKey", s(&grant.encrypted_form_data_key)),
        (
            "encryptedFormPrivateKey",
            s(&grant.encrypted_form_private_key),
        ),
    ]))
}

/// Returns `{ formDataKey, formPrivateKey }`.
///
/// This composes `unseal_text` rather than calling
/// `krypta_core::open_sealed_form_grant`, because the core reports a bad seal
/// and bad padding as the same `Error::Malformed`, and the reference's messages
/// ("malformed sealed payload", "malformed padded payload") tell them apart.
/// Any check added to the core's `open_sealed_form_grant` must also be added
/// here, or this binding bypasses it. Both keys come from the combined
/// private-key box, as in the core; the data-key box is never opened.
#[wasm_bindgen(js_name = openSealedFormGrant)]
pub fn open_sealed_form_grant(
    _enc_data_key: &str,
    enc_private_key: &str,
    sharing_private_key_b64: &str,
) -> Result<Object, JsError> {
    let sharing = key(sharing_private_key_b64)?;
    let both = unseal_text(enc_private_key, &sharing)?;
    let keys = krypta_core::split_form_keys(&both).map_err(|e| match e {
        Error::KeyMismatch => JsError::new("Unbound form grant"),
        _ => generic(e),
    })?;
    Ok(form_keys_object(&keys))
}

/// Returns `{ formDataKey, formPrivateKey }`. A failure carries exactly one of
/// `not_ready`, `key_mismatch`, `unsupported` or `malformed`, so the caller can
/// tell the kinds apart without parsing prose.
#[wasm_bindgen(js_name = openMemberGrant)]
#[allow(clippy::too_many_arguments)]
pub fn open_member_grant(
    state: &str,
    scheme: Option<String>,
    enc_data_key: Option<String>,
    enc_private_key: Option<String>,
    pin: Option<String>,
    account_key_b64: &str,
    sharing_private_key_b64: Option<String>,
    form_id: &str,
) -> Result<Object, JsError> {
    let kind = |e: Error| {
        JsError::new(match e {
            Error::NotReady => "not_ready",
            Error::KeyMismatch => "key_mismatch",
            Error::Unsupported => "unsupported",
            _ => "malformed",
        })
    };
    let account_key = key(account_key_b64).map_err(|_| kind(Error::Malformed))?;
    let sharing = sharing_private_key_b64
        .as_deref()
        .map(SecretKey::from_base64)
        .transpose()
        .map_err(kind)?;
    let grant = MemberGrant {
        membership_state: state.to_owned(),
        key_scheme: scheme,
        encrypted_form_data_key: enc_data_key,
        encrypted_form_private_key: enc_private_key,
        key_pin: pin,
    };
    let keys =
        krypta_forms_core::open_member_grant(&grant, &account_key, sharing.as_ref(), form_id)
            .map_err(kind)?;
    Ok(form_keys_object(&keys))
}
