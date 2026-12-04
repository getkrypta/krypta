import { ensureCryptoReady, requireCore } from "./runtime";

export function generateRecoveryCode(): string {
  return requireCore().generateRecoveryCode();
}

export function normalizeRecoveryCode(input: string): string {
  return requireCore().normalizeRecoveryCode(input);
}

export async function deriveRecoveryUnlockKey(code: string, email: string): Promise<string> {
  await ensureCryptoReady();
  return requireCore().deriveRecoveryUnlockKey(code, email);
}
