import { renderToStaticMarkup } from "react-dom/server"
import { describe, expect, it, vi } from "vitest"

vi.mock("@/lib/account-label", async () =>
  vi.importActual("../../lib/account-label")
)
vi.mock("@/lib/app-i18n", async () => vi.importActual("../../lib/app-i18n"))
vi.mock("@/lib/account-sharing-key", () => ({
  ensureAccountSharingKey: vi.fn(),
}))
vi.mock("@/lib/provisioning", () => ({
  declineLinkMember: vi.fn(),
  giveLinkMemberAccess: vi.fn(),
}))
vi.mock("@/components/ui/button", () => ({
  Button: ({ children }: { children: React.ReactNode }) => (
    <button>{children}</button>
  ),
}))
vi.mock("@/components/ui/toast", () => ({ toast: { add: vi.fn() } }))

import type { LinkMember } from "../../lib/provisioning"
import { LinkMemberRequests } from "./link-member-requests"

function render(status: LinkMember["status"]) {
  const member = {
    status,
    formId: "f",
    memberId: "m",
    email: null,
    shortName: "3f9a1c2e",
    role: "editor",
  } as LinkMember
  return renderToStaticMarkup(
    <LinkMemberRequests
      members={[member]}
      owner={{ expectedUserId: "u", accountKey: "k" }}
      formTitle={() => "Survey"}
      onSettled={() => undefined}
    />
  )
}

describe("LinkMemberRequests", () => {
  it("asks by the server's short name and role", () => {
    const text = render("confirm").replace(/<[^>]+>/g, "")
    expect(text).toContain(
      "Private account 3f9a1c2e used your editor link. Give access?"
    )
    expect(text).toContain("Decline")
  })

  it("offers removal and never access when the acceptance does not verify", () => {
    const markup = render("unapproved")
    expect(markup).toContain("<button>Remove</button>")
    expect(markup).not.toContain("Give access")
  })
})
