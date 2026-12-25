/** The people on one form, as the owner's Share dialog reads them. */

export type MemberRole = "owner" | "editor" | "viewer"
export type CollaboratorRole = Exclude<MemberRole, "owner">

export interface CollaborationMember {
  id: string
  /** Null for a private account, which has no address. */
  email: string | null
  /** What names a private account in place of an address. */
  short_name: string | null
  role: MemberRole
  state: "active" | "awaiting_keys"
  created_at: string
  updated_at: string
}

export interface CollaborationInvitation {
  id: string
  kind: "email" | "link"
  /** What the owner's browser makes the same link again from. */
  link_nonce: string | null
  /** Null for an invitation by link, which names nobody. */
  invited_email: string | null
  role: CollaboratorRole
  status: "sending" | "pending" | "delivery_failed"
  expires_at: string | null
  created_at: string
  updated_at: string
}

export interface CollaborationData {
  members: CollaborationMember[]
  invitations: CollaborationInvitation[]
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value)
}

function isMemberRole(value: unknown): value is MemberRole {
  return value === "owner" || value === "editor" || value === "viewer"
}

export function isCollaboratorRole(value: unknown): value is CollaboratorRole {
  return value === "editor" || value === "viewer"
}

export function parseCollaboration(value: unknown): CollaborationData {
  if (
    !isRecord(value) ||
    !Array.isArray(value.members) ||
    !Array.isArray(value.invitations)
  ) {
    throw new Error("Invalid collaboration response")
  }

  const members = value.members.map((member): CollaborationMember => {
    if (
      !isRecord(member) ||
      typeof member.id !== "string" ||
      (member.email === null
        ? typeof member.short_name !== "string"
        : typeof member.email !== "string") ||
      !isMemberRole(member.role) ||
      (member.state !== "active" && member.state !== "awaiting_keys") ||
      typeof member.created_at !== "string" ||
      typeof member.updated_at !== "string"
    ) {
      throw new Error("Invalid collaboration response")
    }
    return member as unknown as CollaborationMember
  })

  const invitations = value.invitations.map(
    (invitation): CollaborationInvitation => {
      if (
        !isRecord(invitation) ||
        typeof invitation.id !== "string" ||
        (invitation.kind === "link"
          ? invitation.invited_email !== null ||
            typeof invitation.link_nonce !== "string"
          : invitation.kind !== "email" ||
            typeof invitation.invited_email !== "string") ||
        !isCollaboratorRole(invitation.role) ||
        (invitation.status !== "sending" &&
          invitation.status !== "pending" &&
          invitation.status !== "delivery_failed") ||
        (invitation.expires_at !== null &&
          typeof invitation.expires_at !== "string") ||
        typeof invitation.created_at !== "string" ||
        typeof invitation.updated_at !== "string"
      ) {
        throw new Error("Invalid collaboration response")
      }
      return invitation as unknown as CollaborationInvitation
    }
  )

  return { members, invitations }
}
