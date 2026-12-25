import { replaceAccountCode } from "./account-code"
import { ApiClientError } from "./api"
import {
  requestReauthenticationReceipt,
  type IdentityProof,
} from "./vault-access"

/**
 * Replacing an account code, from proving who you are to the server's answer.
 *
 * The proof comes first, so nobody is asked to save a code they may not be
 * allowed to use, and saving it can outlast the receipt, which the server
 * keeps for five minutes. An old one is renewed just before it is spent.
 */

const RECEIPT_USABLE_MS = 4 * 60_000

export type ReplacementOutcome =
  | { status: "replaced"; wrappedAccountKey: string }
  /** The server refused, so the current code still works. */
  | { status: "refused"; error: ApiClientError }
  /** No answer came back. Either code may be the one that works. */
  | { status: "uncertain" }

export interface CodeReplacement {
  submit(newCode: string, accountKey: string): Promise<ReplacementOutcome>
}

export async function beginCodeReplacement(
  proof: IdentityProof,
  now: () => number = Date.now
): Promise<CodeReplacement> {
  let receipt: string | null = await requestReauthenticationReceipt(proof)
  let receivedAt = now()
  let uncertain = false

  return {
    async submit(newCode, accountKey) {
      if (receipt === null || now() - receivedAt >= RECEIPT_USABLE_MS) {
        try {
          receipt = await requestReauthenticationReceipt(proof)
          receivedAt = now()
        } catch (error) {
          // After a lost answer the old code failing may mean it is gone.
          if (uncertain) return { status: "uncertain" }
          throw error
        }
      }
      const spent = receipt
      receipt = null
      try {
        const { wrappedAccountKey } = await replaceAccountCode({
          reauthenticationReceipt: spent,
          newCode,
          accountKey,
        })
        return { status: "replaced", wrappedAccountKey }
      } catch (error) {
        const refused =
          error instanceof ApiClientError && error.code !== "internal_error"
        if (refused && !uncertain) return { status: "refused", error }
        uncertain = true
        return { status: "uncertain" }
      }
    },
  }
}
