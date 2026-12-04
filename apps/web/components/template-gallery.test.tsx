import { renderToStaticMarkup } from "react-dom/server"
import { describe, expect, it, vi } from "vitest"

vi.mock("@/lib/form-templates", async () =>
  vi.importActual("../lib/form-templates")
)
vi.mock("@/lib/app-i18n", async () => vi.importActual("../lib/app-i18n"))
vi.mock("@/lib/utils", () => ({
  cn: (...values: unknown[]) => values.filter(Boolean).join(" "),
}))
// The reader and the dialog's insides are out of scope: only the card the
// gallery shows is asserted here, and the dialog opens in the browser.
vi.mock("@/components/import-form-dialog", async () =>
  vi.importActual("./import-form-dialog")
)
vi.mock("@/lib/form-markdown-file", () => ({
  readFormMarkdownFile: vi.fn(),
}))
vi.mock("@/components/ui/button", () => ({ Button: () => null }))
vi.mock("@/components/import-problems", () => ({ ImportProblems: () => null }))
vi.mock("@/components/ui/dialog", async () => {
  const { cloneElement } = await import("react")
  const Pass = ({ children }: { children?: React.ReactNode }) => <>{children}</>
  return {
    Dialog: Pass,
    DialogContent: () => null,
    DialogHeader: Pass,
    DialogTitle: Pass,
    DialogDescription: Pass,
    DialogTrigger: ({
      render,
      children,
    }: {
      render: React.ReactElement
      children?: React.ReactNode
    }) => cloneElement(render, undefined, children),
  }
})

import { AppLanguageContext } from "@/lib/app-i18n"
import { TemplateGallery } from "./template-gallery"

describe("TemplateGallery", () => {
  const markup = renderToStaticMarkup(
    <TemplateGallery onPick={() => undefined} onImport={() => undefined} />
  )

  it("offers seven buttons: Blank form, then the import, then templates", () => {
    const buttons = markup.match(/<button[^>]*type="button"/g) ?? []
    expect(buttons).toHaveLength(7)
    expect(markup.indexOf("Blank form")).toBeLessThan(
      markup.indexOf("Import from Markdown")
    )
    expect(markup.indexOf("Import from Markdown")).toBeLessThan(
      markup.indexOf("Event feedback")
    )
    expect(markup).toContain("Start from a file you wrote.")
  })

  it("says import, never upload, on the import card", () => {
    const start = markup.indexOf("Import from Markdown")
    const card = markup.slice(start, markup.indexOf("</button>", start))
    expect(card).not.toMatch(/upload/i)
  })

  it("shows each template's name, description and question count", () => {
    expect(markup).toContain("Anonymous report")
    expect(markup).toContain("Report a concern without giving your name.")
    expect(markup).toContain("6 questions")
    expect(markup).toContain("4 questions")
  })

  it("lays the cards out in one, two, then three columns", () => {
    expect(markup).toContain("sm:grid-cols-2")
    expect(markup).toContain("lg:grid-cols-3")
  })

  it("stretches every card to its column, not to its text", () => {
    // A <button> is fit-content by default, so short cards came out narrower
    // than their neighbours.
    const buttons = markup.match(/<button[^>]*>/g) ?? []
    for (const button of buttons) expect(button).toMatch(/\bw-full\b/)
  })
})

describe("TemplateGallery in Arabic", () => {
  const markup = renderToStaticMarkup(
    <AppLanguageContext.Provider value="ar">
      <TemplateGallery onPick={() => undefined} onImport={() => undefined} />
    </AppLanguageContext.Provider>
  )

  it("translates the cards and the counts, with Western digits", () => {
    expect(markup).toContain("نموذج فارغ")
    expect(markup).toContain("استيراد من ماركداون")
    expect(markup).not.toContain("Import from Markdown")
    expect(markup).toContain("بلاغ مجهول")
    // The Arabic job application leaves out its start date, so it counts 5.
    expect(markup).toContain("5 أسئلة")
    expect(markup).toContain("4 أسئلة")
    expect(markup).not.toMatch(/[\u0660-\u0669]/)
  })

  it("aligns the cards to the reading edge", () => {
    expect(markup).toContain("text-start")
    expect(markup).not.toContain("text-left")
  })
})
