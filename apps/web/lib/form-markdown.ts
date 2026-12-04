import type {
  Question,
  QuestionCondition,
  RatingSettings,
} from "@krypta/crypto"
import type { CreateFormInput } from "./create-form"
import type { FontCatalogEntry } from "./fonts"
import { FORM_DESCRIPTION_MAX_LENGTH } from "./form-description"
import {
  readSettings,
  readYesNo,
  REPEATABLE_SETTINGS,
  SETTINGS_KEYS,
} from "./form-markdown-settings"
import { conditionValues, isRangeOperator } from "./form-visibility"
import { hasDuplicateOptions } from "./question-options"
import {
  DEFAULT_RATING,
  DEFAULT_SCALE,
  SCALE_ENDS,
  STAR_COUNTS,
} from "./question-rating"
import { MAX_QUIZ_POINTS, type AnswerKey, type AnswerKeyEntry } from "./quiz"

/**
 * Reads a form written in krypta's own markdown structure into the state the
 * New form page holds, or lists every problem in the file by line.
 *
 * Pure on purpose: no fetch, no React, no logging. The file is read in the
 * browser and nothing about it, not its name and not a line of it, is sent
 * anywhere. Strict on purpose too: any problem means nothing is imported, and
 * no value is corrected on the creator's behalf, because a form that quietly
 * differs from the file is worse than one that refuses to load.
 *
 * Reading is two steps. The first decides the file's structure line by line
 * (settings block, title, description, questions, page breaks) and collects
 * key lines with their line numbers without judging them. The second turns
 * each question into a `Question`, which is where key lines are interpreted.
 * A last step resolves `id` and `show-if` once every question exists, since a
 * condition names an earlier question and must be told apart from a typo.
 * The settings block is read in `form-markdown-settings.ts`, from key lines
 * collected here the same way a question's are.
 */

export { SETTINGS_KEYS }

/** The largest file the import accepts, checked before it is read. */
export const FORM_MARKDOWN_MAX_BYTES = 100 * 1024

/** Every code the reader can emit; each is a key under `formImport.problems`. */
export const IMPORT_PROBLEM_CODES = [
  "tooLarge",
  "notText",
  "unclosedSettings",
  "textBeforeTitle",
  "noTitle",
  "emptyTitle",
  "noQuestions",
  "headingLevel",
  "headingSpace",
  "emptyLabel",
  "emptySectionTitle",
  "quoteOutOfPlace",
  "listMarker",
  "badBox",
  "emptyOption",
  "duplicateOption",
  "mixedList",
  "unknownLine",
  "unknownKey",
  "duplicateKey",
  "emptyValue",
  "unknownType",
  "optionsNotAllowed",
  "boxesNotAllowed",
  "boxesNeeded",
  "noOptions",
  "keyNotAllowed",
  "badYesNo",
  "badRatingStyle",
  "badRatingMin",
  "badRatingMax",
  "badId",
  "duplicateId",
  "badShowIf",
  "unknownId",
  "laterId",
  "badConditionSource",
  "rangeNeedsRating",
  "badConditionValue",
  "ambiguousShowIf",
  "pageBreakOutOfPlace",
  "noQuestion",
  "badPoints",
  "badAnswer",
  "oneAnswerOnly",
  "badNumber",
  "useBoxes",
  "notASetting",
  "unknownSetting",
  "badLanguage",
  "badLayout",
  "badTheme",
  "badColour",
  "unknownFont",
  "badFontSize",
  "badFontStyle",
  "fontsUnavailable",
  "badDate",
  "badMaxResponses",
  "pagesInFocus",
  "descriptionTooLong",
] as const

type ProblemCode = (typeof IMPORT_PROBLEM_CODES)[number]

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

type OptionLine = {
  text: string
  /** Written `- [ ] text` or `- [x] text` rather than `- text`. */
  boxed: boolean
  checked: boolean
  line: number
}

type QuestionDraft = {
  line: number
  /** The heading's text, without the required marker. */
  label: string
  /** Further lines of the question, from `> ` lines. */
  labelLines: string[]
  required: boolean
  /** The page break before this question, with the line it was written on. */
  pageBreak: PageBreak | null
  options: OptionLine[]
  keys: KeyLine[]
}

type PageBreak = { line: number; sectionTitle?: string }

type FileStructure = {
  /** Non-blank lines inside the settings block, not yet interpreted. */
  settings: { text: string; line: number }[]
  title: string | undefined
  description: string | undefined
  /** The description's first line, for a problem with it as a whole. */
  descriptionLine: number
  questions: QuestionDraft[]
}

type LineShape =
  | { kind: "blank" }
  | { kind: "rule" }
  | { kind: "heading"; level: 1 | 2; text: string }
  | { kind: "deepHeading" }
  | { kind: "headingSpace" }
  | { kind: "quote"; text: string }
  | { kind: "option"; text: string; boxed: boolean; checked: boolean }
  | { kind: "listMarker" }
  | { kind: "badBox" }
  | { kind: "key"; key: string; value: string }
  | { kind: "text" }

export function parseFormMarkdown(
  source: string,
  context: {
    /** null: the catalogue could not be loaded. */
    fonts: readonly FontCatalogEntry[] | null
    newId?: () => string
  }
): FormMarkdownResult {
  // An image or a PDF picked by mistake decodes to NUL and replacement
  // characters. One problem says so, rather than one per line of noise.
  if (source.includes("\u0000") || source.includes("\uFFFD")) {
    return { ok: false, problems: [{ line: 0, code: "notText" }] }
  }

  const problems: ImportProblem[] = []
  const report: Report = (line, code, params) => {
    problems.push(params ? { line, code, params } : { line, code })
  }

  const structure = readStructure(normaliseLines(source), report)
  if ("unclosedSettingsAt" in structure) {
    // Everything after the opening line was read as settings, so any other
    // problem would describe a file the creator did not write.
    return {
      ok: false,
      problems: [
        { line: structure.unclosedSettingsAt, code: "unclosedSettings" },
      ],
    }
  }

  const settingLines: KeyLine[] = []
  for (const { text, line } of structure.settings) {
    const shape = shapeOf(text)
    if (shape.kind === "key") {
      settingLines.push({ key: shape.key, value: shape.value, line })
    } else report(line, "notASetting")
  }
  const { keys: settingKeys, repeated: confirmation } = readKeys(
    settingLines,
    SETTING_RULES,
    report
  )
  const fileSettings = readSettings(
    settingKeys,
    confirmation,
    context.fonts,
    report
  )

  if (
    structure.description !== undefined &&
    structure.description.length > FORM_DESCRIPTION_MAX_LENGTH
  ) {
    report(structure.descriptionLine, "descriptionTooLong", {
      max: FORM_DESCRIPTION_MAX_LENGTH,
    })
  }

  const newId = context.newId ?? (() => crypto.randomUUID())
  const built = structure.questions.map((draft) =>
    buildQuestion(draft, newId(), report)
  )
  resolveConditions(built, report)

  // Focus shows one question at a time and ignores pages, so a break would
  // import as a form that differs from the file.
  if (fileSettings.theme.layout === "focus") {
    for (const draft of structure.questions) {
      if (draft.pageBreak) report(draft.pageBreak.line, "pagesInFocus")
    }
  }

  const questions = built.map(({ question }) => question)
  const entries = built.flatMap(({ question, entry }) =>
    entry ? [[question.id, entry] as const] : []
  )
  // With no `quiz` line, quiz mode is on when any question carries a quiz
  // line. `quiz: no` keeps the key and leaves it off, as switching quiz mode
  // off in the builder does; `quiz: yes` starts an empty one.
  const answerKey: AnswerKey | null =
    entries.length > 0 || fileSettings.quiz
      ? {
          enabled: fileSettings.quiz ?? true,
          questions: Object.fromEntries(entries),
        }
      : null

  if (problems.length > 0) {
    return { ok: false, problems: problems.sort((a, b) => a.line - b.line) }
  }

  return {
    ok: true,
    form: {
      title: structure.title ?? "",
      description: structure.description,
      questions,
      theme: fileSettings.theme,
      settings: fileSettings.settings,
      answerKey,
      allowResponseEditing: fileSettings.allowResponseEditing,
      acceptingResponses: fileSettings.acceptingResponses,
      closesAt: fileSettings.closesAt,
      maxResponses: fileSettings.maxResponses,
      notifyOnResponse: fileSettings.notifyOnResponse,
    },
  }
}

/** Byte order mark dropped, CRLF read as LF, each line trimmed. */
function normaliseLines(source: string): string[] {
  return source
    .replace(/^\uFEFF/, "")
    .replace(/\r\n?/g, "\n")
    .split("\n")
    .map((line) => line.trim())
}

/**
 * Removes the backslash from an escaped structure character. Only those
 * characters, so a backslash in ordinary text (a Windows path) is kept.
 */
function unescape(text: string): string {
  return text.replace(/\\([#*[>-])/g, "$1")
}

/**
 * What a trimmed line is, before knowing where it sits. A line starting with
 * a backslash is always text: that is what the escape is for.
 */
function shapeOf(text: string): LineShape {
  if (text === "") return { kind: "blank" }
  if (text.startsWith("\\")) return { kind: "text" }
  if (text === "---") return { kind: "rule" }

  const heading = /^(#+)(.*)$/.exec(text)
  if (heading) {
    const [, hashes, rest] = heading
    if (rest !== "" && !/^\s/.test(rest)) return { kind: "headingSpace" }
    if (hashes.length > 2) return { kind: "deepHeading" }
    return {
      kind: "heading",
      level: hashes.length === 1 ? 1 : 2,
      text: rest.trim(),
    }
  }

  if (text.startsWith(">")) return { kind: "quote", text: text.slice(1).trim() }

  // A dash, then any whitespace (a tab from an editor counts), then the text.
  const option = /^-(?:\s+(.*))?$/.exec(text)
  if (option) {
    const body = option[1] ?? ""
    const box = /^\[([ xX])\](?:\s+(.*))?$/.exec(body)
    if (box) {
      return {
        kind: "option",
        text: box[2] ?? "",
        boxed: true,
        checked: box[1] !== " ",
      }
    }
    // An option starting with `[` is a box or nothing; `\[` makes it text.
    if (body.startsWith("[")) return { kind: "badBox" }
    return { kind: "option", text: body, boxed: false, checked: false }
  }

  // Other markdown list habits (`* Yes`, `+ Yes`, `1. Yes`, `-Yes`), named
  // as such rather than reported as an unknown line.
  if (/^([*+]|\d+[.)])(\s|$)/.test(text) || text.startsWith("-")) {
    return { kind: "listMarker" }
  }

  // A single word, then a colon and a space; the value is everything after
  // the first `: `, so `confirmation: Note: we reply` keeps its colon.
  const key = /^([A-Za-z0-9-]+):(?:\s+(.*))?$/.exec(text)
  if (key) {
    return { kind: "key", key: key[1].toLowerCase(), value: key[2] ?? "" }
  }

  return { kind: "text" }
}

/**
 * Decides the file's structure in one pass. Returns the opening line when a
 * settings block opens and never closes, since nothing after it can be read.
 */
function readStructure(
  lines: string[],
  report: Report
): FileStructure | { unclosedSettingsAt: number } {
  const settings: FileStructure["settings"] = []
  let index = 0

  const first = lines.findIndex((line) => line !== "")
  if (first !== -1 && lines[first] === "---") {
    const close = lines.indexOf("---", first + 1)
    if (close === -1) return { unclosedSettingsAt: first + 1 }
    for (let i = first + 1; i < close; i++) {
      if (lines[i] !== "") settings.push({ text: lines[i], line: i + 1 })
    }
    index = close + 1
  }

  let title: string | undefined
  const description: string[] = []
  let descriptionLine = 0
  const questions: QuestionDraft[] = []
  let current: QuestionDraft | null = null
  let pendingBreak: PageBreak | null = null
  let place: "title" | "description" | "questions" = "title"
  let titleMalformed = false

  // The break waiting for the next question. One with no question before
  // it, or a second before the next question, is reported and dropped.
  const pageBreak = (line: number, sectionTitle?: string) => {
    if (questions.length === 0 || pendingBreak) {
      report(line, "pageBreakOutOfPlace")
      return pendingBreak
    }
    return sectionTitle ? { line, sectionTitle } : { line }
  }

  for (; index < lines.length; index++) {
    const text = lines[index]
    const line = index + 1
    const shape = shapeOf(text)

    if (place === "title") {
      if (shape.kind === "blank") continue
      if (shape.kind === "heading" && shape.level === 1) {
        title = unescape(shape.text)
        if (title === "") report(line, "emptyTitle")
        place = "description"
        continue
      }
      if (shape.kind === "headingSpace" || shape.kind === "deepHeading") {
        // A title written with the wrong number of "#" signs or no space.
        // Read on as if it were the title, so the one mistake is the one
        // reported rather than a cascade of textBeforeTitle and noTitle.
        report(
          line,
          shape.kind === "headingSpace" ? "headingSpace" : "headingLevel"
        )
        titleMalformed = true
        place = "description"
        continue
      }
      if (shape.kind !== "heading") {
        report(line, "textBeforeTitle")
        continue
      }
      // A question with no title above it: noTitle is reported at the end.
      place = "questions"
    }

    if (place === "description") {
      if (shape.kind === "heading" || shape.kind === "rule") {
        place = "questions"
      } else {
        if (shape.kind === "deepHeading") report(line, "headingLevel")
        else if (shape.kind === "headingSpace") report(line, "headingSpace")
        else if (shape.kind === "quote") report(line, "quoteOutOfPlace")
        else if (shape.kind === "blank") description.push("")
        else {
          if (descriptionLine === 0) descriptionLine = line
          description.push(unescape(text))
        }
        continue
      }
    }

    switch (shape.kind) {
      case "blank":
        break
      case "heading":
        if (shape.level === 1) {
          if (shape.text === "") report(line, "emptySectionTitle")
          pendingBreak = pageBreak(line, unescape(shape.text))
          current = null
        } else {
          current = startQuestion(line, shape.text, pendingBreak)
          pendingBreak = null
          questions.push(current)
        }
        break
      case "rule":
        pendingBreak = pageBreak(line)
        current = null
        break
      case "quote":
        if (!current) report(line, "noQuestion")
        else if (current.options.length > 0 || current.keys.length > 0) {
          report(line, "quoteOutOfPlace")
        } else current.labelLines.push(unescape(shape.text))
        break
      case "option":
        if (!current) report(line, "noQuestion")
        else {
          current.options.push({
            text: unescape(shape.text),
            boxed: shape.boxed,
            checked: shape.checked,
            line,
          })
        }
        break
      case "key":
        if (!current) report(line, "noQuestion")
        else current.keys.push({ key: shape.key, value: shape.value, line })
        break
      case "listMarker":
        report(line, "listMarker")
        break
      case "badBox":
        report(line, "badBox")
        break
      case "deepHeading":
        report(line, "headingLevel")
        break
      case "headingSpace":
        report(line, "headingSpace")
        break
      case "text":
        report(line, "unknownLine")
        break
    }
  }

  if (pendingBreak) report(pendingBreak.line, "pageBreakOutOfPlace")
  if (title === undefined && !titleMalformed) report(0, "noTitle")
  if (questions.length === 0) report(0, "noQuestions")

  // Blank lines inside the description are kept; those around it are not.
  const start = description.findIndex((line) => line !== "")
  const end = description.findLastIndex((line) => line !== "")
  return {
    settings,
    title,
    description:
      start === -1 ? undefined : description.slice(start, end + 1).join("\n"),
    descriptionLine,
    questions,
  }
}

function startQuestion(
  line: number,
  heading: string,
  pageBreak: PageBreak | null
): QuestionDraft {
  // A trailing ` *` marks the question required; `\*` is a literal star.
  const required = /(^|\s)\*$/.test(heading)
  const label = required ? heading.slice(0, -1).trimEnd() : heading
  return {
    line,
    label: unescape(label),
    labelLines: [],
    required,
    pageBreak,
    options: [],
    keys: [],
  }
}

function buildQuestion(
  draft: QuestionDraft,
  id: string,
  report: Report
): BuiltQuestion {
  if (draft.label === "") report(draft.line, "emptyLabel")

  const options = draft.options
  for (const option of options) {
    if (option.text === "") report(option.line, "emptyOption")
  }
  const mixed = options.find((option) => option.boxed !== options[0].boxed)
  if (mixed) report(mixed.line, "mixedList")

  const texts = options.map((option) => option.text)
  if (hasDuplicateOptions(texts)) {
    const seen = new Set<string>()
    for (const option of options) {
      if (option.text !== "" && seen.has(option.text)) {
        report(option.line, "duplicateOption", { value: option.text })
      }
      seen.add(option.text)
    }
  }

  const { keys, repeated: answers } = readKeys(
    draft.keys,
    QUESTION_RULES,
    report
  )
  const typeLine = keys.get("type")
  const written = typeLine ? typeFromName(typeLine.value) : undefined
  if (typeLine && written === undefined) {
    report(typeLine.line, "unknownType", { value: typeLine.value })
  }
  const inferred: Question["type"] =
    options.length === 0
      ? "short_text"
      : options[0].boxed
        ? "checkboxes"
        : "multiple_choice"
  const type = written ?? inferred

  const question: Question = {
    id,
    type,
    label: [draft.label, ...draft.labelLines].join("\n"),
    ...(options.length > 0 ? { options: texts } : {}),
    ...(draft.required ? { required: true } : {}),
    ...(draft.pageBreak ? { pageBreakBefore: true } : {}),
    ...(draft.pageBreak?.sectionTitle
      ? { sectionTitle: draft.pageBreak.sectionTitle }
      : {}),
  }

  // A type the file names wrongly says nothing about which list or keys
  // belong under it, so judging them would only add noise.
  if (typeLine && written === undefined) return { question, keys }

  if (!mixed) checkList(type, options, typeLine, report)

  const other = keys.get("other")
  if (other) {
    if (type !== "multiple_choice" && type !== "checkboxes") {
      report(other.line, "keyNotAllowed", { key: other.key })
    } else {
      const yes = readYesNo(other, report)
      if (yes) question.allowOther = true
    }
  }

  if (type === "rating") {
    question.rating = readRating(keys, report)
  } else {
    for (const key of RATING_KEYS) {
      const line = keys.get(key)
      if (line) report(line.line, "keyNotAllowed", { key })
    }
  }

  const entry = readQuiz(question, options, keys.get("points"), answers, report)
  return { question, keys, ...(entry ? { entry } : {}) }
}

type BuiltQuestion = {
  question: Question
  /** The question's single keys by name; `answer` lines are not among them. */
  keys: Map<string, KeyLine>
  /** Present when the question carries any quiz line. */
  entry?: AnswerKeyEntry
}

/**
 * The keys a question accepts, in the order the format guide lists them.
 * Anything else is `unknownKey`.
 */
export const QUESTION_KEYS: readonly string[] = [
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
]

/** Which keys a set of key lines takes, and which may be given repeatedly. */
type KeyRules = {
  known: ReadonlySet<string>
  repeatable: ReadonlySet<string>
  unknown: "unknownKey" | "unknownSetting"
}

const QUESTION_RULES: KeyRules = {
  known: new Set(QUESTION_KEYS),
  // Short text takes one `answer` line per accepted answer.
  repeatable: new Set(["answer"]),
  unknown: "unknownKey",
}

const SETTING_RULES: KeyRules = {
  known: new Set(SETTINGS_KEYS),
  repeatable: REPEATABLE_SETTINGS,
  unknown: "unknownSetting",
}

const RATING_KEYS = ["style", "min", "max", "min-label", "max-label"] as const

const TYPE_NAMES: Record<string, Question["type"]> = {
  "short text": "short_text",
  "long text": "long_text",
  "multiple choice": "multiple_choice",
  checkboxes: "checkboxes",
  dropdown: "dropdown",
  number: "number",
  email: "email",
  date: "date",
  file: "file_upload",
  "file upload": "file_upload",
  rating: "rating",
}

/** Spaces, hyphens and underscores are one separator; case does not count. */
function typeFromName(name: string): Question["type"] | undefined {
  const normal = name
    .toLowerCase()
    .split(/[\s_-]+/)
    .filter(Boolean)
    .join(" ")
  return Object.hasOwn(TYPE_NAMES, normal) ? TYPE_NAMES[normal] : undefined
}

/**
 * The known keys of a question or of the settings block by name, and the
 * repeatable ones (`answer`, `confirmation`) in order. A key given twice
 * (other than a repeatable one), or with nothing after its colon, is a
 * problem and the line is not read.
 */
function readKeys(
  lines: KeyLine[],
  rules: KeyRules,
  report: Report
): { keys: Map<string, KeyLine>; repeated: KeyLine[] } {
  const keys = new Map<string, KeyLine>()
  const repeated: KeyLine[] = []
  for (const line of lines) {
    if (!rules.known.has(line.key)) {
      report(line.line, rules.unknown, { key: line.key })
    } else if (!rules.repeatable.has(line.key) && keys.has(line.key)) {
      report(line.line, "duplicateKey", { key: line.key })
    } else if (line.value === "") {
      report(line.line, "emptyValue", { key: line.key })
    } else if (rules.repeatable.has(line.key)) {
      repeated.push(line)
    } else {
      keys.set(line.key, line)
    }
  }
  return { keys, repeated }
}

/**
 * The question's answer key entry from its quiz lines (`points`, `answer`,
 * and `[x]` under checkboxes), or undefined when it has none. An answer with
 * no `points` line is worth 1, as the builder makes it when an answer is
 * marked on a question worth nothing.
 */
function readQuiz(
  question: Question,
  options: OptionLine[],
  pointsLine: KeyLine | undefined,
  answers: KeyLine[],
  report: Report
): AnswerKeyEntry | undefined {
  let points: number | undefined
  if (pointsLine) {
    const value = /^\d+$/.test(pointsLine.value)
      ? Number(pointsLine.value)
      : NaN
    if (value <= MAX_QUIZ_POINTS) points = value
    else report(pointsLine.line, "badPoints", { value: pointsLine.value })
  }

  const answer: Omit<AnswerKeyEntry, "points"> = {}
  const [first, second] = answers
  const type = question.type
  if (type === "checkboxes") {
    // There is no preselected option in krypta, so a checked box under
    // checkboxes can only be a quiz mark.
    const correct = options.filter((o) => o.checked).map((o) => o.text)
    if (correct.length > 0) answer.correct = correct
    if (first) report(first.line, "useBoxes")
  } else if (type === "short_text") {
    if (first) answer.accepted = answers.map((line) => line.value)
  } else if (type === "multiple_choice" || type === "dropdown") {
    if (second) report(second.line, "oneAnswerOnly")
    else if (first && !question.options?.includes(first.value)) {
      report(first.line, "badAnswer", { value: first.value })
    } else if (first) answer.correct = [first.value]
  } else if (type === "number") {
    if (second) report(second.line, "oneAnswerOnly")
    else if (first && !isExactNumber(first.value)) {
      report(first.line, "badNumber", { value: first.value })
    } else if (first) answer.value = Number(first.value)
  } else if (first) {
    report(first.line, "keyNotAllowed", { key: first.key })
  }

  const answered = Object.keys(answer).length > 0
  if (!pointsLine && !answered) return undefined
  return { points: points ?? 1, ...answer }
}

/** The most significant digits a number answer may have. */
const MAX_SIGNIFICANT_DIGITS = 15

/**
 * Whether a number answer is plain digits that a JavaScript number holds
 * exactly as written. Fifteen significant digits always survive the round
 * trip; more would be rounded, and enough of them become Infinity, which the
 * sealed answer key stores as null and then refuses whole on load.
 */
function isExactNumber(value: string): boolean {
  if (!/^-?\d+(\.\d+)?$/.test(value)) return false
  const significant = value.replace(/[-.]/g, "").replace(/^0+/, "")
  return (
    significant.length <= MAX_SIGNIFICANT_DIGITS &&
    Number.isFinite(Number(value))
  )
}

/** Whether the options written under a question fit its type. */
function checkList(
  type: Question["type"],
  options: OptionLine[],
  typeLine: KeyLine | undefined,
  report: Report
) {
  const first = options[0]
  if (type === "multiple_choice" || type === "dropdown") {
    if (first?.boxed) report(first.line, "boxesNotAllowed")
  } else if (type === "checkboxes") {
    if (first && !first.boxed) report(first.line, "boxesNeeded")
  } else if (first) {
    report(first.line, "optionsNotAllowed")
    return
  } else {
    return
  }
  // Only an explicit type can be a choice with no list: an inferred one
  // came from the list.
  if (!first && typeLine) report(typeLine.line, "noOptions")
}

function readRating(
  keys: Map<string, KeyLine>,
  report: Report
): RatingSettings {
  const style = keys.get("style")
  const styleName = style?.value.toLowerCase() ?? "stars"
  if (style && styleName !== "stars" && styleName !== "scale") {
    report(style.line, "badRatingStyle", { value: style.value })
  }
  const scale = styleName === "scale"
  const rating: RatingSettings = { ...(scale ? DEFAULT_SCALE : DEFAULT_RATING) }

  const min = keys.get("min")
  if (min && !scale) {
    report(min.line, "keyNotAllowed", { key: min.key })
  } else if (min) {
    if (min.value === "0" || min.value === "1") {
      rating.min = min.value === "0" ? 0 : 1
    } else {
      report(min.line, "badRatingMin", { value: min.value })
    }
  }

  const max = keys.get("max")
  if (max) {
    const allowed = scale ? SCALE_ENDS : STAR_COUNTS
    const value = /^\d+$/.test(max.value) ? Number(max.value) : NaN
    if (allowed.includes(value)) {
      rating.max = value
    } else {
      report(max.line, "badRatingMax", { value: max.value })
    }
  }

  for (const [key, field] of [
    ["min-label", "minLabel"],
    ["max-label", "maxLabel"],
  ] as const) {
    const line = keys.get(key)
    if (line && !scale) report(line.line, "keyNotAllowed", { key })
    else if (line) rating[field] = line.value
  }
  return rating
}

const SHOW_IF_OPERATORS: [string, QuestionCondition["operator"]][] = [
  ["is not", "is_not"],
  ["at most", "at_most"],
  ["at least", "at_least"],
  ["is", "is"],
]

type ShowIfReading = {
  operator: QuestionCondition["operator"]
  value: string
}

/**
 * Turns each question's `id` and `show-if` lines into conditions on the new
 * ids. Runs once every question exists, so a show-if naming a question below
 * it is told apart from one naming nothing.
 */
function resolveConditions(built: BuiltQuestion[], report: Report) {
  const byId = new Map<string, number>()
  built.forEach(({ keys }, index) => {
    const id = keys.get("id")
    if (!id) return
    const name = id.value.toLowerCase()
    if (!/^[a-z0-9-]+$/.test(name)) {
      report(id.line, "badId", { value: id.value })
    } else if (byId.has(name)) {
      report(id.line, "duplicateId", { value: id.value })
    } else {
      byId.set(name, index)
    }
  })

  built.forEach(({ question, keys }, index) => {
    const line = keys.get("show-if")
    if (!line) return
    const parsed = parseShowIf(line.value)
    if (!parsed) {
      report(line.line, "badShowIf")
      return
    }
    const sourceIndex = byId.get(parsed.id.toLowerCase())
    if (sourceIndex === undefined) {
      report(line.line, "unknownId", { value: parsed.id })
      return
    }
    if (sourceIndex >= index) {
      report(line.line, "laterId", { value: parsed.id })
      return
    }
    const source = built[sourceIndex].question
    const values = conditionValues(source)
    if (values === null) {
      report(line.line, "badConditionSource", { value: parsed.id })
      return
    }

    // "is Not sure" reads as is "Not sure" and as is not "sure". The source's
    // answers decide which was meant; when both fit, nothing guesses.
    const allowed = (reading: ShowIfReading) =>
      !isRangeOperator(reading.operator) || source.type === "rating"
    const fits = parsed.readings.filter(
      (reading) => allowed(reading) && values.includes(reading.value)
    )
    if (fits.length === 1) {
      question.condition = { questionId: source.id, ...fits[0] }
    } else if (fits.length > 1) {
      report(line.line, "ambiguousShowIf")
    } else if (!parsed.readings.some(allowed)) {
      report(line.line, "rangeNeedsRating")
    } else {
      // The reading with the shortest operator keeps the most of what was
      // written, so the message quotes the value as the creator typed it.
      const longest = parsed.readings.reduce((a, b) =>
        b.value.length > a.value.length ? b : a
      )
      report(line.line, "badConditionValue", { value: longest.value })
    }
  })
}

/**
 * `<id> <operator> <value>`, with every operator that can be read after the
 * id; null when none can. The value decides between them, against the source.
 */
function parseShowIf(
  text: string
): { id: string; readings: ShowIfReading[] } | null {
  const first = /^(\S+)\s+(.*)$/.exec(text)
  if (!first) return null
  const [, id, rest] = first
  const readings: ShowIfReading[] = []
  for (const [words, operator] of SHOW_IF_OPERATORS) {
    const pattern = new RegExp(`^${words.replace(" ", "\\s+")}\\s+(.+)$`, "i")
    const match = pattern.exec(rest)
    if (match) readings.push({ operator, value: match[1] })
  }
  return readings.length > 0 ? { id, readings } : null
}
