"use client"

/*
 * Inviting someone with a link the owner copies, from both ends.
 *
 * The secret in the link never leaves a browser except inside the link itself.
 * The API is given a token derived from it, which it can recognise but not
 * turn back, so nothing here may put the secret in a request, an error or a
 * log.
 */
import {
  formKeyPin,
  generateSymmetricKey,
  inviteAcceptTag,
  inviteLinkSecret,
  inviteLinkToken,
  verifyInviteAcceptTag,
} from "@krypta/crypto"
import type { AccountSharingMaterial } from "./account-sharing-key"
import { apiFetch } from "./api"
import type { CollaboratorRole } from "./collaboration"
import { formKeyFingerprint } from "./form-link"
import type { LinkInvitation } from "./invitation-flow"

/** What only this form's owner has, and a link is made from. */
export interface LinkOwner {
  accountKey: string
  formId: string
  formPrivateKey: string
}

// The id is part of what the secret and the tag are made over, as text, so
// both ends have to write it the way the server does.
function linkSecret(accountKey: string, formId: string, nonce: string): string {
  return inviteLinkSecret(accountKey, formId.toLowerCase(), nonce)
}

/**
 * The link for an invitation, the same one every time for the same nonce. The
 * fingerprint is of the owner's own private key, never of the key the server
 * serves, because it is what the recipient holds the form to from then on.
 */
export function invitationLink(
  origin: string,
  owner: LinkOwner,
  nonce: string
): string {
  const fragment = new URLSearchParams({
    invite: linkSecret(owner.accountKey, owner.formId, nonce),
    form: owner.formId.toLowerCase(),
    pk: formKeyFingerprint(owner.formPrivateKey),
  })
  return `${origin}/invitations/accept#${fragment}`
}

/** Makes an invitation and returns its link, for the owner to pass on. */
export async function createLinkInvitation(
  origin: string,
  owner: LinkOwner,
  role: CollaboratorRole
): Promise<string> {
  const nonce = generateSymmetricKey()
  const secret = linkSecret(owner.accountKey, owner.formId, nonce)
  await apiFetch(`/forms/${owner.formId}/invitations/link`, {
    method: "POST",
    body: JSON.stringify({
      role,
      link_nonce: nonce,
      token: inviteLinkToken(secret),
    }),
  })
  return invitationLink(origin, owner, nonce)
}

export function previewLinkInvitation(
  invitation: LinkInvitation
): Promise<unknown> {
  return apiFetch<unknown>("/invitations/link/preview", {
    method: "POST",
    body: JSON.stringify({
      form_id: invitation.formId,
      token: inviteLinkToken(invitation.secret),
    }),
  })
}

/**
 * Accepts with a pin of the form's key and a tag over this account's own
 * sharing key. The tag is made from the private key, so what it vouches for is
 * the key this account really holds. Making it from `sharingPublicKey`, which
 * came from the server, would vouch for whatever the server put there.
 */
export function acceptLinkInvitation(
  invitation: LinkInvitation,
  accountKey: string,
  sharing: Pick<AccountSharingMaterial, "sharingPrivateKey">
): Promise<unknown> {
  return apiFetch<unknown>("/invitations/link/accept", {
    method: "POST",
    body: JSON.stringify({
      form_id: invitation.formId,
      token: inviteLinkToken(invitation.secret),
      key_pin: formKeyPin(
        accountKey,
        invitation.formId,
        invitation.keyFingerprint
      ),
      accept_tag: inviteAcceptTag(
        invitation.secret,
        invitation.formId,
        sharing.sharingPrivateKey
      ),
    }),
  })
}

export interface LinkAcceptance {
  formId: string
  linkNonce: string | null
  acceptTag: string | null
  recipientPublicKey: string
}

/**
 * Whether whoever used this owner's link vouched for exactly this public key.
 * False for anything missing or malformed: an answer the owner acts on by
 * refusing, not a fault to try again after.
 */
export function linkAcceptanceVerifies(
  accountKey: string,
  { formId, linkNonce, acceptTag, recipientPublicKey }: LinkAcceptance
): boolean {
  if (linkNonce === null || acceptTag === null) return false
  try {
    return verifyInviteAcceptTag(
      linkSecret(accountKey, formId, linkNonce),
      formId.toLowerCase(),
      recipientPublicKey,
      acceptTag
    )
  } catch {
    return false
  }
}
