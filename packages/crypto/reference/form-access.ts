import sodium from "libsodium-wrappers-sumo";

// Frozen, both of them. Every password-protected form's stored hash is of a
// verifier derived under these strings: changing either one locks every
// password-protected form until its owner sets the password again.
const FORM_ACCESS_SALT_DOMAIN = "krypta-form-access-salt-v1";
const FORM_ACCESS_VERIFIER_DOMAIN = "krypta-form-access-verifier-v1";

const VERIFIER_BYTES = 32;

function concat(a: Uint8Array, b: Uint8Array): Uint8Array {
  const out = new Uint8Array(a.length + b.length);
  out.set(a, 0);
  out.set(b, a.length);
  return out;
}

/**
 * The check value a form's access password is verified by. The salt is
 * BLAKE2b-128 over a domain string and the form id, so a respondent needs
 * nothing from the server to compute it; the key is Argon2id over the
 * password exactly as typed, at the account parameters; the verifier is
 * BLAKE2b-256 over a second domain string and that key. The server receives
 * only the verifier.
 */
export async function deriveFormAccessVerifier(
  formId: string,
  password: string,
): Promise<string> {
  await sodium.ready;
  const salt = sodium.crypto_generichash(
    sodium.crypto_pwhash_SALTBYTES,
    concat(sodium.from_string(FORM_ACCESS_SALT_DOMAIN), sodium.from_string(formId)),
    null,
  );
  const key = sodium.crypto_pwhash(
    sodium.crypto_secretbox_KEYBYTES,
    sodium.from_string(password),
    salt,
    sodium.crypto_pwhash_OPSLIMIT_MODERATE,
    sodium.crypto_pwhash_MEMLIMIT_MODERATE,
    sodium.crypto_pwhash_ALG_ARGON2ID13,
  );
  return sodium.to_base64(
    sodium.crypto_generichash(
      VERIFIER_BYTES,
      concat(sodium.from_string(FORM_ACCESS_VERIFIER_DOMAIN), key),
      null,
    ),
  );
}
