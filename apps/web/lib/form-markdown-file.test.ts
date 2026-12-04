import { readFileSync } from "node:fs"
import { join } from "node:path"
import { describe, expect, it, vi } from "vitest"
import type { FontCatalogEntry } from "./fonts"
import {
  FORM_MARKDOWN_MAX_BYTES,
  QUESTION_KEYS,
  SETTINGS_KEYS,
} from "./form-markdown"
import { readFormMarkdownFile } from "./form-markdown-file"
import { normalizeFormTheme } from "./form-theme"
import { reconcileAnswerKey } from "./quiz"

const example = readFileSync(
  join(__dirname, "..", "public", "form-example.md"),
  "utf8"
)
const catalogue = (
  JSON.parse(
    readFileSync(
      join(__dirname, "..", "public", "fonts", "catalog.json"),
      "utf8"
    )
  ) as { fonts: FontCatalogEntry[] }
).fonts

describe("the example form", () => {
  it("imports", async () => {
    const result = await readFormMarkdownFile(
      new Blob([example]),
      async () => catalogue
    )
    expect(result).toMatchObject({ ok: true })
  })

  it("imports in the normal form the editor would store", async () => {
    const result = await readFormMarkdownFile(
      new Blob([example]),
      async () => catalogue
    )
    if (!result.ok) throw new Error("expected the example to import")
    const form = result.form
    const families = catalogue.map((font) => font.family)
    expect(normalizeFormTheme(form.theme, families)).toEqual(form.theme)
    expect(form.answerKey).toBeDefined()
    if (form.answerKey) {
      expect(reconcileAnswerKey(form.questions, form.answerKey)).toBe(
        form.answerKey
      )
    }
  })

  it("uses every key", () => {
    const lines = example.split("\n")
    for (const key of [...SETTINGS_KEYS, ...QUESTION_KEYS]) {
      expect(
        lines.some((line) => line.startsWith(`${key}:`)),
        key
      ).toBe(true)
    }
  })
})

describe("readFormMarkdownFile", () => {
  it("refuses a file that is too large without reading it or loading fonts", async () => {
    const loadFonts = vi.fn(async () => catalogue)
    const big = new Blob([new Uint8Array(FORM_MARKDOWN_MAX_BYTES + 1)])
    const text = vi.spyOn(big, "text")
    const result = await readFormMarkdownFile(big, loadFonts)
    expect(result).toEqual({
      ok: false,
      problems: [{ line: 0, code: "tooLarge" }],
    })
    expect(text).not.toHaveBeenCalled()
    expect(loadFonts).not.toHaveBeenCalled()
  })

  it("reports fontsUnavailable when the catalogue fails and the file needs it", async () => {
    const result = await readFormMarkdownFile(new Blob([example]), async () => {
      throw new Error("offline")
    })
    expect(result.ok).toBe(false)
    if (!result.ok) {
      expect(result.problems.map((p) => p.code)).toContain("fontsUnavailable")
    }
  })

  it("still reads a file that needs no fonts when the catalogue fails", async () => {
    const result = await readFormMarkdownFile(
      new Blob(["# Hi\n\n## Name\n"]),
      async () => {
        throw new Error("offline")
      }
    )
    expect(result).toMatchObject({ ok: true })
  })
})
