import { describe, expect, it } from "vitest"
import { privateAccountLabel } from "./account-label"
import { appTranslator } from "./app-translator"

const id = "3f9a1c2e-0000-4000-8000-000000000000"

describe("privateAccountLabel", () => {
  it("names the account by the first eight characters of its id", () => {
    expect(privateAccountLabel(id, appTranslator("en"))).toBe(
      "Private account 3f9a1c2e"
    )
  })

  it("isolates the id in Arabic, where a leading digit would reorder it", () => {
    expect(privateAccountLabel(id, appTranslator("ar"))).toContain(
      "\u20663f9a1c2e\u2069"
    )
  })
})
