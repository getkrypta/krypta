import sodium from "libsodium-wrappers-sumo";
import { sealPublicKeyFromPrivate } from "./keys";

// Frozen, all five. Changing one makes every pending link invitation, and
// every member still waiting for keys, impossible to confirm.
const INVITE_LINK_KEY_DOMAIN = "krypta:invite-link-key:v1";
const INVITE_LINK_MESSAGE_DOMAIN = "krypta:invite-link:v1";
const INVITE_TOKEN_DOMAIN = "krypta:invite-token:v1";
const INVITE_ACCEPT_KEY_DOMAIN = "krypta:invite-accept-key:v1";
const INVITE_ACCEPT_MESSAGE_DOMAIN = "krypta:invite-accept:v1";

function secretBytes(base64: string): Uint8Array {
  const bytes = sodium.from_base64(base64);
  if (bytes.length !== 32) throw new Error("malformed data");
  return bytes;
}

function domainHash(domain: string, secret: Uint8Array): Uint8Array {
  const prefix = sodium.from_string(domain);
  const input = new Uint8Array(prefix.length + secret.length);
  input.set(prefix, 0);
  input.set(secret, prefix.length);
  return sodium.crypto_generichash(32, input, null);
}

// The form id may not hold the separator, so no two pairs share a message.
function message(domain: string, formId: string, last: string): Uint8Array {
  if (formId.includes("\u0000")) throw new Error("invalid input");
  return sodium.from_string(`${domain}\u0000${formId}\u0000${last}`);
}

/**
 * The secret in an invitation link. Keyed from the owner's account key and not
 * a form key: every member holds the form keys, so a viewer could otherwise
 * work out the link of a pending editor invitation.
 */
export function inviteLinkSecret(accountKeyBase64: string, formId: string, nonce: string): string {
  secretBytes(nonce);
  const key = domainHash(INVITE_LINK_KEY_DOMAIN, secretBytes(accountKeyBase64));
  const input = message(INVITE_LINK_MESSAGE_DOMAIN, formId, nonce);
  return sodium.to_base64(sodium.crypto_generichash(32, input, key));
}

/** What the API is given in place of the secret. It cannot make a tag from it. */
export function inviteLinkToken(secretBase64: string): string {
  return sodium.to_base64(domainHash(INVITE_TOKEN_DOMAIN, secretBytes(secretBase64)));
}

function acceptTag(secretBase64: string, formId: string, publicKeyBase64: string): string {
  const key = domainHash(INVITE_ACCEPT_KEY_DOMAIN, secretBytes(secretBase64));
  const input = message(INVITE_ACCEPT_MESSAGE_DOMAIN, formId, publicKeyBase64);
  return sodium.to_base64(sodium.crypto_generichash(32, input, key));
}

/**
 * The recipient's statement of which sharing key accepted the invitation. It
 * takes the private key so the public one is never the server's copy, which
 * would have the recipient vouch for a swapped key.
 */
export function inviteAcceptTag(
  secretBase64: string,
  formId: string,
  recipientPrivateKeyBase64: string,
): string {
  return acceptTag(secretBase64, formId, sealPublicKeyFromPrivate(recipientPrivateKeyBase64));
}

/** Whether the holder of the link vouched for this exact public key. */
export function verifyInviteAcceptTag(
  secretBase64: string,
  formId: string,
  recipientPublicKeyBase64: string,
  tag: string,
): boolean {
  const expected = sodium.from_base64(acceptTag(secretBase64, formId, recipientPublicKeyBase64));
  let actual: Uint8Array;
  try {
    actual = sodium.from_base64(tag);
  } catch {
    return false;
  }
  return expected.length === actual.length && sodium.memcmp(expected, actual);
}
