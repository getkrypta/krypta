import sodium from "libsodium-wrappers-sumo";
import { wrapKey } from "./wrap";

// Frozen, both. Changing one makes every form unreadable to its owner.
const OWNER_GRANT_KEY_DOMAIN = "krypta:owner-grant-key:v1";
const OWNER_GRANT_MESSAGE_DOMAIN = "krypta:owner-grant:v1";

const FORM_KEY_BYTES = 32;

function ownerGrantKey(accountKeyBase64: string, formId: string): Uint8Array {
  if (formId === "" || formId.includes("\u0000")) throw new Error("invalid input");
  const domain = sodium.from_string(OWNER_GRANT_KEY_DOMAIN);
  const accountKey = sodium.from_base64(accountKeyBase64);
  const input = new Uint8Array(domain.length + accountKey.length);
  input.set(domain, 0);
  input.set(accountKey, domain.length);
  const key = sodium.crypto_generichash(32, input, null);
  const message = sodium.from_string(`${OWNER_GRANT_MESSAGE_DOMAIN}\u0000${formId}`);
  return sodium.crypto_generichash(32, message, key);
}

/**
 * An owner's own grant: the private key then the data key, 64 bytes in one
 * secretbox, under a key made from the account key and the form id. The
 * data-key column is stored by the API and read by nobody.
 */
export function sealOwnerGrant(
  formDataKey: string,
  formPrivateKey: string,
  accountKey: string,
  formId: string,
): { encryptedFormDataKey: string; encryptedFormPrivateKey: string } {
  const key = ownerGrantKey(accountKey, formId);
  const both = new Uint8Array(FORM_KEY_BYTES * 2);
  both.set(sodium.from_base64(formPrivateKey), 0);
  both.set(sodium.from_base64(formDataKey), FORM_KEY_BYTES);
  const nonce = sodium.randombytes_buf(sodium.crypto_secretbox_NONCEBYTES);
  const box = sodium.crypto_secretbox_easy(both, nonce, key);
  return {
    encryptedFormDataKey: wrapKey(formDataKey, sodium.to_base64(key)),
    encryptedFormPrivateKey: sodium.to_base64(new Uint8Array([...nonce, ...box])),
  };
}

/** Throws for anything but both keys wrapped for this form. */
export function openOwnerGrant(
  encryptedFormPrivateKey: string,
  accountKey: string,
  formId: string,
): { formDataKey: string; formPrivateKey: string } {
  const sealed = sodium.from_base64(encryptedFormPrivateKey);
  const both = sodium.crypto_secretbox_open_easy(
    sealed.slice(sodium.crypto_secretbox_NONCEBYTES),
    sealed.slice(0, sodium.crypto_secretbox_NONCEBYTES),
    ownerGrantKey(accountKey, formId),
  );
  if (both.length !== FORM_KEY_BYTES * 2) throw new Error("Unbound form grant");
  return {
    formPrivateKey: sodium.to_base64(both.subarray(0, FORM_KEY_BYTES)),
    formDataKey: sodium.to_base64(both.subarray(FORM_KEY_BYTES)),
  };
}
