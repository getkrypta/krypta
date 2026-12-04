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

#[test]
fn base32_matches_vectors() {
    let v = vectors();
    for e in v["base32"]["encode"].as_array().unwrap() {
        let bytes = unb64(e["bytes"].as_str().unwrap());
        assert_eq!(encode_base32(&bytes), e["encoded"].as_str().unwrap());
    }
    for e in v["base32"]["normalize"].as_array().unwrap() {
        assert_eq!(
            normalize_base32(e["input"].as_str().unwrap()),
            e["normalized"].as_str().unwrap()
        );
    }
}

#[test]
fn padded_length_matches_vectors() {
    for e in vectors()["paddedLength"].as_array().unwrap() {
        let length = e["length"].as_u64().unwrap() as usize;
        assert_eq!(
            padded_length(length),
            e["padded"].as_u64().unwrap() as usize
        );
    }
}

#[test]
fn pad_then_unpad_round_trips() {
    for length in [0usize, 1, 1019, 1020, 5000] {
        let content: Vec<u8> = (0..length).map(|i| (i % 251) as u8 + 1).collect();
        let padded = pad(&content);
        assert_eq!(padded.len(), padded_length(5 + length));
        assert_eq!(unpad(&padded).unwrap(), content);
    }
}

#[test]
fn unpad_refuses_malformed() {
    assert_eq!(unpad(&[1, 0, 0, 0]), Err(Error::Malformed));
    assert_eq!(unpad(&[2, 0, 0, 0, 0]), Err(Error::Malformed));
    assert_eq!(unpad(&[1, 9, 0, 0, 0, 1, 2]), Err(Error::Malformed));
    let mut padded = pad(b"abc");
    *padded.last_mut().unwrap() = 1;
    assert_eq!(unpad(&padded), Err(Error::Malformed));

    // The same refusal on a ciphertext the TypeScript produced.
    let v = vectors();
    let case = &v["mustFail"]["nonzero_padding"];
    assert_eq!(
        decrypt_with_key(case["input"].as_str().unwrap(), &key(&case["key"])),
        Err(Error::Malformed)
    );
}

#[test]
fn unwraps_typescript_wrapped_key() {
    let w = &vectors()["wrap"];
    let unwrapped = unwrap_key(w["wrapped"].as_str().unwrap(), &key(&w["key"])).unwrap();
    assert_eq!(*unwrapped.to_base64(), w["rawKey"].as_str().unwrap());
}

#[test]
fn wrap_round_trips_and_uses_fresh_nonces() {
    let (raw, master) = (SecretKey::generate(), SecretKey::generate());
    let (a, b) = (wrap_key(&raw, &master), wrap_key(&raw, &master));
    assert_ne!(a, b);
    for wrapped in [a, b] {
        assert_eq!(
            *unwrap_key(&wrapped, &master).unwrap().to_base64(),
            *raw.to_base64()
        );
    }
    assert_eq!(
        unwrap_key(&wrap_key(&raw, &master), &raw).err(),
        Some(Error::Open)
    );
}

#[test]
fn decrypts_typescript_text() {
    let e = &vectors()["encryptWithKey"];
    let k = key(&e["key"]);
    let cases = e["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 3);
    for c in cases {
        assert_eq!(
            decrypt_with_key(c["ciphertext"].as_str().unwrap(), &k).unwrap(),
            c["plaintext"].as_str().unwrap()
        );
    }
    let round = encrypt_with_key("hello", &k);
    assert_eq!(decrypt_with_key(&round, &k).unwrap(), "hello");
}

#[test]
fn decrypts_typescript_bytes() {
    let e = &vectors()["encryptBytes"];
    let k = key(&e["key"]);
    let sealed = unb64(e["ciphertext"].as_str().unwrap());
    let bytes = unb64(e["bytes"].as_str().unwrap());
    assert_eq!(decrypt_bytes_with_key(&sealed, &k).unwrap(), bytes);
    let round = encrypt_bytes_with_key(&bytes, &k);
    assert_eq!(round.len(), bytes.len() + 24 + 16);
    assert_eq!(decrypt_bytes_with_key(&round, &k).unwrap(), bytes);
}

#[test]
fn refuses_tampered_and_legacy_ciphertext() {
    let v = vectors();
    let tampered = &v["mustFail"]["flipped_ciphertext"];
    assert_eq!(tampered["kind"], "decryptWithKey");
    assert_eq!(
        decrypt_with_key(tampered["input"].as_str().unwrap(), &key(&tampered["key"])),
        Err(Error::Open)
    );
    let legacy = &v["mustFail"]["legacy_unpadded"];
    assert_eq!(legacy["kind"], "decryptWithKey");
    assert_eq!(
        decrypt_with_key(legacy["input"].as_str().unwrap(), &key(&legacy["key"])),
        Err(Error::Malformed)
    );
}

#[test]
fn secret_key_debug_hides_bytes() {
    assert_eq!(format!("{:?}", SecretKey::generate()), "SecretKey(..)");
}
