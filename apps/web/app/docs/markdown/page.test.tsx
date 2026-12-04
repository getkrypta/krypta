import { describe, expect, it, vi } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"
import en from "../../../messages/en.json"
import ar from "../../../messages/ar.json"

vi.mock("next/link", () => ({ default: "a" }))
vi.mock("@/components/docs/docs-article", async () =>
  vi.importActual("../../../components/docs/docs-article")
)
vi.mock("@/lib/app-locale-server", () => ({
  getAppLanguage: async () => "en",
}))
vi.mock("@/lib/app-translator", async () =>
  vi.importActual("../../../lib/app-translator")
)
vi.mock("@/lib/form-markdown-format", async () =>
  vi.importActual("../../../lib/form-markdown-format")
)
vi.mock("@/lib/form-description", async () =>
  vi.importActual("../../../lib/form-description")
)
vi.mock("@/lib/form-theme", async () =>
  vi.importActual("../../../lib/form-theme")
)
vi.mock("@/lib/question-rating", async () =>
  vi.importActual("../../../lib/question-rating")
)
vi.mock("@/lib/quiz", async () => vi.importActual("../../../lib/quiz"))

import { QUESTION_KEYS, SETTINGS_KEYS } from "../../../lib/form-markdown-format"
import { MarkdownGuide } from "./page"

/*
 * The guide is text, so markup is enough: what matters is that it cannot fall
 * behind the reader. The key tables are rendered from the reader's own
 * arrays, and every key needs a description in both languages.
 */
const KEYS = [...SETTINGS_KEYS, ...QUESTION_KEYS]

function descriptionOf(messages: unknown, key: string): unknown {
  const keys = (messages as { formImport: { keys?: Record<string, unknown> } })
    .formImport.keys
  return keys?.[key]
}

/** The rendered text, with the markup's own escaping undone. */
function textOf(html: string): string {
  return html
    .replace(/<[^>]+>/g, "")
    .replace(/&gt;/g, ">")
    .replace(/&lt;/g, "<")
    .replace(/&quot;/g, '"')
    .replace(/&#x27;/g, "'")
    .replace(/&amp;/g, "&")
}

describe("markdown format guide", () => {
  it("describes every key in both languages", () => {
    for (const key of KEYS) {
      for (const [language, messages] of [
        ["en", en],
        ["ar", ar],
      ] as const) {
        const text = descriptionOf(messages, key)
        expect(typeof text, `${language} ${key}`).toBe("string")
        expect((text as string).length, `${language} ${key}`).toBeGreaterThan(0)
      }
    }
  })

  it("shows every key and the minimal file in English", () => {
    const html = renderToStaticMarkup(<MarkdownGuide language="en" />)
    const text = textOf(html)
    for (const key of KEYS)
      expect(html).toContain(`<code dir="ltr">${key}</code>`)
    expect(text).toContain("## Your name *")
    expect(html).toContain('href="/form-example.md"')
    expect(html).toContain("download")
    // Public now: nothing on it may send a signed-out reader to the app.
    expect(html).not.toContain('href="/dashboard')
  })

  it("shows every key and the minimal file in Arabic, code left to right", () => {
    const html = renderToStaticMarkup(<MarkdownGuide language="ar" />)
    const text = textOf(html)
    for (const key of KEYS)
      expect(html).toContain(`<code dir="ltr">${key}</code>`)
    expect(text).toContain("## اسمك *")
    expect(html).toMatch(/<pre[^>]*dir="ltr"/)
    expect(html).not.toMatch(/<pre(?![^>]*dir="ltr")[^>]*>/)
  })

  it("writes no dash as punctuation in either language", () => {
    for (const language of ["en", "ar"] as const) {
      const text = textOf(
        renderToStaticMarkup(<MarkdownGuide language={language} />)
      )
      expect(text).not.toMatch(new RegExp("[\\u2013\\u2014]"))
      // `---` is the page-break syntax itself; a double hyphen elsewhere is not.
      expect(text.replace(/---/g, "")).not.toContain("--")
    }
  })
})
