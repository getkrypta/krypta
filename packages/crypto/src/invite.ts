import { requireCore } from "./runtime";

/**
 * The secret in an invitation link, from the owner's account key. The nonce is
 * 32 random bytes as base64url, which `generateSymmetricKey` returns, stored
 * with the invitation so the owner can derive the secret again.
 */
export function inviteLinkSecret(accountKeyBase64: string, formId: string, nonce: string): string {
  return requireCore().inviteLinkSecret(accountKeyBase64, formId, nonce);
}

/** What the API is given in place of the secret. It cannot make a tag from it. */
export function inviteLinkToken(secretBase64: string): string {
  return requireCore().inviteLinkToken(secretBase64);
}

/** The recipient's statement of which sharing key accepted the invitation. */
export function inviteAcceptTag(
  secretBase64: string,
  formId: string,
  recipientPrivateKeyBase64: string,
): string {
  return requireCore().inviteAcceptTag(secretBase64, formId, recipientPrivateKeyBase64);
}

/**
 * Whether the holder of the link vouched for this exact public key, which is
 * the one the owner must then seal to.
 */
export function verifyInviteAcceptTag(
  secretBase64: string,
  formId: string,
  recipientPublicKeyBase64: string,
  tag: string,
): boolean {
  return requireCore().verifyInviteAcceptTag(secretBase64, formId, recipientPublicKeyBase64, tag);
}
