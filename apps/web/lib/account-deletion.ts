import { apiFetch, ApiClientError } from "./api"
import type { AppLanguage } from "./app-locale"
import type { AppTranslator } from "./app-translator"
import { describeIdentityError } from "./identity-error"
import type { IdentityProof } from "./vault-access"

export async function deleteOwnAccount(
  reauthenticationReceipt: string
): Promise<void> {
  await apiFetch("/account", {
    method: "DELETE",
    body: JSON.stringify({ reauthentication_receipt: reauthenticationReceipt }),
  })
}

/** Why the account is still there, and what the person can do about it. */
export function describeDeletionError(
  error: unknown,
  proof: IdentityProof["kind"],
  t: AppTranslator,
  language: AppLanguage
): string {
  if (!(error instanceof ApiClientError)) {
    return describeIdentityError(error, proof, t, language)
  }
  switch (error.code) {
    case "second_factor_required":
      return t("account.delete.secondFactor")
    case "last_admin":
      return t("account.delete.lastAdmin")
    case "active_subscription":
      return t("account.delete.activeSubscription")
    case "shared_forms":
      return t("account.delete.sharedForms")
    case "checkout_in_progress":
      return t("account.delete.checkoutInProgress")
    case "internal_error":
      return t("account.delete.failed")
    default:
      return describeIdentityError(error, proof, t, language)
  }
}
