import type { Question, QuestionCondition } from "@krypta/crypto"
import { describe, expect, it } from "vitest"
import format from "../../../packages/forms-core/form-format.json"
import ar from "../messages/ar.json"
import en from "../messages/en.json"
import { FORM_DESCRIPTION_MAX_LENGTH } from "./form-description"
import { FORM_LANGUAGES } from "./form-language"
import {
  FORM_MARKDOWN_MAX_BYTES,
  IMPORT_PROBLEM_CODES,
  QUESTION_KEYS,
  type ProblemCode,
} from "./form-markdown"
import { REPEATABLE_SETTINGS, SETTINGS_KEYS } from "./form-markdown-settings"
import { DEFAULT_FORM_SETTINGS, MAX_RESPONSES_LIMIT } from "./form-settings"
import {
  DEFAULT_FORM_THEME,
  FORM_THEME_PRESETS,
  FORM_TYPOGRAPHY_SIZES,
} from "./form-theme"
import {
  DEFAULT_RATING,
  DEFAULT_SCALE,
  SCALE_ENDS,
  STAR_COUNTS,
} from "./question-rating"
import { MAX_QUIZ_POINTS } from "./quiz"

// Typecheck fails here when `ProblemCode` and this object disagree; the test
// below then holds the object to the file.
const PROBLEM_CODE_TYPE: Record<ProblemCode, true> = {
  tooLarge: true,
  notText: true,
  unclosedSettings: true,
  textBeforeTitle: true,
  noTitle: true,
  emptyTitle: true,
  noQuestions: true,
  headingLevel: true,
  headingSpace: true,
  emptyLabel: true,
  emptySectionTitle: true,
  quoteOutOfPlace: true,
  listMarker: true,
  badBox: true,
  emptyOption: true,
  duplicateOption: true,
  mixedList: true,
  unknownLine: true,
  unknownKey: true,
  duplicateKey: true,
  emptyValue: true,
  unknownType: true,
  optionsNotAllowed: true,
  boxesNotAllowed: true,
  boxesNeeded: true,
  noOptions: true,
  keyNotAllowed: true,
  badYesNo: true,
  badRatingStyle: true,
  badRatingMin: true,
  badRatingMax: true,
  badId: true,
  duplicateId: true,
  badShowIf: true,
  unknownId: true,
  laterId: true,
  badConditionSource: true,
  rangeNeedsRating: true,
  badConditionValue: true,
  ambiguousShowIf: true,
  pageBreakOutOfPlace: true,
  noQuestion: true,
  badPoints: true,
  badAnswer: true,
  oneAnswerOnly: true,
  badNumber: true,
  useBoxes: true,
  notASetting: true,
  unknownSetting: true,
  badLanguage: true,
  badLayout: true,
  badTheme: true,
  badColour: true,
  unknownFont: true,
  badFontSize: true,
  badFontStyle: true,
  fontsUnavailable: true,
  badDate: true,
  badMaxResponses: true,
  pagesInFocus: true,
  descriptionTooLong: true,
}

// Typecheck fails here when a union gains or loses a member; the tests below
// hold the file's values to these objects.
const QUESTION_TYPES: Record<Question["type"], true> = {
  short_text: true,
  long_text: true,
  multiple_choice: true,
  checkboxes: true,
  dropdown: true,
  number: true,
  email: true,
  date: true,
  file_upload: true,
  rating: true,
}
const OPERATORS: Record<QuestionCondition["operator"], true> = {
  is: true,
  is_not: true,
  at_most: true,
  at_least: true,
}

describe("form-format.json", () => {
  it("is what the TypeScript modules export", () => {
    expect(FORM_MARKDOWN_MAX_BYTES).toBe(format.formMarkdownMaxBytes)
    expect(FORM_DESCRIPTION_MAX_LENGTH).toBe(format.formDescriptionMaxLength)
    expect(MAX_QUIZ_POINTS).toBe(format.maxQuizPoints)
    expect(MAX_RESPONSES_LIMIT).toBe(format.maxResponsesLimit)
    expect(IMPORT_PROBLEM_CODES).toEqual(format.importProblemCodes)
    expect(QUESTION_KEYS).toEqual(format.questionKeys)
    expect(SETTINGS_KEYS).toEqual(format.settingsKeys)
    expect([...REPEATABLE_SETTINGS]).toEqual(format.repeatableSettings)
    expect(FORM_LANGUAGES).toEqual(format.formLanguages)
    expect(FORM_THEME_PRESETS).toEqual(format.formThemePresets)
    expect(FORM_TYPOGRAPHY_SIZES).toEqual(format.formTypographySizes)
    expect(DEFAULT_FORM_THEME).toEqual(format.defaultFormTheme)
    expect(DEFAULT_FORM_SETTINGS).toEqual(format.defaultFormSettings)
    expect(DEFAULT_RATING).toEqual(format.defaultRating)
    expect(DEFAULT_SCALE).toEqual(format.defaultScale)
    expect(STAR_COUNTS).toEqual(format.starCounts)
    expect(SCALE_ENDS).toEqual(format.scaleEnds)
  })

  it("keeps values the TypeScript unions would reject out of the file", () => {
    expect(format.formLanguages).toEqual(["en", "ar"])
    expect(format.formLayouts).toEqual(["classic", "focus"])
    expect(Object.keys(format.formThemePresets)).toEqual([
      "forest",
      "ocean",
      "plum",
      "terracotta",
      "sunflower",
      "graphite",
    ])
    expect(Object.keys(format.formTypographySizes)).toEqual([
      "header",
      "question",
      "text",
    ])
    expect(Object.keys(format.formThemePresets)).toContain(
      format.defaultFormTheme.preset
    )
    for (const [role, sizes] of Object.entries(format.formTypographySizes)) {
      const typography =
        format.defaultFormTheme.typography[
          role as keyof typeof format.formTypographySizes
        ]
      expect(sizes).toContain(typography.size)
    }
    expect(format.defaultFormTheme.layout).toBe("classic")
  })

  it("keeps the ProblemCode type in step with the file", () => {
    expect(Object.keys(PROBLEM_CODE_TYPE)).toEqual(format.importProblemCodes)
  })

  it("starts a blank form on the forest preset", () => {
    expect(format.defaultFormTheme).toMatchObject({
      preset: "forest",
      ...format.formThemePresets.forest,
    })
  })

  it("names only question types and operators the code knows", () => {
    for (const type of Object.values(format.questionTypeNames)) {
      expect(Object.keys(QUESTION_TYPES)).toContain(type)
    }
    for (const [, operator] of format.showIfOperators) {
      expect(Object.keys(OPERATORS)).toContain(operator)
    }
  })

  it("starts a blank form's switches where the builder does", () => {
    expect(format.defaultFormSwitches).toEqual({
      allowResponseEditing: false,
      acceptingResponses: true,
      notifyOnResponse: true,
    })
  })

  it("lists each key and code once", () => {
    for (const list of [
      format.importProblemCodes,
      format.questionKeys,
      format.settingsKeys,
    ]) {
      expect(new Set(list).size).toBe(list.length)
    }
  })

  it("has a message for every problem code, in both languages", () => {
    const codes = [...format.importProblemCodes].sort()
    expect(Object.keys(en.formImport.problems).sort()).toEqual(codes)
    expect(Object.keys(ar.formImport.problems).sort()).toEqual(codes)
  })
})
