import { renderToStaticMarkup } from "react-dom/server"
import { describe, expect, it, vi } from "vitest"

vi.mock("@/lib/app-i18n", async () => vi.importActual("../lib/app-i18n"))

import { AppLanguageContext } from "@/lib/app-i18n"
import type { ImportProblem } from "@/lib/form-markdown"
import { ImportProblems } from "./import-problems"

const rows = (markup: string) => markup.match(/<li\b/g) ?? []

describe("ImportProblems", () => {
  const three: ImportProblem[] = [
    { line: 12, code: "unknownType", params: { value: "ratings" } },
    { line: 19, code: "unknownId", params: { value: "how" } },
    { line: 31, code: "badColour", params: { value: "#12345" } },
  ]

  it("lists each problem with its line and its message", () => {
    const markup = renderToStaticMarkup(
      <ImportProblems fileName="feedback.md" problems={three} />
    )
    expect(rows(markup)).toHaveLength(3)
    expect(markup).toContain("Line 12")
    expect(markup).toContain("Line 31")
    expect(markup).toContain(
      "&quot;ratings&quot; is not a question type."
    )
    expect(markup).toContain("3 problems in")
    expect(markup).toContain("Nothing was imported.")
  })

  it("isolates the file name, which the creator wrote", () => {
    const markup = renderToStaticMarkup(
      <ImportProblems fileName="feedback.md" problems={three} />
    )
    expect(markup).toMatch(/<[a-z]+ dir="auto"[^>]*>feedback\.md</)
  })

  it("shows at most 20 rows and counts the rest", () => {
    const many: ImportProblem[] = Array.from({ length: 25 }, (_, i) => ({
      line: i + 1,
      code: "listMarker",
    }))
    const markup = renderToStaticMarkup(
      <ImportProblems fileName="big.md" problems={many} />
    )
    expect(rows(markup)).toHaveLength(20)
    expect(markup).toContain("25 problems in")
    expect(markup).toContain("and 5 more")
  })

  it("gives a problem with the whole file no line number", () => {
    const markup = renderToStaticMarkup(
      <ImportProblems
        fileName="photo.png"
        problems={[{ line: 0, code: "notText" }]}
      />
    )
    expect(rows(markup)).toHaveLength(1)
    expect(markup).not.toContain("Line")
    expect(markup).toContain("1 problem in")
    expect(markup).toContain("be read as UTF-8 text.")
  })
})

describe("ImportProblems in Arabic", () => {
  it("translates the heading, the lines and the messages", () => {
    const markup = renderToStaticMarkup(
      <AppLanguageContext.Provider value="ar">
        <ImportProblems
          fileName="feedback.md"
          problems={[
            { line: 12, code: "unknownType", params: { value: "ratings" } },
          ]}
        />
      </AppLanguageContext.Provider>
    )
    expect(markup).toContain("السطر 12")
    expect(markup).not.toContain("Line")
    expect(markup).not.toContain("Nothing was imported")
    expect(markup).not.toMatch(/[٠-٩]/)
  })
})
