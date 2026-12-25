import sodium from "libsodium-wrappers-sumo";
import { generateRecoveryCode, normalizeRecoveryCode } from "./recovery";

// Frozen, both of them. Changing either locks every private account out: the
// first finds the account, the second opens its account key.
const CODE_VERIFIER_DOMAIN = "krypta-code-verifier-v1";
const CODE_UNLOCK_DOMAIN = "krypta-code-unlock-v1";

/** A private account's code: 160 random bits in the recovery code's format. */
export function generateAccountCode(): string {
  return generateRecoveryCode();
}

export function normalizeAccountCode(input: string): string {
  try {
    return normalizeRecoveryCode(input);
  } catch {
    throw new Error("invalid account code");
  }
}

// No Argon2, on purpose: it makes a guessable password expensive to guess, and
// a uniform 160-bit code cannot be guessed at any speed.
function hashCode(domain: string, code: string): string {
  const input = sodium.from_string(domain + normalizeAccountCode(code));
  return sodium.to_base64(sodium.crypto_generichash(32, input, null));
}

/** What the server finds and proves the account by. It opens nothing. */
export function deriveCodeVerifier(code: string): string {
  return hashCode(CODE_VERIFIER_DOMAIN, code);
}

/** The key that wraps the account key. It never leaves the browser. */
export function deriveCodeUnlockKey(code: string): string {
  return hashCode(CODE_UNLOCK_DOMAIN, code);
}
