import { describe, expect, it, test } from "vitest"

describe("form settings", () => {
  test("defaults to allowing multiple responses", async () => {
    const { DEFAULT_FORM_SETTINGS } = await import("./form-settings")
    expect(DEFAULT_FORM_SETTINGS).toEqual({ allowMultipleResponses: true })
  })

  test("normalizes missing and malformed input to the default", async () => {
    const { normalizeFormSettings } = await import("./form-settings")
    expect(normalizeFormSettings(undefined)).toEqual({
      allowMultipleResponses: true,
    })
    expect(normalizeFormSettings(null)).toEqual({
      allowMultipleResponses: true,
    })
    expect(normalizeFormSettings({ allowMultipleResponses: "nope" })).toEqual({
      allowMultipleResponses: true,
    })
  })

  test("preserves a valid explicit value", async () => {
    const { normalizeFormSettings } = await import("./form-settings")
    expect(normalizeFormSettings({ allowMultipleResponses: false })).toEqual({
      allowMultipleResponses: false,
    })
  })

  it("keeps a confirmation message when it is a string", async () => {
    const { normalizeFormSettings } = await import("./form-settings")
    expect(
      normalizeFormSettings({
        allowMultipleResponses: true,
        confirmationMessage: "See you Friday.",
      }).confirmationMessage
    ).toBe("See you Friday.")
  })

  it("drops a confirmation message that is not a string", async () => {
    const { normalizeFormSettings } = await import("./form-settings")
    expect(
      normalizeFormSettings({
        allowMultipleResponses: true,
        confirmationMessage: 42,
      }).confirmationMessage
    ).toBeUndefined()
  })

  it("drops a blank confirmation message so the default text is used", async () => {
    const { normalizeFormSettings } = await import("./form-settings")
    expect(
      normalizeFormSettings({
        allowMultipleResponses: true,
        confirmationMessage: "   ",
      }).confirmationMessage
    ).toBeUndefined()
  })
})

describe("isValidMaxResponses", () => {
  it("accepts a whole number from 1 to the largest the API stores", async () => {
    const { isValidMaxResponses, MAX_RESPONSES_LIMIT } =
      await import("./form-settings")
    expect(MAX_RESPONSES_LIMIT).toBe(2147483647)
    expect(isValidMaxResponses(1)).toBe(true)
    expect(isValidMaxResponses(2147483647)).toBe(true)
    expect(isValidMaxResponses(0)).toBe(false)
    expect(isValidMaxResponses(1.5)).toBe(false)
    expect(isValidMaxResponses(2147483648)).toBe(false)
  })
})
