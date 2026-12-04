import { requireCore } from "./runtime";

export function generateSymmetricKey(): string {
  return requireCore().generateSymmetricKey();
}

/**
 * A hybrid ML-KEM-768 + X25519 (X-Wing) keypair. The public key is 1216
 * bytes; the private key is X-Wing's 32-byte root seed.
 */
export function generateSealKeyPair(): { publicKey: string; privateKey: string } {
  return requireCore().generateSealKeyPair() as { publicKey: string; privateKey: string };
}

/** The public half of a seal keypair, recomputed from its private half. */
export function sealPublicKeyFromPrivate(privateKeyBase64: string): string {
  return requireCore().sealPublicKeyFromPrivate(privateKeyBase64);
}

/** Binds a form's public key into its encrypted schema. */
export function formKeyCommitment(publicKeyBase64: string): string {
  return requireCore().formKeyCommitment(publicKeyBase64);
}

/** Whether a served public key is the one a schema committed to. */
export function matchesFormKeyCommitment(publicKeyBase64: string, commitment: string): boolean {
  return requireCore().matchesFormKeyCommitment(publicKeyBase64, commitment);
}

/** The key a form's answer key and manual grades are encrypted under. */
export function deriveQuizKey(formPrivateKeyBase64: string): string {
  return requireCore().deriveQuizKey(formPrivateKeyBase64);
}

/** The owner's statement that an address was invited to a form. */
export function memberApprovalTag(
  formPrivateKeyBase64: string,
  formId: string,
  email: string,
): string {
  return requireCore().memberApprovalTag(formPrivateKeyBase64, formId, email);
}

/** Whether a stored approval tag is the owner's tag for this form and address. */
export function matchesMemberApprovalTag(
  tag: string,
  formPrivateKeyBase64: string,
  formId: string,
  email: string,
): boolean {
  return requireCore().matchesMemberApprovalTag(tag, formPrivateKeyBase64, formId, email);
}

/** A member's own record of which key a shared form seals to. */
export function formKeyPin(
  accountKeyBase64: string,
  formId: string,
  keyFingerprint: string,
): string {
  return requireCore().formKeyPin(accountKeyBase64, formId, keyFingerprint);
}

/** Whether a stored pin is this account's pin of this fingerprint for this form. */
export function matchesFormKeyPin(
  pin: string,
  accountKeyBase64: string,
  formId: string,
  keyFingerprint: string,
): boolean {
  return requireCore().matchesFormKeyPin(pin, accountKeyBase64, formId, keyFingerprint);
}
