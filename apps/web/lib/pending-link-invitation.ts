import type { LinkInvitation } from "./invitation-flow"

/*
 * Where an opened invitation link waits while its recipient signs in, signs up
 * or unlocks. Memory only, never session storage: unlike an emailed
 * invitation, whose token becomes a cookie, this holds the secret itself.
 * Every one of those detours is a client-side navigation, so memory survives
 * them. A reload loses it, and the person opens the link again.
 */
let pending: LinkInvitation | null = null

export function holdLinkInvitation(invitation: LinkInvitation): void {
  pending = invitation
}

export function heldLinkInvitation(): LinkInvitation | null {
  return pending
}

export function dropLinkInvitation(): void {
  pending = null
}
