import { requireCore } from "./runtime";

/** The one PRF salt the authenticator evaluates, for every user and credential. */
export function passkeyPrfSalt(): Uint8Array {
  return requireCore().passkeyPrfSalt();
}

/** Turns a PRF output into the key that wraps the account key. */
export function derivePasskeyUnlockKey(prfOutput: Uint8Array): string {
  return requireCore().derivePasskeyUnlockKey(prfOutput);
}

export function wrapAccountKeyForPasskey(accountKeyBase64: string, unlockKeyBase64: string): string {
  return requireCore().wrapKey(accountKeyBase64, unlockKeyBase64);
}

export function unwrapAccountKeyForPasskey(wrappedBase64: string, unlockKeyBase64: string): string {
  return requireCore().unwrapKey(wrappedBase64, unlockKeyBase64);
}
