import { wrapAccountKey } from "@krypta/crypto"
import { loginWithCodeVerifier, openAccountCode } from "./account-code"
import { apiFetch, ApiClientError } from "./api"
import type { AppLanguage } from "./app-locale"
import type { AppTranslator } from "./app-translator"
import { describeIdentityError } from "./identity-error"
import { requestReauthenticationReceipt } from "./vault-access"

/**
 * Turning an account with an email address into a private one, for good.
 *
 * The account key is wrapped again under the new account code and never
 * replaced, so every form stays readable.
 */

/** The password was right and the two-factor code was not. */
export class SecondFactorRejectedError extends Error {
  constructor() {
    super("second factor rejected")
    this.name = "SecondFactorRejectedError"
  }
}

/** Proves the account and has a code mailed to the address to be removed. */
export async function startConversion(input: {
  email: string
  password: string
  totpCode: string | null
}): Promise<void> {
  const receipt = await requestReauthenticationReceipt({
    kind: "password",
    email: input.email,
    password: input.password,
  })
  try {
    await apiFetch("/account/convert/start", {
      method: "POST",
      body: JSON.stringify({
        reauthentication_receipt: receipt,
        ...(input.totpCode === null ? {} : { totp_code: input.totpCode }),
      }),
    })
  } catch (error) {
    if (
      input.totpCode !== null &&
      error instanceof ApiClientError &&
      error.code === "unauthorized"
    ) {
      throw new SecondFactorRejectedError()
    }
    throw error
  }
}

export type ConversionOutcome =
  | { status: "converted"; wrappedAccountKey: string }
  /** Converted, but this browser has to sign in with the new code. */
  | { status: "converted_signed_out" }
  /** The server refused, so the account is as it was. */
  | { status: "refused"; error: ApiClientError }
  /** No answer came back. The account may be either kind. */
  | { status: "uncertain" }

export async function finishConversion(input: {
  emailCode: string
  newCode: string
  accountKey: string
  /** An earlier try got no answer, so a refusal of this one proves nothing. */
  mayBeConverted: boolean
}): Promise<ConversionOutcome> {
  const { verifier, unlockKey } = await openAccountCode(input.newCode)
  try {
    const converted = await apiFetch<{ wrapped_account_key: string }>(
      "/account/convert/finish",
      {
        method: "POST",
        body: JSON.stringify({
          code: input.emailCode,
          code_verifier: verifier,
          wrapped_account_key: wrapAccountKey(input.accountKey, unlockKey),
        }),
      }
    )
    return {
      status: "converted",
      wrappedAccountKey: converted.wrapped_account_key,
    }
  } catch (error) {
    const refusal = error instanceof ApiClientError ? error : null
    // An ended session is not a plain refusal: a conversion whose answer was
    // lost ends the session too, so trying again is answered this way.
    const settled =
      !input.mayBeConverted &&
      refusal !== null &&
      refusal.code !== "internal_error" &&
      refusal.code !== "unauthorized"
    if (settled) return { status: "refused", error: refusal }
    return askWhetherTheCodeWorks(verifier, refusal)
  }
}

/** The new code signs in only if the conversion happened. */
async function askWhetherTheCodeWorks(
  verifier: string,
  refusal: ApiClientError | null
): Promise<ConversionOutcome> {
  try {
    const signedIn = await loginWithCodeVerifier(verifier)
    return "user_id" in signedIn
      ? {
          status: "converted",
          wrappedAccountKey: signedIn.wrapped_account_key,
        }
      : { status: "converted_signed_out" }
  } catch (error) {
    const codeIsUnknown =
      error instanceof ApiClientError && error.code === "unauthorized"
    // Only when the first answer was a refusal as well: a request whose answer
    // was lost may still be running.
    if (
      codeIsUnknown &&
      refusal !== null &&
      refusal.code !== "internal_error"
    ) {
      return { status: "refused", error: refusal }
    }
    return { status: "uncertain" }
  }
}

export function describeConversionError(
  error: unknown,
  t: AppTranslator,
  language: AppLanguage
): string {
  if (error instanceof SecondFactorRejectedError) return t("errors.codeInvalid")
  if (error instanceof ApiClientError) {
    switch (error.code) {
      case "email_code_rejected":
        return t("account.convert.emailCodeRejected")
      case "admin_account":
        return t("account.convert.adminAccount")
      case "membership_awaiting_keys":
        return t("account.convert.awaitingKeys")
      case "code_accounts_disabled":
        return t("account.convert.disabled")
      case "checkout_in_progress":
        return t("account.delete.checkoutInProgress")
      case "second_factor_required":
        return t("account.convert.secondFactor")
    }
  }
  return describeIdentityError(error, "password", t, language)
}
