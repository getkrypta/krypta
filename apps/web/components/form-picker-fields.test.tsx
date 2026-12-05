import type { ReactNode } from "react"
import { renderToStaticMarkup } from "react-dom/server"
import { describe, expect, it, vi } from "vitest"
import type { Question } from "@krypta/crypto"

vi.mock("@/lib/form-language", async () => vi.importActual("../lib/form-language"))
vi.mock("@/lib/form-i18n", async () => vi.importActual("../lib/form-i18n"))
vi.mock("@/lib/question-options", async () =>
  vi.importActual("../lib/question-options")
)
vi.mock("@/lib/form-date-answer", async () =>
  vi.importActual("../lib/form-date-answer")
)
vi.mock("@/lib/utils", () => ({
  cn: (...values: unknown[]) => values.filter(Boolean).join(" "),
}))
vi.mock("@/components/form-theme-surface", () => ({
  useFormPortalContainer: () => null,
}))
// Node-only vitest cannot run the real Select and Popover (Motion needs a
// client React context), and a closed list renders nothing anyway. These
// stand-ins render the closed field: the trigger and what it shows.
vi.mock("@/components/ui/select", () => ({
  Select: ({ children, required }: { children: ReactNode; required?: boolean }) => (
    <div data-select="" data-required={required ? "" : undefined}>
      {children}
    </div>
  ),
  SelectTrigger: ({ children, id }: { children: ReactNode; id?: string }) => (
    <button id={id}>{children}</button>
  ),
  SelectValue: ({ placeholder }: { placeholder?: string }) => <span>{placeholder}</span>,
  SelectContent: () => null,
  SelectItem: () => null,
}))
vi.mock("@/components/ui/popover", () => ({
  Popover: ({ children }: { children: ReactNode }) => <div>{children}</div>,
  PopoverTrigger: ({ children, id }: { children: ReactNode; id?: string }) => (
    <button id={id}>{children}</button>
  ),
  PopoverContent: () => null,
}))

import { FormDropdownField } from "./form-dropdown-field"
import { FormDateField } from "./form-date-field"
import { FormLanguageContext } from "../lib/form-i18n"

const dropdown: Question = {
  id: "country",
  type: "dropdown",
  label: "Country",
  options: ["Lebanon"],
  required: true,
}
const date: Question = { id: "when", type: "date", label: "When" }

function render(node: ReactNode, language: "en" | "ar" = "en") {
  return renderToStaticMarkup(
    <FormLanguageContext value={language}>{node}</FormLanguageContext>
  )
}

describe("the dropdown field", () => {
  it("is the app's select, labelled by the question and carrying required", () => {
    const markup = render(
      <FormDropdownField question={dropdown} value={undefined} onChange={() => undefined} />
    )
    expect(markup).toContain('data-select="" data-required=""')
    expect(markup).toContain('id="country"')
    expect(markup).toContain("Select an option")
    expect(markup).not.toContain("<select")
  })

  it("speaks the form's language", () => {
    const markup = render(
      <FormDropdownField question={dropdown} value={undefined} onChange={() => undefined} />,
      "ar"
    )
    expect(markup).toContain("اختر خيارًا")
  })
})

describe("the date field", () => {
  it("asks for a date when unanswered", () => {
    const markup = render(
      <FormDateField question={date} value={undefined} onChange={() => undefined} />
    )
    expect(markup).toContain('id="when"')
    expect(markup).toContain("Pick a date")
    expect(markup).not.toContain('type="date"')
  })

  it("shows the stored answer as a date the respondent reads", () => {
    const markup = render(
      <FormDateField question={date} value="2026-12-04" onChange={() => undefined} />
    )
    expect(markup).toContain("December 4, 2026")
  })

  it("treats a stored value that is not a day as unanswered", () => {
    const markup = render(
      <FormDateField question={date} value="2026-02-31" onChange={() => undefined} />
    )
    expect(markup).toContain("Pick a date")
  })

  it("speaks the form's language with Western digits", () => {
    const markup = render(
      <FormDateField question={date} value="2026-12-04" onChange={() => undefined} />,
      "ar"
    )
    expect(markup).toContain("ديسمبر")
    expect(markup).toContain("2026")
  })
})
