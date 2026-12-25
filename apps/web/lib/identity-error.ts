import { AccountCodeFormatError } from "./account-code"
import { ApiClientError } from "./api"
import type { AppLanguage } from "./app-locale"
import type { AppTranslator } from "./app-translator"
import { describeApiError } from "./api-error-text"
import { PasskeyUnsupportedError } from "./passkey"
import type { IdentityProof } from "./vault-access"

/** The person closed the browser's passkey prompt: nothing to report. */
export function isPasskeyPromptDismissed(error: unknown): boolean {
  return error instanceof DOMException && error.name === "NotAllowedError"
}

/** What to say when someone could not prove an account is theirs. */
export function describeIdentityError(
  error: unknown,
  kind: IdentityProof["kind"],
  t: AppTranslator,
  language: AppLanguage
): string {
  if (error instanceof AccountCodeFormatError) return t("accountCode.incomplete")
  if (error instanceof PasskeyUnsupportedError) {
    return t("identity.passkeyFailed")
  }
  if (!(error instanceof ApiClientError)) return t("identity.failed")
  if (error.code === "unauthorized") {
    switch (kind) {
      case "password":
        return t("account.twoFactor.passwordRejected")
      case "passkey":
        return t("identity.passkeyFailed")
      default:
        return t("identity.codeRejected")
    }
  }
  if (error.code === "not_found" && kind === "passkey") {
    return t("identity.noPasskey")
  }
  return describeApiError(error, t, language)
}
