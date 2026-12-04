import { ensureCryptoReady, requireCore } from "./runtime";

export function deriveVaultSalt(email: string): string {
  return requireCore().deriveVaultSalt(email);
}

export function deriveRecoverySalt(email: string): string {
  return requireCore().deriveRecoverySalt(email);
}

/** Argon2id at the same MODERATE cost the vault key has always used. */
export async function deriveUnlockKey(secret: string, saltBase64: string): Promise<string> {
  await ensureCryptoReady();
  return requireCore().deriveUnlockKey(secret, saltBase64);
}

export function deriveAuthVerifier(unlockKeyBase64: string): string {
  return requireCore().deriveAuthVerifier(unlockKeyBase64);
}

export function deriveRecoveryVerifier(unlockKeyBase64: string): string {
  return requireCore().deriveRecoveryVerifier(unlockKeyBase64);
}

export function generateAccountKey(): string {
  return requireCore().generateAccountKey();
}

export function wrapAccountKey(accountKeyBase64: string, unlockKeyBase64: string): string {
  return requireCore().wrapKey(accountKeyBase64, unlockKeyBase64);
}

export function unwrapAccountKey(wrappedBase64: string, unlockKeyBase64: string): string {
  return requireCore().unwrapKey(wrappedBase64, unlockKeyBase64);
}
