import type { Question } from "@krypta/crypto"
import { describe, expect, it } from "vitest"
import ar from "../messages/ar.json"
import en from "../messages/en.json"
import type { FontCatalogEntry } from "./fonts"
import { localDateTimeToUtcIso } from "./form-close-date"
import { FORM_DESCRIPTION_MAX_LENGTH } from "./form-description"
import {
  IMPORT_PROBLEM_CODES,
  QUESTION_KEYS,
  SETTINGS_KEYS,
  parseFormMarkdown,
  type FormStart,
  type ImportProblem,
} from "./form-markdown"
import { DEFAULT_FORM_SETTINGS } from "./form-settings"
import {
  DEFAULT_FORM_THEME,
  FORM_THEME_PRESETS,
  normalizeFormTheme,
} from "./form-theme"
import { reconcileAnswerKey } from "./quiz"

// Every code a test in this file saw, checked against the exported list last.
const seenCodes = new Set<string>()

const CATALOGUE: FontCatalogEntry[] = [
  {
    id: "fraunces",
    family: "Fraunces",
    category: "serif",
    variants: ["regular", "italic", "700"],
  },
  {
    id: "schibsted-grotesk",
    family: "Schibsted Grotesk",
    category: "sans-serif",
    variants: ["regular", "700"],
  },
  {
    id: "inter",
    family: "Inter",
    category: "sans-serif",
    variants: ["regular", "700"],
  },
]

function read(
  source: string,
  fonts: readonly FontCatalogEntry[] | null = CATALOGUE
) {
  let next = 0
  const result = parseFormMarkdown(source, {
    fonts,
    newId: () => `q${++next}`,
  })
  if (!result.ok) for (const p of result.problems) seenCodes.add(p.code)
  return result
}

function formOf(...lines: string[]): FormStart {
  const result = read(lines.join("\n"))
  if (!result.ok) {
    throw new Error(`expected a form, got ${JSON.stringify(result.problems)}`)
  }
  // Every key the reader produces is already what the builder would save,
  // and so is every theme.
  const { questions, answerKey, theme } = result.form
  if (answerKey)
    expect(reconcileAnswerKey(questions, answerKey)).toBe(answerKey)
  const families = CATALOGUE.map((font) => font.family)
  expect(normalizeFormTheme(theme, families)).toEqual(theme)
  return result.form
}

function problemsOf(...lines: string[]): ImportProblem[] {
  const result = read(lines.join("\n"))
  if (result.ok) throw new Error("expected problems, got a form")
  return result.problems
}

/** A form with these settings lines and one question. */
function withSettings(...settings: string[]): FormStart {
  return formOf("---", ...settings, "---", "# T", "## Q")
}

/** The problems of these settings lines, which start on line 2. */
function settingsProblems(...settings: string[]): ImportProblem[] {
  return problemsOf("---", ...settings, "---", "# T", "## Q")
}

const MINIMAL = [
  "# Event feedback",
  "",
  "## Your name *",
  "",
  "## Would you return?",
  "- Yes",
  "- Maybe",
  "- No",
]

describe("parseFormMarkdown", () => {
  it("reads the minimal file as a blank new form with two questions", () => {
    expect(formOf(...MINIMAL)).toEqual({
      title: "Event feedback",
      description: undefined,
      questions: [
        { id: "q1", type: "short_text", label: "Your name", required: true },
        {
          id: "q2",
          type: "multiple_choice",
          label: "Would you return?",
          options: ["Yes", "Maybe", "No"],
        },
      ],
      theme: DEFAULT_FORM_THEME,
      settings: DEFAULT_FORM_SETTINGS,
      answerKey: null,
      allowResponseEditing: false,
      acceptingResponses: true,
      closesAt: null,
      maxResponses: null,
      notifyOnResponse: true,
    })
  })

  it("keeps the description's line breaks and drops blank lines around it", () => {
    const form = formOf(
      "# T",
      "",
      "",
      "Tell us.",
      "",
      "It takes two minutes.",
      "",
      "## Q"
    )
    expect(form.description).toBe("Tell us.\n\nIt takes two minutes.")
  })

  it("joins quoted lines under a heading into a multi-line label", () => {
    const form = formOf(
      "# T",
      "## What went wrong?",
      "> Tell us as much as you like.",
      "> We read every answer."
    )
    expect(form.questions[0].label).toBe(
      "What went wrong?\nTell us as much as you like.\nWe read every answer."
    )
    expect(problemsOf("# T", "## Q", "- A", "> more")).toEqual([
      { line: 4, code: "quoteOutOfPlace" },
    ])
  })

  it("reads a boxed list as checkboxes and refuses a mixed one", () => {
    const form = formOf("# T", "## Q", "- [ ] A", "- [ ] B")
    expect(form.questions[0]).toEqual({
      id: "q1",
      type: "checkboxes",
      label: "Q",
      options: ["A", "B"],
    })
    expect(problemsOf("# T", "## Q", "- A", "- [ ] B")).toEqual([
      { line: 4, code: "mixedList" },
    ])
  })

  it("turns # and --- lines into page breaks on the next question", () => {
    const form = formOf("# T", "## A", "# About you", "## B", "---", "## C")
    expect(form.questions[1]).toEqual({
      id: "q2",
      type: "short_text",
      label: "B",
      pageBreakBefore: true,
      sectionTitle: "About you",
    })
    expect(form.questions[2]).toEqual({
      id: "q3",
      type: "short_text",
      label: "C",
      pageBreakBefore: true,
    })
  })

  it("refuses a page break with no question on either side", () => {
    expect(problemsOf("# T", "---", "## A")).toEqual([
      { line: 2, code: "pageBreakOutOfPlace" },
    ])
    expect(problemsOf("# T", "Intro.", "# Part", "## A")).toEqual([
      { line: 3, code: "pageBreakOutOfPlace" },
    ])
    expect(problemsOf("# T", "## A", "---", "# Part", "## B")).toEqual([
      { line: 4, code: "pageBreakOutOfPlace" },
    ])
    expect(problemsOf("# T", "## A", "---")).toEqual([
      { line: 3, code: "pageBreakOutOfPlace" },
    ])
    expect(problemsOf("# T", "## A", "---", "- Yes", "## B")).toEqual([
      { line: 4, code: "noQuestion" },
    ])
  })

  it("reads a backslash as making the next character literal", () => {
    const form = formOf(
      "# T",
      "\\# not a heading",
      "## Rate 5\\*",
      "## Pick",
      "- \\[x] literally",
      "- B"
    )
    expect(form.description).toBe("# not a heading")
    expect(form.questions[0]).toEqual({
      id: "q1",
      type: "short_text",
      label: "Rate 5*",
    })
    expect(form.questions[1].options).toEqual(["[x] literally", "B"])
  })

  it("reads CRLF line endings and a byte order mark as the plain file", () => {
    const plain = read(MINIMAL.join("\n"))
    expect(read("\uFEFF" + MINIMAL.join("\r\n"))).toEqual(plain)
  })

  it("names the file-wide problems on line 0", () => {
    expect(problemsOf("## Q")).toEqual([{ line: 0, code: "noTitle" }])
    expect(problemsOf("# T", "Just a description.")).toEqual([
      { line: 0, code: "noQuestions" },
    ])
  })

  it("refuses empty labels, empty options and repeated options", () => {
    expect(problemsOf("# T", "## ")).toEqual([{ line: 2, code: "emptyLabel" }])
    expect(problemsOf("# T", "## Q", "- A", "- ")).toEqual([
      { line: 4, code: "emptyOption" },
    ])
    expect(problemsOf("# T", "## Q", "- A", "- B", "- A")).toEqual([
      { line: 5, code: "duplicateOption", params: { value: "A" } },
    ])
  })

  it("refuses a line under a question that is neither a choice nor a key", () => {
    expect(problemsOf("# T", "## Q", "hello")).toEqual([
      { line: 3, code: "unknownLine" },
    ])
  })

  it("refuses a key it does not know", () => {
    expect(problemsOf("# T", "## Q", "tpye: rating")).toEqual([
      { line: 3, code: "unknownKey", params: { key: "tpye" } },
    ])
  })

  it("refuses a settings block that never closes, and only that", () => {
    expect(problemsOf("---", "layout: classic", "# T", "## Q")).toEqual([
      { line: 1, code: "unclosedSettings" },
    ])
  })

  it("reads past a closed settings block to the title", () => {
    const form = formOf("", "---", "layout: classic", "---", "", "# T", "## Q")
    expect(form.title).toBe("T")
  })

  it("names other markdown habits instead of reading them as text", () => {
    expect(problemsOf("# T", "## Q", "* Yes", "1. No")).toEqual([
      { line: 3, code: "listMarker" },
      { line: 4, code: "listMarker" },
    ])
    expect(problemsOf("# T", "## Q", "### Sub")).toEqual([
      { line: 3, code: "headingLevel" },
    ])
    expect(
      formOf("# T", "## Q", "  - Yes", "   - No").questions[0].options
    ).toEqual(["Yes", "No"])
  })

  it("reads a tab after the dash and a capital X like their plain forms", () => {
    expect(formOf("# T", "## Q", "-\tYes", "- No")).toEqual(
      formOf("# T", "## Q", "- Yes", "- No")
    )
    expect(formOf("# T", "## Q", "- [X] 2", "- [ ] 3")).toEqual(
      formOf("# T", "## Q", "- [x] 2", "- [ ] 3")
    )
  })

  it("refuses a box that is not exactly [ ] or [x] and a space", () => {
    expect(problemsOf("# T", "## Q", "- [x]2", "- [ ] 3")).toEqual([
      { line: 3, code: "badBox" },
    ])
    expect(problemsOf("# T", "## Q", "- [ ]A", "- [ ]B")).toEqual([
      { line: 3, code: "badBox" },
      { line: 4, code: "badBox" },
    ])
    expect(problemsOf("# T", "## Q", "- [v] Yes", "- [ ] No")).toEqual([
      { line: 3, code: "badBox" },
    ])
    expect(formOf("# T", "## Q", "- \\[x]2").questions[0].options).toEqual([
      "[x]2",
    ])
  })

  it("never reads an option with a colon as a key", () => {
    expect(
      formOf("# T", "## When?", "- 9:00", "- 10: late").questions[0]
    ).toEqual({
      id: "q1",
      type: "multiple_choice",
      label: "When?",
      options: ["9:00", "10: late"],
    })
  })

  it("refuses a file that is not text with one problem", () => {
    expect(problemsOf("# T", "## Q\u0000\u0000", "junk")).toEqual([
      { line: 0, code: "notText" },
    ])
    expect(problemsOf("\uFFFD\uFFFDPNG", "# T")).toEqual([
      { line: 0, code: "notText" },
    ])
  })

  it("collects every problem in line order", () => {
    expect(
      problemsOf("# T", "## Q", "- A", "- A", "## ", "* B", "- C", "> late")
    ).toEqual([
      { line: 4, code: "duplicateOption", params: { value: "A" } },
      { line: 5, code: "emptyLabel" },
      { line: 6, code: "listMarker" },
      { line: 8, code: "quoteOutOfPlace" },
    ])
  })

  it("refuses text before the title and a heading with no space", () => {
    expect(problemsOf("Hello", "# T", "## Q")).toEqual([
      { line: 1, code: "textBeforeTitle" },
    ])
    expect(problemsOf("# T", "##Q")).toEqual(
      [
        { line: 2, code: "headingSpace" },
        { line: 0, code: "noQuestions" },
      ].sort((a, b) => a.line - b.line)
    )
    expect(problemsOf("#", "## Q")).toEqual([{ line: 1, code: "emptyTitle" }])
  })

  it("names the real problem with a malformed title heading", () => {
    expect(problemsOf("#Event feedback", "## Q")).toEqual([
      { line: 1, code: "headingSpace" },
    ])
    expect(problemsOf("### Event feedback", "## Q")).toEqual([
      { line: 1, code: "headingLevel" },
    ])
    expect(problemsOf("", "#Event feedback", "Thanks", "## Q", "- A")).toEqual([
      { line: 2, code: "headingSpace" },
    ])
    expect(problemsOf("# T", "## A", "#", "## B")).toEqual([
      { line: 3, code: "emptySectionTitle" },
    ])
  })

  it("reads every type name, however it is spaced or cased", () => {
    const names: [string, Question["type"]][] = [
      ["short text", "short_text"],
      ["long_text", "long_text"],
      ["Long-Text", "long_text"],
      ["number", "number"],
      ["email", "email"],
      ["date", "date"],
      ["file", "file_upload"],
      ["file upload", "file_upload"],
      ["rating", "rating"],
    ]
    for (const [name, type] of names) {
      expect(
        formOf("# T", "## Q", `type: ${name}`).questions[0].type,
        name
      ).toBe(type)
    }
    for (const [name, type, option] of [
      ["multiple choice", "multiple_choice", "- A"],
      ["checkboxes", "checkboxes", "- [ ] A"],
      ["dropdown", "dropdown", "- A"],
    ]) {
      expect(
        formOf("# T", "## Q", `type: ${name}`, option).questions[0]
      ).toEqual({
        id: "q1",
        type,
        label: "Q",
        options: ["A"],
      })
    }
    expect(problemsOf("# T", "## Q", "type: ratings")).toEqual([
      { line: 3, code: "unknownType", params: { value: "ratings" } },
    ])
  })

  it("refuses a type that disagrees with the list under it", () => {
    expect(problemsOf("# T", "## Q", "type: email", "- A")).toEqual([
      { line: 4, code: "optionsNotAllowed" },
    ])
    expect(problemsOf("# T", "## Q", "type: dropdown", "- [ ] A")).toEqual([
      { line: 4, code: "boxesNotAllowed" },
    ])
    expect(
      problemsOf("# T", "## Q", "type: multiple choice", "- [ ] A")
    ).toEqual([{ line: 4, code: "boxesNotAllowed" }])
    expect(problemsOf("# T", "## Q", "type: checkboxes", "- A")).toEqual([
      { line: 4, code: "boxesNeeded" },
    ])
    expect(problemsOf("# T", "## Q", "type: dropdown")).toEqual([
      { line: 3, code: "noOptions" },
    ])
  })

  it("reads other: as a respondent's own answer on choice questions only", () => {
    expect(formOf("# T", "## Q", "- A", "other: yes").questions[0]).toEqual({
      id: "q1",
      type: "multiple_choice",
      label: "Q",
      options: ["A"],
      allowOther: true,
    })
    expect(
      formOf("# T", "## Q", "- [ ] A", "Other: YES").questions[0].allowOther
    ).toBe(true)
    expect(
      formOf("# T", "## Q", "- A", "other: no").questions[0]
    ).not.toHaveProperty("allowOther")
    expect(
      problemsOf("# T", "## Q", "type: dropdown", "- A", "other: yes")
    ).toEqual([{ line: 5, code: "keyNotAllowed", params: { key: "other" } }])
    expect(problemsOf("# T", "## Q", "- A", "other: maybe")).toEqual([
      { line: 4, code: "badYesNo", params: { key: "other", value: "maybe" } },
    ])
  })

  it("reads a rating's style, range and end labels", () => {
    expect(formOf("# T", "## Q", "type: rating").questions[0].rating).toEqual({
      style: "stars",
      min: 1,
      max: 5,
    })
    expect(
      formOf("# T", "## Q", "type: rating", "style: stars", "max: 10")
        .questions[0].rating
    ).toEqual({ style: "stars", min: 1, max: 10 })
    expect(
      formOf(
        "# T",
        "## Q",
        "type: rating",
        "style: Scale",
        "min: 0",
        "max: 10",
        "min-label: Bad",
        "max-label: Great"
      ).questions[0].rating
    ).toEqual({
      style: "scale",
      min: 0,
      max: 10,
      minLabel: "Bad",
      maxLabel: "Great",
    })
    expect(
      formOf("# T", "## Q", "type: rating", "style: scale").questions[0].rating
    ).toEqual({ style: "scale", min: 1, max: 5 })
    expect(problemsOf("# T", "## Q", "type: rating", "max: 11")).toEqual([
      { line: 4, code: "badRatingMax", params: { value: "11" } },
    ])
    expect(
      problemsOf("# T", "## Q", "type: rating", "style: scale", "max: 1")
    ).toEqual([{ line: 5, code: "badRatingMax", params: { value: "1" } }])
    expect(
      problemsOf("# T", "## Q", "type: rating", "style: scale", "min: 2")
    ).toEqual([{ line: 5, code: "badRatingMin", params: { value: "2" } }])
    expect(problemsOf("# T", "## Q", "type: rating", "style: hearts")).toEqual([
      { line: 4, code: "badRatingStyle", params: { value: "hearts" } },
    ])
    expect(problemsOf("# T", "## Q", "type: rating", "min-label: Bad")).toEqual(
      [{ line: 4, code: "keyNotAllowed", params: { key: "min-label" } }]
    )
    expect(problemsOf("# T", "## Q", "type: rating", "min: 1")).toEqual([
      { line: 4, code: "keyNotAllowed", params: { key: "min" } },
    ])
    expect(problemsOf("# T", "## Q", "max: 5")).toEqual([
      { line: 3, code: "keyNotAllowed", params: { key: "max" } },
    ])
    expect(problemsOf("# T", "## Q", "type: rating", "- A")).toEqual([
      { line: 4, code: "optionsNotAllowed" },
    ])
    expect(
      problemsOf("# T", "## Q", "type: rating", "style: scale", "max-label:")
    ).toEqual([{ line: 5, code: "emptyValue", params: { key: "max-label" } }])
  })

  it("points show-if at an earlier question's new id", () => {
    const form = formOf(
      "# T",
      "## How was it?",
      "id: food",
      "type: rating",
      "## Why?",
      "show-if: food at most 2",
      "## Come back?",
      "id: back",
      "- Yes",
      "- No",
      "## Why not?",
      "show-if: BACK is not Yes",
      "## Great",
      "show-if: Food is 5",
      "## Okay",
      "show-if: food at least 3"
    )
    expect(form.questions.map((q) => q.condition)).toEqual([
      undefined,
      { questionId: "q1", operator: "at_most", value: "2" },
      undefined,
      { questionId: "q3", operator: "is_not", value: "Yes" },
      { questionId: "q1", operator: "is", value: "5" },
      { questionId: "q1", operator: "at_least", value: "3" },
    ])
    expect(JSON.stringify(form)).not.toContain("food")
  })

  it("names each way a show-if or an id can be wrong", () => {
    const source = ["# T", "## Pick", "id: pick", "- Yes", "- No"]
    expect(problemsOf(...source, "## Q", "show-if: nope is Yes")).toEqual([
      { line: 7, code: "unknownId", params: { value: "nope" } },
    ])
    expect(
      problemsOf(
        "# T",
        "## Q",
        "show-if: later is Yes",
        "## Later",
        "id: later",
        "- Yes"
      )
    ).toEqual([{ line: 3, code: "laterId", params: { value: "later" } }])
    expect(
      problemsOf("# T", "## Q", "id: self", "- Yes", "show-if: self is Yes")
    ).toEqual([{ line: 5, code: "laterId", params: { value: "self" } }])
    expect(problemsOf(...source, "## Q", "id: PICK")).toEqual([
      { line: 7, code: "duplicateId", params: { value: "PICK" } },
    ])
    expect(problemsOf("# T", "## Q", "id: my food")).toEqual([
      { line: 3, code: "badId", params: { value: "my food" } },
    ])
    expect(problemsOf(...source, "## Q", "show-if: pick is yes")).toEqual([
      { line: 7, code: "badConditionValue", params: { value: "yes" } },
    ])
    expect(problemsOf(...source, "## Q", "show-if: pick at most 2")).toEqual([
      { line: 7, code: "rangeNeedsRating" },
    ])
    expect(
      problemsOf("# T", "## Name", "id: name", "## Q", "show-if: name is Bob")
    ).toEqual([
      { line: 5, code: "badConditionSource", params: { value: "name" } },
    ])
    expect(problemsOf(...source, "## Q", "show-if: pick Yes")).toEqual([
      { line: 7, code: "badShowIf" },
    ])
    expect(problemsOf(...source, "## Q", "show-if: pick is")).toEqual([
      { line: 7, code: "badShowIf" },
    ])
  })

  it("lets the source's options decide how a show-if with not reads", () => {
    expect(
      formOf(
        "# T",
        "## Q",
        "id: q",
        "- Yes",
        "- Not sure",
        "## Next",
        "show-if: q is Not sure"
      ).questions[1].condition
    ).toEqual({ questionId: "q1", operator: "is", value: "Not sure" })
    expect(
      formOf(
        "# T",
        "## Q",
        "id: q",
        "- Yes",
        "- No",
        "## Next",
        "show-if: q is not Yes"
      ).questions[1].condition
    ).toEqual({ questionId: "q1", operator: "is_not", value: "Yes" })
    expect(
      problemsOf(
        "# T",
        "## Q",
        "id: q",
        "- Applicable",
        "- Not Applicable",
        "## Next",
        "show-if: q is Not Applicable"
      )
    ).toEqual([{ line: 7, code: "ambiguousShowIf" }])
    expect(
      problemsOf(
        "# T",
        "## Q",
        "id: q",
        "- Yes",
        "- No",
        "## Next",
        "show-if: q is not sure"
      )
    ).toEqual([
      { line: 7, code: "badConditionValue", params: { value: "not sure" } },
    ])
  })

  it("refuses a key given twice under one question", () => {
    expect(problemsOf("# T", "## Q", "type: email", "type: date")).toEqual([
      { line: 4, code: "duplicateKey", params: { key: "type" } },
    ])
  })

  it("reads checked boxes as the correct options", () => {
    const form = formOf(
      "# T",
      "## Which are prime?",
      "- [x] 2",
      "- [x] 3",
      "- [ ] 4",
      "points: 3"
    )
    expect(form.answerKey).toEqual({
      enabled: true,
      questions: { q1: { points: 3, correct: ["2", "3"] } },
    })
    expect(form.questions[0].options).toEqual(["2", "3", "4"])
  })

  it("reads one answer naming an option on a single choice question", () => {
    const choice = ["# T", "## Capital of France?", "- Paris", "- Rome"]
    expect(formOf(...choice, "answer: Paris").answerKey).toEqual({
      enabled: true,
      questions: { q1: { points: 1, correct: ["Paris"] } },
    })
    expect(
      formOf(
        "# T",
        "## Capital?",
        "type: dropdown",
        "- Paris",
        "- Rome",
        "answer: Rome",
        "points: 4"
      ).answerKey?.questions
    ).toEqual({ q1: { points: 4, correct: ["Rome"] } })
    expect(problemsOf(...choice, "answer: Lyon")).toEqual([
      { line: 5, code: "badAnswer", params: { value: "Lyon" } },
    ])
    expect(problemsOf(...choice, "answer: paris")).toEqual([
      { line: 5, code: "badAnswer", params: { value: "paris" } },
    ])
    expect(problemsOf(...choice, "answer: Paris", "answer: Rome")).toEqual([
      { line: 6, code: "oneAnswerOnly" },
    ])
  })

  it("reads each answer line on short text as an accepted answer", () => {
    const form = formOf(
      "# T",
      "## Capital of France?",
      "answer: Paris",
      "answer: paris, france",
      "points: 2"
    )
    expect(form.answerKey?.questions).toEqual({
      q1: { points: 2, accepted: ["Paris", "paris, france"] },
    })
  })

  it("reads a number answer and refuses one that is not a number", () => {
    const number = ["# T", "## How many?", "type: number"]
    expect(formOf(...number, "answer: 42").answerKey?.questions).toEqual({
      q1: { points: 1, value: 42 },
    })
    expect(formOf(...number, "answer: -1.5").answerKey?.questions).toEqual({
      q1: { points: 1, value: -1.5 },
    })
    expect(problemsOf(...number, "answer: forty")).toEqual([
      { line: 4, code: "badNumber", params: { value: "forty" } },
    ])
    expect(problemsOf(...number, "answer: 1e3")).toEqual([
      { line: 4, code: "badNumber", params: { value: "1e3" } },
    ])
    expect(problemsOf(...number, "answer: 1", "answer: 2")).toEqual([
      { line: 5, code: "oneAnswerOnly" },
    ])
  })

  it("refuses a number answer that would not survive as written", () => {
    const number = ["# T", "## How many?", "type: number"]
    const long = "12345678901234567890123"
    expect(problemsOf(...number, `answer: ${long}`)).toEqual([
      { line: 4, code: "badNumber", params: { value: long } },
    ])
    const huge = "9".repeat(400)
    expect(problemsOf(...number, `answer: ${huge}`)).toEqual([
      { line: 4, code: "badNumber", params: { value: huge } },
    ])
    expect(
      formOf(...number, "answer: 1234567890.12345").answerKey?.questions
    ).toEqual({ q1: { points: 1, value: 1234567890.12345 } })
    expect(problemsOf(...number, "answer: 1234567890.123456")).toEqual([
      {
        line: 4,
        code: "badNumber",
        params: { value: "1234567890.123456" },
      },
    ])
    expect(formOf(...number, "answer: -0.000123").answerKey?.questions).toEqual(
      { q1: { points: 1, value: -0.000123 } }
    )
  })

  it("allows points alone where there is no answer to mark", () => {
    const form = formOf("# T", "## Tell us why", "type: long text", "points: 5")
    expect(form.answerKey).toEqual({
      enabled: true,
      questions: { q1: { points: 5 } },
    })
    expect(
      problemsOf("# T", "## Why?", "type: long text", "answer: Because")
    ).toEqual([{ line: 4, code: "keyNotAllowed", params: { key: "answer" } }])
    expect(
      problemsOf("# T", "## Q", "- [ ] A", "- [ ] B", "answer: A")
    ).toEqual([{ line: 5, code: "useBoxes" }])
  })

  it("refuses points that are not a whole number from 0 to 100", () => {
    for (const value of ["101", "-1", "1.5", "five"]) {
      expect(problemsOf("# T", "## Q", `points: ${value}`)).toEqual([
        { line: 3, code: "badPoints", params: { value } },
      ])
    }
    expect(formOf("# T", "## Q", "points: 100").answerKey?.questions).toEqual({
      q1: { points: 100 },
    })
    expect(problemsOf("# T", "## Q", "points: 1", "points: 2")).toEqual([
      { line: 4, code: "duplicateKey", params: { key: "points" } },
    ])
  })

  it("keys the answer key by the new question ids", () => {
    const form = formOf(
      "# T",
      "## A",
      "id: first",
      "## B",
      "- Yes",
      "- No",
      "answer: No"
    )
    expect(Object.keys(form.answerKey?.questions ?? {})).toEqual(["q2"])
  })

  it("gives no answer key when no question has a quiz line", () => {
    expect(formOf(...MINIMAL).answerKey).toBeNull()
    expect(formOf("# T", "## Q", "- [ ] A", "- [ ] B").answerKey).toBeNull()
  })

  it("keeps Arabic labels, options and show-if values exactly as written", () => {
    const form = formOf(
      "# استبيان",
      "## هل أعجبك الطعام؟",
      "id: food",
      "- نعم",
      "- لا",
      "## ما الطبق المفضل؟",
      "show-if: food is نعم"
    )
    expect(form.title).toBe("استبيان")
    expect(form.questions).toEqual([
      {
        id: "q1",
        type: "multiple_choice",
        label: "هل أعجبك الطعام؟",
        options: ["نعم", "لا"],
      },
      {
        id: "q2",
        type: "short_text",
        label: "ما الطبق المفضل؟",
        condition: { questionId: "q1", operator: "is", value: "نعم" },
      },
    ])
  })

  it("reads every setting of the full example", () => {
    const form = withSettings(
      "language: en",
      "layout: classic",
      "theme: ocean",
      "accent: #224466",
      "header-font: Fraunces",
      "header-size: 30",
      "confirmation: Thanks for your feedback!",
      "one-response: yes",
      "closes: 2030-12-31 17:00",
      "max-responses: 200"
    )
    expect(form.theme).toEqual({
      preset: "custom",
      accentColor: "#224466",
      backgroundColor: FORM_THEME_PRESETS.ocean.backgroundColor,
      typography: {
        header: { font: "Fraunces", size: 30 },
        question: DEFAULT_FORM_THEME.typography.question,
        text: DEFAULT_FORM_THEME.typography.text,
      },
      allowDarkMode: false,
      layout: "classic",
    })
    expect(form.settings).toEqual({
      allowMultipleResponses: false,
      confirmationMessage: "Thanks for your feedback!",
    })
    expect(form.closesAt).toBe(localDateTimeToUtcIso("2030-12-31T17:00"))
    expect(form.maxResponses).toBe(200)
    // Nothing above changed the theme a blank form starts from.
    expect(DEFAULT_FORM_THEME.preset).toBe("forest")
    expect(DEFAULT_FORM_THEME.typography.header.size).toBe(24)
  })

  it("reads a theme alone as the preset and both its colours", () => {
    expect(withSettings("theme: Plum").theme).toMatchObject({
      preset: "plum",
      ...FORM_THEME_PRESETS.plum,
    })
    expect(withSettings("background: #FFFFFF").theme).toMatchObject({
      preset: "custom",
      accentColor: FORM_THEME_PRESETS.forest.accentColor,
      backgroundColor: "#ffffff",
    })
    expect(settingsProblems("theme: teal")).toEqual([
      { line: 2, code: "badTheme", params: { value: "teal" } },
    ])
  })

  it("keeps a language only when it is not English", () => {
    expect(withSettings("language: en").theme).not.toHaveProperty("language")
    expect(withSettings("language: AR").theme.language).toBe("ar")
    expect(settingsProblems("language: fr")).toEqual([
      { line: 2, code: "badLanguage", params: { value: "fr" } },
    ])
  })

  it("reads fonts, sizes and styles against the catalogue", () => {
    expect(
      withSettings("question-font: inter").theme.typography.question
    ).toEqual({ font: "Inter", size: 14 })
    expect(
      withSettings("header-font: fraunces", "header-style: 700").theme
        .typography.header
    ).toEqual({ font: "Fraunces", size: 24, variant: "700" })
    expect(withSettings("text-size: 18").theme.typography.text.size).toBe(18)
    expect(settingsProblems("header-font: Comic Sans")).toEqual([
      { line: 2, code: "unknownFont", params: { value: "Comic Sans" } },
    ])
    // Schibsted Grotesk, the default for questions, has no italic here.
    expect(settingsProblems("question-style: italic")).toEqual([
      {
        line: 2,
        code: "badFontStyle",
        params: { value: "italic", font: "Schibsted Grotesk" },
      },
    ])
    expect(settingsProblems("text-size: 20")).toEqual([
      { line: 2, code: "badFontSize", params: { value: "20" } },
    ])
  })

  it("needs the catalogue only for a font or style key", () => {
    const source = (...settings: string[]) =>
      ["---", ...settings, "---", "# T", "## Q"].join("\n")
    const refused = read(source("header-font: Fraunces"), null)
    expect(refused).toEqual({
      ok: false,
      problems: [{ line: 2, code: "fontsUnavailable" }],
    })
    expect(read(source("header-size: 30", "layout: focus"), null).ok).toBe(true)
  })

  it("refuses a colour that is not #rrggbb", () => {
    expect(settingsProblems("accent: #12345")).toEqual([
      { line: 2, code: "badColour", params: { value: "#12345" } },
    ])
  })

  it("joins repeated confirmation lines and keeps their colons", () => {
    expect(
      withSettings("confirmation: First line", "confirmation: Second line")
        .settings.confirmationMessage
    ).toBe("First line\nSecond line")
    expect(
      withSettings("confirmation: Note: we reply within a day").settings
        .confirmationMessage
    ).toBe("Note: we reply within a day")
  })

  it("reads a close date in local time and refuses one that does not exist", () => {
    expect(withSettings("closes: 2030-12-31").closesAt).toBe(
      localDateTimeToUtcIso("2030-12-31T23:59")
    )
    expect(settingsProblems("closes: 2026-02-30")).toEqual([
      { line: 2, code: "badDate", params: { value: "2026-02-30" } },
    ])
    expect(settingsProblems("closes: 31/12/2030")).toEqual([
      { line: 2, code: "badDate", params: { value: "31/12/2030" } },
    ])
  })

  it("settles a close date inside a skipped hour without throwing", () => {
    // 2030-03-10 02:30 does not exist in zones that spring forward that night
    // (America/New_York, where the fixtures are recorded), so the parser may
    // refuse it; elsewhere it is an ordinary time. Either way it must answer.
    const result = read(
      ["---", "closes: 2030-03-10 02:30", "---", "# T", "## Q"].join("\n")
    )
    expect(typeof result.ok).toBe("boolean")
  })

  it("reads the response limits and switches", () => {
    expect(settingsProblems("max-responses: 0")).toEqual([
      { line: 2, code: "badMaxResponses", params: { value: "0" } },
    ])
    const form = withSettings(
      "one-response: yes",
      "edit-responses: yes",
      "accepting: no",
      "notify: no",
      "dark-mode: yes"
    )
    expect(form.settings.allowMultipleResponses).toBe(false)
    expect(form.allowResponseEditing).toBe(true)
    expect(form.acceptingResponses).toBe(false)
    expect(form.notifyOnResponse).toBe(false)
    expect(form.theme.allowDarkMode).toBe(true)
    expect(settingsProblems("notify: maybe")).toEqual([
      { line: 2, code: "badYesNo", params: { key: "notify", value: "maybe" } },
    ])
  })

  it("lets quiz: no keep the key switched off, and quiz: yes start one", () => {
    const off = formOf(
      "---",
      "quiz: no",
      "---",
      "# T",
      "## Capital?",
      "answer: Paris"
    )
    expect(off.answerKey).toEqual({
      enabled: false,
      questions: { q1: { points: 1, accepted: ["Paris"] } },
    })
    expect(withSettings("quiz: yes").answerKey).toEqual({
      enabled: true,
      questions: {},
    })
  })

  it("refuses page breaks in a Focus form, on the break's line", () => {
    expect(
      problemsOf("---", "layout: focus", "---", "# T", "## A", "---", "## B")
    ).toEqual([{ line: 6, code: "pagesInFocus" }])
    expect(
      problemsOf("---", "layout: Focus", "---", "# T", "## A", "# Part", "## B")
    ).toEqual([{ line: 6, code: "pagesInFocus" }])
    expect(withSettings("layout: focus").theme.layout).toBe("focus")
  })

  it("refuses a description longer than the builder takes", () => {
    const long = "x".repeat(FORM_DESCRIPTION_MAX_LENGTH + 1)
    expect(problemsOf("# T", long, "## Q")).toEqual([
      {
        line: 2,
        code: "descriptionTooLong",
        params: { max: FORM_DESCRIPTION_MAX_LENGTH },
      },
    ])
    expect(
      formOf("# T", "x".repeat(FORM_DESCRIPTION_MAX_LENGTH), "## Q").description
    ).toHaveLength(FORM_DESCRIPTION_MAX_LENGTH)
  })

  it("refuses an unknown, repeated or malformed setting", () => {
    expect(settingsProblems("colour: red")).toEqual([
      { line: 2, code: "unknownSetting", params: { key: "colour" } },
    ])
    expect(settingsProblems("layout: classic", "layout: focus")).toEqual([
      { line: 3, code: "duplicateKey", params: { key: "layout" } },
    ])
    expect(settingsProblems("layout: grid")).toEqual([
      { line: 2, code: "badLayout", params: { value: "grid" } },
    ])
    expect(settingsProblems("just some words")).toEqual([
      { line: 2, code: "notASetting" },
    ])
  })

  it("exports both key lists in the format guide's order", () => {
    expect(SETTINGS_KEYS).toEqual([
      "language",
      "layout",
      "dark-mode",
      "theme",
      "accent",
      "background",
      "header-font",
      "question-font",
      "text-font",
      "header-size",
      "question-size",
      "text-size",
      "header-style",
      "question-style",
      "text-style",
      "confirmation",
      "one-response",
      "edit-responses",
      "accepting",
      "notify",
      "closes",
      "max-responses",
      "quiz",
    ])
    expect(QUESTION_KEYS).toEqual([
      "id",
      "type",
      "other",
      "style",
      "min",
      "max",
      "min-label",
      "max-label",
      "show-if",
      "points",
      "answer",
    ])
  })

  it("lists every code it produced", () => {
    expect(seenCodes.size).toBeGreaterThan(0)
    for (const code of seenCodes) expect(IMPORT_PROBLEM_CODES).toContain(code)
  })

  it("has a message for every code in both languages", () => {
    for (const code of IMPORT_PROBLEM_CODES) {
      expect(en.formImport.problems, code).toHaveProperty(code)
      expect(ar.formImport.problems, code).toHaveProperty(code)
    }
  })
})
