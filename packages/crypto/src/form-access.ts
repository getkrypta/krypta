import { ensureCryptoReady, requireCore } from "./runtime";

/**
 * The check value a form's access password is verified by. Argon2id over the
 * password exactly as typed, salted from the form id, then BLAKE2b-256: the
 * server receives only this value and never the password.
 */
export async function deriveFormAccessVerifier(formId: string, password: string): Promise<string> {
  await ensureCryptoReady();
  return requireCore().deriveFormAccessVerifier(formId, password);
}
