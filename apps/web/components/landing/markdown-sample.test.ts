import type { Question } from "@krypta/crypto"
import { describe, expect, it, vi } from "vitest"
import { MARKDOWN_SAMPLES } from "./markdown-sample"

vi.mock("@/lib/form-markdown", async () =>
  vi.importActual("../../lib/form-markdown")
)
const { parseFormMarkdown } = await import("../../lib/form-markdown")

// Only what the page draws: the ids are the page's own, and a real import
// gives every question a fresh one anyway.
const shape = ({ type, label, required, options }: Question) => ({
  type,
  label,
  required: required === true,
  options,
})

describe("the landing page's markdown samples", () => {
  for (const [language, sample] of Object.entries(MARKDOWN_SAMPLES)) {
    it(`reads, in ${language}, into the form the page shows`, () => {
      const result = parseFormMarkdown(sample.source, { fonts: null })
      expect(result.ok).toBe(true)
      if (!result.ok) return
      expect(result.form.title).toBe(sample.title)
      expect(result.form.theme.layout).toBe("focus")
      expect(result.form.theme.language ?? "en").toBe(language)
      expect(result.form.allowResponseEditing).toBe(true)
      expect(result.form.questions.map(shape)).toEqual(
        sample.questions.map(shape)
      )
    })
  }
})
