import type { AppTranslator } from "./app-translator"

/**
 * The end of an account id: neither secret nor any use for signing in. The
 * end rather than the start, because an account that began with an email has a
 * time-based id, whose start says when it was made.
 */
export function shortAccountId(userId: string): string {
  return userId.slice(-8)
}

/** The reader's own private account in running text, as the server words it. */
export function privateAccountLabel(userId: string, t: AppTranslator): string {
  return shortNameLabel(shortAccountId(userId), t)
}

/** Someone else's private account, by the short name the server sent for it. */
export function shortNameLabel(shortName: string, t: AppTranslator): string {
  return t("privateAccount.label", { id: shortName })
}
