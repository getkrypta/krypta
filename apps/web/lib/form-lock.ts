import {
  decryptWithKey,
  deriveFormAccessVerifier,
  encryptWithKey,
  type FormTheme,
} from "@krypta/crypto"
import { apiFetch } from "./api"
import { normalizeFormTheme } from "./form-theme"
import { storeFormPass } from "./form-pass"

/*
 * A locked form serves no title, questions or key until the password is
 * given, but its password screen should still look like the form and speak
 * its language. Both live in the theme, which lives in the schema, so the
 * theme alone is kept beside it as a second ciphertext under the same link
 * key. The server can no more read it than the schema.
 */
export function sealLockScreen(theme: FormTheme, formDataKey: string): string {
  return encryptWithKey(JSON.stringify(theme), formDataKey)
}

export function openLockScreen(
  ciphertext: string,
  schemaKey: string
): FormTheme {
  return normalizeFormTheme(JSON.parse(decryptWithKey(ciphertext, schemaKey)))
}

/**
 * The value the server checks a form password against. Derived in this
 * browser with Argon2id, salted by the form id, so the password itself never
 * leaves the page and a captured request is not a cheap way to try guesses.
 */
export function formAccessVerifier(
  formId: string,
  password: string
): Promise<string> {
  return deriveFormAccessVerifier(formId, password)
}

/** Trades the password for a pass and keeps the pass for this tab. */
export async function unlockForm(
  formId: string,
  password: string
): Promise<void> {
  const verifier = await formAccessVerifier(formId, password)
  const { pass } = await apiFetch<{ pass: string }>(`/forms/${formId}/unlock`, {
    method: "POST",
    body: JSON.stringify({ verifier }),
  })
  storeFormPass(formId, pass)
}

/** The shortest password the settings accept. A client-side rule only: the server receives a derived value and has no length to measure. */
export const MIN_FORM_PASSWORD_LENGTH = 4
