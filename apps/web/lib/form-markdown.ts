import { parseFormMarkdown as parseInCore } from "@krypta/crypto/forms"
import type { CreateFormInput } from "./create-form"
import type { FontCatalogEntry } from "./fonts"
import { localDateTimeToUtcIso, utcIsoToLocalDateTime } from "./form-close-date"

/**
 * Reads a form written in krypta's own markdown structure into the state the
 * New form page holds, or lists every problem in the file by line.
 *
 * The reading itself is the Rust core's (`packages/forms-core/src/markdown/`), the
 * same reader the command-line client runs, called here through the crypto
 * package's forms module (`@krypta/crypto/forms`, a second WebAssembly module
 * only a form creator's pages load). This module supplies what the core
 * leaves to its caller: question ids and the creator's time zone. The forms
 * module must be ready first (`ensureFormsReady()`); `readFormMarkdownFile`
 * sees to that. The format's constants are in `form-markdown-format.ts`.
 *
 * Pure on purpose: no fetch, no React, no logging. The file is read in the
 * browser and nothing about it, not its name and not a line of it, is sent
 * anywhere. Strict on purpose too: any problem means nothing is imported, and
 * no value is corrected on the creator's behalf, because a form that quietly
 * differs from the file is worse than one that refuses to load.
 */

export {
  FORM_MARKDOWN_MAX_BYTES,
  IMPORT_PROBLEM_CODES,
  QUESTION_KEYS,
  SETTINGS_KEYS,
} from "./form-markdown-format"

/**
 * The codes as a type only, so code that names one is typechecked. JSON
 * widens a list to `string[]`, so the union is written out here and
 * `form-format.test.ts` checks it against the file, which is the one list the
 * Rust reader shares.
 */
export type ProblemCode =
  | "tooLarge"
  | "notText"
  | "unclosedSettings"
  | "textBeforeTitle"
  | "noTitle"
  | "emptyTitle"
  | "noQuestions"
  | "headingLevel"
  | "headingSpace"
  | "emptyLabel"
  | "emptySectionTitle"
  | "quoteOutOfPlace"
  | "listMarker"
  | "badBox"
  | "emptyOption"
  | "duplicateOption"
  | "mixedList"
  | "unknownLine"
  | "unknownKey"
  | "duplicateKey"
  | "emptyValue"
  | "unknownType"
  | "optionsNotAllowed"
  | "boxesNotAllowed"
  | "boxesNeeded"
  | "noOptions"
  | "keyNotAllowed"
  | "badYesNo"
  | "badRatingStyle"
  | "badRatingMin"
  | "badRatingMax"
  | "badId"
  | "duplicateId"
  | "badShowIf"
  | "unknownId"
  | "laterId"
  | "badConditionSource"
  | "rangeNeedsRating"
  | "badConditionValue"
  | "ambiguousShowIf"
  | "pageBreakOutOfPlace"
  | "noQuestion"
  | "badPoints"
  | "badAnswer"
  | "oneAnswerOnly"
  | "badNumber"
  | "useBoxes"
  | "notASetting"
  | "unknownSetting"
  | "badLanguage"
  | "badLayout"
  | "badTheme"
  | "badColour"
  | "unknownFont"
  | "badFontSize"
  | "badFontStyle"
  | "fontsUnavailable"
  | "badDate"
  | "badMaxResponses"
  | "pagesInFocus"
  | "descriptionTooLong"

export type FormStart = Omit<CreateFormInput, "accountKey">

export type ImportProblem = {
  /** 1-based; 0 for the file as a whole. */
  line: number
  /** A key under `formImport.problems`. */
  code: string
  params?: Record<string, string | number>
}

export type FormMarkdownResult =
  { ok: true; form: FormStart } | { ok: false; problems: ImportProblem[] }

export type Report = (
  line: number,
  code: ProblemCode,
  params?: Record<string, string | number>
) => void

/** A `key: value` line, kept with its line number for the key readers. */
export type KeyLine = { key: string; value: string; line: number }

/**
 * A `closes` line's local `YYYY-MM-DDTHH:MM` as a UTC instant, or null when
 * the creator's clock does not have that moment: a date the calendar lacks
 * (30 February) or a time a daylight-saving change skips. `Date` would roll
 * either over to another moment, so only a conversion that comes back to the
 * same local string is accepted.
 */
function localToUtc(local: string): string | null {
  const iso = localDateTimeToUtcIso(local)
  return iso !== null && utcIsoToLocalDateTime(iso) === local ? iso : null
}

export function parseFormMarkdown(
  source: string,
  context: {
    /** null: the catalogue could not be loaded. */
    fonts: readonly FontCatalogEntry[] | null
    newId?: () => string
  }
): FormMarkdownResult {
  return parseInCore(source, {
    fonts: context.fonts,
    // An arrow, not `crypto.randomUUID` itself: called without its `this`,
    // a browser throws "Illegal invocation".
    newId: context.newId ?? (() => crypto.randomUUID()),
    localToUtc,
  }) as FormMarkdownResult
}
