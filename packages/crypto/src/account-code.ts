import { requireCore } from "./runtime";

/** A private account's code: 160 random bits in the recovery code's format. */
export function generateAccountCode(): string {
  return requireCore().generateAccountCode();
}

export function normalizeAccountCode(input: string): string {
  return requireCore().normalizeAccountCode(input);
}

/** What the server finds and proves the account by. It opens nothing. */
export function deriveCodeVerifier(code: string): string {
  return requireCore().deriveCodeVerifier(code);
}

/** The key that wraps the account key. It never leaves the browser. */
export function deriveCodeUnlockKey(code: string): string {
  return requireCore().deriveCodeUnlockKey(code);
}
