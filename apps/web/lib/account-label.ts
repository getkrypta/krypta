import type { AppTranslator } from "./app-translator"

/** The start of an account id: neither secret nor any use for signing in. */
export function shortAccountId(userId: string): string {
  return userId.slice(0, 8)
}

/** The name of a private account in running text, as the server words it. */
export function privateAccountLabel(userId: string, t: AppTranslator): string {
  return t("privateAccount.label", { id: shortAccountId(userId) })
}
