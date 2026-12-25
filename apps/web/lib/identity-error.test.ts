import { describe, expect, it } from "vitest"
import { AccountCodeFormatError } from "./account-code"
import { ApiClientError } from "./api"
import { appTranslator } from "./app-translator"
import { describeIdentityError, isPasskeyPromptDismissed } from "./identity-error"

const t = appTranslator("en")
const refused = new ApiClientError("unauthorized", "Unauthorized")

describe("describeIdentityError", () => {
  it.each([
    ["password", "Your password was not accepted"],
    ["code", "Your account code was not accepted"],
    ["code_verifier", "Your account code was not accepted"],
    ["passkey", "That passkey was not accepted"],
  ] as const)("names what was refused for a %s", (kind, message) => {
    expect(describeIdentityError(refused, kind, t, "en")).toBe(message)
  })

  it("says when the account has no passkey to use", () => {
    const missing = new ApiClientError("not_found", "Not found")
    expect(describeIdentityError(missing, "passkey", t, "en")).toMatch(
      /has no passkey/
    )
  })

  it("tells a mistyped code from a refused one", () => {
    expect(
      describeIdentityError(new AccountCodeFormatError(), "code", t, "en")
    ).toMatch(/not a complete account code/)
  })
})

describe("isPasskeyPromptDismissed", () => {
  it("recognises only the browser's own cancel", () => {
    expect(
      isPasskeyPromptDismissed(new DOMException("", "NotAllowedError"))
    ).toBe(true)
    expect(isPasskeyPromptDismissed(refused)).toBe(false)
  })
})
