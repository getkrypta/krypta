"use client"

/*
 * Opening a grant unwraps or decapsulates with the user's own key, and the
 * hybrid KEM's decapsulation is not constant time. That is tolerable only
 * because it runs in the user's own browser: the cost of a timing attack there
 * is one user's own key, while a server-side path would put every account at
 * risk. This directive is what keeps that structural. Calling any of this from
 * a server component or a route handler is a build error rather than something
 * a reviewer has to catch, which is what the project guidance previously had to
 * rely on.
 */
import {
  GrantError,
  openMemberGrantKeys,
  type FormKeyScheme,
} from "@krypta/crypto"
import type { AccountSharingMaterial } from "./account-sharing-key"
import { FormKeyMismatchError } from "./load-public-form"

export interface MemberGrant {
  membership_state: "active" | "awaiting_keys"
  key_scheme: FormKeyScheme | null
  encrypted_form_data_key: string | null
  encrypted_form_private_key: string | null
  /** This member's pin of the form's key, made when they accepted. */
  key_pin: string | null
}

/**
 * Opens this member's grant for `formId`, in the Rust core, which makes the
 * checks below.
 *
 * An owner's grant is wrapped under a key made from their own account key and
 * this form's id, which nobody else can produce, so it is trusted as it opens.
 * One moved from another form, or with its columns swapped, does not open. The
 * id is lowercased because the address bar may hold it in capitals, which the
 * API accepts and the derivation would take for another form.
 *
 * A collaborator's grant is sealed to their public sharing key, and anyone able to write the database can seal
 * a private key of their own to that, so a sealed grant opens only when the
 * key inside matches the pin the member made on accepting, from the key
 * fingerprint in their invitation email. A sealed grant with no pin is refused
 * too: a missing pin is what a planted grant would look like, and there is no
 * fallback that trusts what was served. Both refusals throw
 * `FormKeyMismatchError`, so the workspace says the form cannot be trusted.
 */
export function openMemberGrant(
  grant: MemberGrant,
  accountKey: string,
  sharing: AccountSharingMaterial,
  formId: string
): { formDataKey: string; formPrivateKey: string } {
  try {
    return openMemberGrantKeys(
      grant,
      accountKey,
      sharing.sharingPrivateKey,
      formId.toLowerCase()
    )
  } catch (error) {
    if (error instanceof GrantError) {
      if (error.kind === "key_mismatch") throw new FormKeyMismatchError()
      if (error.kind === "not_ready") {
        throw new Error("Form access is not ready")
      }
      if (error.kind === "unsupported") {
        throw new Error("Unsupported form access")
      }
    }
    throw error
  }
}
