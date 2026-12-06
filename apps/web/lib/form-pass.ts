/*
 * The pass a password-locked form hands out once the right password is given.
 * It is kept in sessionStorage, so it lasts as long as this tab and no longer,
 * and it travels in a request header rather than a cookie: the privacy page
 * lists every cookie this site sets, and a pass is not one of them.
 *
 * Storage can be blocked (a private window, a strict browser setting). Every
 * access is guarded, and a respondent who cannot keep a pass is simply asked
 * for the password again on the next load.
 */

const PREFIX = "krypta:form-pass:"

export function readFormPass(formId: string): string | null {
  try {
    return window.sessionStorage.getItem(PREFIX + formId)
  } catch {
    return null
  }
}

export function storeFormPass(formId: string, pass: string): void {
  try {
    window.sessionStorage.setItem(PREFIX + formId, pass)
  } catch {
    // Kept for this page view only; the next load asks again.
  }
}

export function forgetFormPass(formId: string): void {
  try {
    window.sessionStorage.removeItem(PREFIX + formId)
  } catch {
    // Nothing stored, nothing to remove.
  }
}

/**
 * The headers that let a request through a locked form's gate: the pass from
 * this tab, and on the edit page the response's edit token, which the server
 * accepts in place of a pass because only someone who already got in holds
 * one. An unlocked form ignores both.
 */
export function formAccessHeaders(
  formId: string,
  editToken: string | null = null
): Record<string, string> {
  const headers: Record<string, string> = {}
  const pass = readFormPass(formId)
  if (pass !== null) headers["X-Form-Pass"] = pass
  if (editToken !== null) headers["X-Response-Token"] = editToken
  return headers
}
