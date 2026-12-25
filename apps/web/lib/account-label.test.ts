import { describe, expect, it } from "vitest"
import { privateAccountLabel, shortNameLabel } from "./account-label"
import { appTranslator } from "./app-translator"

const id = "01890a5d-ac96-774b-bcce-b3023f9a1c2e"

describe("privateAccountLabel", () => {
  it("names the account by the last eight characters of its id", () => {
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

describe("shortNameLabel", () => {
  it("shows the server's short name as it came", () => {
    expect(shortNameLabel("3f9a-1c2e-long", appTranslator("en"))).toBe(
      "Private account 3f9a-1c2e-long"
    )
  })
})
