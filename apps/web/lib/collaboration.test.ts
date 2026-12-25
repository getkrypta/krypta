import { describe, expect, it } from "vitest"
import { parseCollaboration } from "./collaboration"

const times = {
  created_at: "2026-12-01T00:00:00Z",
  updated_at: "2026-12-01T00:00:00Z",
}
const member = { id: "m", role: "owner", state: "active", ...times }
const invitation = {
  id: "i",
  kind: "email",
  link_nonce: null,
  role: "editor",
  status: "pending",
  expires_at: null,
  ...times,
}

describe("parseCollaboration", () => {
  it("accepts a private member and an invitation by link, which have no address", () => {
    const parsed = parseCollaboration({
      members: [{ ...member, email: null, short_name: "3f9a1c2e" }],
      invitations: [
        { ...invitation, kind: "link", link_nonce: "n", invited_email: null },
      ],
    })
    expect(parsed.members[0]!.email).toBeNull()
    expect(parsed.invitations[0]!.invited_email).toBeNull()
  })

  it("still refuses a response that leaves the address out", () => {
    expect(() =>
      parseCollaboration({ members: [member], invitations: [] })
    ).toThrow()
    expect(() =>
      parseCollaboration({
        members: [{ ...member, email: null }],
        invitations: [],
      })
    ).toThrow()
    expect(() =>
      parseCollaboration({ members: [], invitations: [invitation] })
    ).toThrow()
  })

  it("refuses a link that could not be copied again, and a kind it does not know", () => {
    const link = { ...invitation, kind: "link", invited_email: null }
    for (const bad of [link, { ...link, kind: "other", link_nonce: "n" }]) {
      expect(() =>
        parseCollaboration({ members: [], invitations: [bad] })
      ).toThrow()
    }
  })
})
