import {
  matchesMemberApprovalTag,
  sealFormGrant,
  type FormKeyScheme,
} from "@krypta/crypto"
import type { AccountSharingMaterial } from "./account-sharing-key"
import { apiFetch } from "./api"
import type { CollaboratorRole } from "./collaboration"
import { openMemberGrant } from "./form-grants"
import { linkAcceptanceVerifies } from "./link-invitations"

interface ProvisioningWireItem {
  form_id: string
  member_id: string
  recipient_sharing_public_key: string
  owner_key_scheme: FormKeyScheme
  owner_encrypted_form_data_key: string
  owner_encrypted_form_private_key: string
  /** Null for a private account, which no approval tag can name. */
  member_email: string | null
  /** What to call a private account; null for one with an address. */
  short_name: string | null
  role: CollaboratorRole
  approval_tag: string | null
  /** Both set for a member who came by a link, in place of an approval tag. */
  link_nonce: string | null
  accept_tag: string | null
  /** The owner's own pin, present when the owner holds a sealed grant. */
  owner_key_pin: string | null
}

interface ProvisioningWireResponse {
  items: ProvisioningWireItem[]
}

/**
 * Why one pending member was not given keys. `unapproved` is not a transient
 * fault: the member carries no tag this form's owner made, so refreshing will
 * not help, and the owner has to remove and re-invite them.
 */
export type ProvisioningFailure = "failed" | "unapproved"

/**
 * Someone who used one of this owner's links and is waiting for keys. The
 * names and the role are what the server says. Only the key is proven, and
 * only while `status` is `confirm`.
 */
export interface LinkMember {
  status: "confirm" | "unapproved"
  formId: string
  memberId: string
  email: string | null
  shortName: string | null
  role: CollaboratorRole
  item: ProvisioningWireItem
}

type LinkMemberHandler = (member: LinkMember) => void

type ProvisioningFailureHandler = (reason: ProvisioningFailure) => void

function reportItemFailure(
  onItemFailure: ProvisioningFailureHandler | undefined,
  reason: ProvisioningFailure
): void {
  try {
    onItemFailure?.(reason)
  } catch {
    // Reporting is best-effort and must not prevent later activations.
  }
}

function openOwnerGrant(
  item: ProvisioningWireItem,
  accountKey: string,
  sharingMaterial: AccountSharingMaterial
): { formDataKey: string; formPrivateKey: string } {
  return openMemberGrant(
    {
      membership_state: "active",
      key_scheme: item.owner_key_scheme,
      encrypted_form_data_key: item.owner_encrypted_form_data_key,
      encrypted_form_private_key: item.owner_encrypted_form_private_key,
      key_pin: item.owner_key_pin,
    },
    accountKey,
    sharingMaterial,
    item.form_id
  )
}

async function sealKeysToMember(
  item: ProvisioningWireItem,
  keys: { formDataKey: string; formPrivateKey: string },
  confirmation: { accept_tag?: string } = {}
): Promise<void> {
  const sealedGrant = sealFormGrant(
    keys.formDataKey,
    keys.formPrivateKey,
    item.recipient_sharing_public_key
  )
  await apiFetch<{ membership_state: "active" }>(
    `/forms/${item.form_id}/members/${item.member_id}/key-grant`,
    {
      method: "PUT",
      body: JSON.stringify({
        recipient_sharing_public_key: item.recipient_sharing_public_key,
        encrypted_form_data_key: sealedGrant.encryptedFormDataKey,
        encrypted_form_private_key: sealedGrant.encryptedFormPrivateKey,
        ...confirmation,
      }),
    }
  )
}

// Either field is enough. A member with only one of them, or with an approval
// tag as well, still gets the stricter path. Loose, because an API from before
// links leaves both out.
function cameByLink(item: ProvisioningWireItem): boolean {
  return item.link_nonce != null || item.accept_tag != null
}

function acceptanceVerifies(
  item: ProvisioningWireItem,
  accountKey: string
): boolean {
  return linkAcceptanceVerifies(accountKey, {
    formId: item.form_id,
    linkNonce: item.link_nonce,
    acceptTag: item.accept_tag,
    recipientPublicKey: item.recipient_sharing_public_key,
  })
}

/**
 * Hands keys to every waiting member the owner approved by address, and passes
 * each one who came by a link to `onLinkMember`. A link member never gets keys
 * here, however good their tag: the tag proves they held the link, and only
 * the owner can say whether they are who it was meant for.
 */
export async function provisionPendingMembers(
  accountKey: string,
  sharingMaterial: AccountSharingMaterial,
  onItemFailure?: ProvisioningFailureHandler,
  onLinkMember?: LinkMemberHandler
): Promise<number> {
  const { items } = await apiFetch<ProvisioningWireResponse>(
    "/sharing/provisioning"
  )
  let activated = 0

  for (const item of items) {
    try {
      if (cameByLink(item)) {
        onLinkMember?.({
          status: acceptanceVerifies(item, accountKey)
            ? "confirm"
            : "unapproved",
          formId: item.form_id,
          memberId: item.member_id,
          email: item.member_email,
          shortName: item.short_name,
          role: item.role,
          item,
        })
        continue
      }
      const keys = openOwnerGrant(item, accountKey, sharingMaterial)
      // The server builds this list, and anyone able to write its tables could
      // add a member of their own to it. Keys go only to an address this form's
      // owner approved, with a tag made under a key the server never holds.
      // That key comes from the private key just opened, which is the form's
      // real one: an owner's grant is wrapped under their own account key, and
      // a transferred owner's sealed grant had to match their pin. A member
      // without a tag (invited before tags existed, or never invited at all)
      // is reported, not served: the owner can remove and re-invite.
      if (
        item.approval_tag === null ||
        item.member_email === null ||
        !matchesMemberApprovalTag(
          item.approval_tag,
          keys.formPrivateKey,
          item.form_id,
          item.member_email
        )
      ) {
        reportItemFailure(onItemFailure, "unapproved")
        continue
      }
      await sealKeysToMember(item, keys)
      activated += 1
    } catch {
      reportItemFailure(onItemFailure, "failed")
    }
  }

  return activated
}

/**
 * Seals the form's keys to a link member, once the owner has said yes.
 *
 * It works from the item the owner was asked about and never reads the list
 * again, and it checks the tag again itself, so the key the tag vouches for
 * and the key sealed to are one value.
 */
export async function giveLinkMemberAccess(
  { item }: LinkMember,
  accountKey: string,
  sharingMaterial: AccountSharingMaterial
): Promise<void> {
  if (item.accept_tag === null || !acceptanceVerifies(item, accountKey)) {
    throw new Error("Link acceptance does not verify")
  }
  await sealKeysToMember(
    item,
    openOwnerGrant(item, accountKey, sharingMaterial),
    { accept_tag: item.accept_tag }
  )
}

/** Turns a waiting link member away. Their link stays used. */
export async function declineLinkMember({
  formId,
  memberId,
}: LinkMember): Promise<void> {
  await apiFetch(`/forms/${formId}/members/${memberId}`, { method: "DELETE" })
}
