use krypta_forms_core::{derive_form_access_salt, derive_form_access_verifier};

const FORM_ID: &str = "0192f5a0-7c1e-4b3a-9d2f-5e6a7b8c9d0e";

#[test]
fn salt_is_sixteen_bytes_and_bound_to_the_form() {
    let salt = derive_form_access_salt(FORM_ID);
    // 16 bytes in base64url without padding.
    assert_eq!(salt.len(), 22);
    assert_eq!(salt, derive_form_access_salt(FORM_ID));
    assert_ne!(salt, derive_form_access_salt("another-form-id"));
    // The form id is not normalised: case and spaces change the salt.
    assert_ne!(salt, derive_form_access_salt(&FORM_ID.to_uppercase()));
    assert_ne!(salt, derive_form_access_salt(&format!(" {FORM_ID}")));
}

#[test]
fn verifier_is_deterministic_and_uses_the_password_as_typed() {
    let verifier = derive_form_access_verifier(FORM_ID, "open sesame").unwrap();
    // 32 bytes in base64url without padding.
    assert_eq!(verifier.len(), 43);
    assert_eq!(
        verifier,
        derive_form_access_verifier(FORM_ID, "open sesame").unwrap()
    );
    assert_ne!(
        verifier,
        derive_form_access_verifier(FORM_ID, " open sesame ").unwrap()
    );
    assert_ne!(
        verifier,
        derive_form_access_verifier("another-form-id", "open sesame").unwrap()
    );
}
