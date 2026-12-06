import { describe, expect, it, vi } from "vitest"
import { generateSymmetricKey } from "@krypta/crypto"

vi.mock("./api", () => ({ apiFetch: vi.fn() }))

import { openLockScreen, sealLockScreen } from "./form-lock"
import { DEFAULT_FORM_THEME, normalizeFormTheme } from "./form-theme"

describe("the lock screen's theme", () => {
  it("opens with the link key to the theme it was sealed from", () => {
    const key = generateSymmetricKey()
    const theme = normalizeFormTheme({
      ...DEFAULT_FORM_THEME,
      language: "ar",
      layout: "focus",
    })
    expect(openLockScreen(sealLockScreen(theme, key), key)).toEqual(theme)
  })

  it("does not open with another key", () => {
    const sealed = sealLockScreen(DEFAULT_FORM_THEME, generateSymmetricKey())
    expect(() => openLockScreen(sealed, generateSymmetricKey())).toThrow()
  })
})
