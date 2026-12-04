import { requireCore } from "./runtime";

/** A form membership as the API serves it, field for field. */
export type MemberGrantWire = {
  membership_state: string;
  key_scheme: string | null;
  encrypted_form_data_key: string | null;
  encrypted_form_private_key: string | null;
  key_pin: string | null;
};

export type GrantErrorKind = "not_ready" | "key_mismatch" | "unsupported" | "malformed";

const MESSAGES: Record<GrantErrorKind, string> = {
  not_ready: "the form keys have not been provisioned yet",
  key_mismatch: "the form grant does not match its pin",
  unsupported: "unsupported form grant",
  malformed: "malformed form grant",
};

function isKind(value: string): value is GrantErrorKind {
  return Object.hasOwn(MESSAGES, value);
}

/** Why a member grant did not open, as a kind the caller can branch on. */
export class GrantError extends Error {
  readonly kind: GrantErrorKind;

  constructor(kind: GrantErrorKind) {
    super(MESSAGES[kind]);
    this.name = "GrantError";
    this.kind = kind;
  }
}

/**
 * Opens a member's form keys: an owner's master wrap under the account key,
 * or a collaborator's sealed grant under the sharing private key, refused
 * unless its pin matches. Every refusal is a GrantError.
 */
export function openMemberGrantKeys(
  grant: MemberGrantWire,
  accountKey: string,
  sharingPrivateKey: string | null,
  formId: string,
): { formDataKey: string; formPrivateKey: string } {
  const core = requireCore();
  try {
    return core.openMemberGrant(
      grant.membership_state,
      grant.key_scheme,
      grant.encrypted_form_data_key,
      grant.encrypted_form_private_key,
      grant.key_pin,
      accountKey,
      sharingPrivateKey,
      formId,
    ) as { formDataKey: string; formPrivateKey: string };
  } catch (error) {
    // The binding's message is exactly the kind.
    if (error instanceof Error && isKind(error.message)) throw new GrantError(error.message);
    throw error;
  }
}
