import { renderToStaticMarkup } from "react-dom/server"
import { describe, expect, it, vi } from "vitest"

vi.mock("@/lib/app-i18n", async () => vi.importActual("../lib/app-i18n"))

import { FormBlockedNotice } from "./form-blocked-notice"

describe("FormBlockedNotice", () => {
  it("gives the operator's address when there is one", () => {
    const markup = renderToStaticMarkup(
      <FormBlockedNotice contactEmail="help@example.com" />
    )
    expect(markup).toContain("taken down by this instance")
    expect(markup).toContain('href="mailto:help@example.com"')
  })

  it("still says who to ask when no address is configured", () => {
    const markup = renderToStaticMarkup(
      <FormBlockedNotice contactEmail={null} />
    )
    expect(markup).not.toContain("mailto:")
    expect(markup).toContain("whoever runs this instance")
  })
})
