import { describe, expect, it } from "vitest"
import {
  displayDateAnswer,
  formatDateAnswer,
  parseDateAnswer,
} from "./form-date-answer"

describe("date answers", () => {
  it("round-trips through the local day", () => {
    const date = parseDateAnswer("2026-12-04")
    expect(date?.getFullYear()).toBe(2026)
    expect(date?.getMonth()).toBe(11)
    expect(date?.getDate()).toBe(4)
    expect(formatDateAnswer(date!)).toBe("2026-12-04")
  })

  it("pads small years, months and days", () => {
    expect(formatDateAnswer(new Date(2026, 0, 5))).toBe("2026-01-05")
  })

  it("refuses what is not a calendar day", () => {
    for (const value of [undefined, "", "2026-2-4", "04/12/2026", "2026-02-31", "2026-13-01"]) {
      expect(parseDateAnswer(value)).toBeUndefined()
    }
  })

  it("shows Western digits and Gregorian months in Arabic", () => {
    const shown = displayDateAnswer(new Date(2026, 11, 4), "ar")
    expect(shown).toContain("2026")
    expect(shown).toContain("ديسمبر")
    expect(shown).not.toMatch(/[٠-٩]/)
  })
})
