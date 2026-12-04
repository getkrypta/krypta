import { requireCore } from "./runtime";

/*
 * The string variants pad and the byte variants do not: a string is user
 * content whose length is meaningful, and a file's size is already public in
 * attachments.byte_size. The core does the padding, inside these functions.
 */

/** Seals to a hybrid X-Wing public key. */
export function sealBoxBytes(bytes: Uint8Array, publicKeyBase64: string): Uint8Array {
  return requireCore().sealBoxBytes(bytes, publicKeyBase64);
}

export function unsealBoxBytes(sealed: Uint8Array, privateKeyBase64: string): Uint8Array {
  return requireCore().unsealBoxBytes(sealed, privateKeyBase64);
}

export function sealBox(plaintext: string, publicKeyBase64: string): string {
  return requireCore().sealBox(plaintext, publicKeyBase64);
}

export function unsealBox(sealedBase64: string, privateKeyBase64: string): string {
  return requireCore().unsealBox(sealedBase64, privateKeyBase64);
}

/** Byte variants of encryptWithKey, for a form's header image. */
export function encryptBytesWithKey(bytes: Uint8Array, keyBase64: string): Uint8Array {
  return requireCore().encryptBytesWithKey(bytes, keyBase64);
}

export function decryptBytesWithKey(sealed: Uint8Array, keyBase64: string): Uint8Array {
  return requireCore().decryptBytesWithKey(sealed, keyBase64);
}

export function encryptWithKey(plaintext: string, keyBase64: string): string {
  return requireCore().encryptWithKey(plaintext, keyBase64);
}

export function decryptWithKey(ciphertextBase64: string, keyBase64: string): string {
  return requireCore().decryptWithKey(ciphertextBase64, keyBase64);
}
