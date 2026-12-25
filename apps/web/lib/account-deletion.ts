import { apiFetch, ApiClientError } from "./api"
import type { AppLanguage } from "./app-locale"
import type { AppTranslator } from "./app-translator"
import { describeIdentityError } from "./identity-error"
import type { IdentityProof } from "./vault-access"

/** The request went out and no usable answer came back. */
export class DeletionUnconfirmedError extends Error {
  constructor() {
    super("Account deletion was not confirmed")
    this.name = "DeletionUnconfirmedError"
  }
}

export async function deleteOwnAccount(
  reauthenticationReceipt: string
): Promise<void> {
  try {
    await apiFetch("/account", {
      method: "DELETE",
      body: JSON.stringify({
        reauthentication_receipt: reauthenticationReceipt,
      }),
    })
  } catch (error) {
    if (error instanceof ApiClientError) throw error
    throw new DeletionUnconfirmedError()
  }
}

/**
 * What to say when a deletion did not report success. The server can fail
 * after it has begun, and then finishes by itself, so an internal error or a
 * lost connection does not mean the account is still there.
 */
export function describeDeletionError(
  error: unknown,
  proof: IdentityProof["kind"],
  t: AppTranslator,
  language: AppLanguage
): string {
  if (error instanceof DeletionUnconfirmedError) {
    return t("account.delete.unconfirmed")
  }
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
      return t("account.delete.unconfirmed")
    default:
      return describeIdentityError(error, proof, t, language)
  }
}
