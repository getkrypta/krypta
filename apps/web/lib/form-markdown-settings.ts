import type { FormSettings, FormTheme } from "@krypta/crypto"
import type { FontCatalogEntry } from "./fonts"
import { localDateTimeToUtcIso, utcIsoToLocalDateTime } from "./form-close-date"
import { FORM_LANGUAGES } from "./form-language"
import type { KeyLine, Report } from "./form-markdown"
import { DEFAULT_FORM_SETTINGS, isValidMaxResponses } from "./form-settings"
import {
  DEFAULT_FORM_THEME,
  FORM_THEME_PRESETS,
  FORM_TYPOGRAPHY_SIZES,
  isHexColor,
} from "./form-theme"

/**
 * The settings block of a markdown form: the `key: value` lines between the
 * opening `---` and the next one, turned into the form-wide state the New
 * form page holds. Pure, like the rest of the reader, and as strict: a value
 * that is not exactly one the builder offers is a problem, never a guess.
 *
 * Every key is optional, and a key left out gives what a blank new form has.
 */

/** Every key the block accepts, in the order the format guide lists them. */
export const SETTINGS_KEYS: readonly string[] = [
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
]

/** `confirmation` may be repeated: each line is a further line of it. */
export const REPEATABLE_SETTINGS: ReadonlySet<string> = new Set([
  "confirmation",
])

export type SettingsReading = {
  theme: FormTheme
  settings: FormSettings
  allowResponseEditing: boolean
  acceptingResponses: boolean
  closesAt: string | null
  maxResponses: number | null
  notifyOnResponse: boolean
  /** Undefined when the file has no `quiz` line: the questions decide. */
  quiz: boolean | undefined
}

type Role = keyof typeof FORM_TYPOGRAPHY_SIZES

const ROLES: readonly Role[] = ["header", "question", "text"]

const CLOSES = /^(\d{4}-\d{2}-\d{2})(?: (\d{2}:\d{2}))?$/

/**
 * Reads the settings block from its single keys by name and its
 * `confirmation` lines in order. Unknown, repeated and empty keys were
 * already reported when the lines were collected.
 */
export function readSettings(
  keys: Map<string, KeyLine>,
  confirmation: KeyLine[],
  fonts: readonly FontCatalogEntry[] | null,
  report: Report
): SettingsReading {
  // A fresh theme, typography included, so nothing here writes through to
  // the default every blank form starts from.
  const theme: FormTheme = {
    ...DEFAULT_FORM_THEME,
    typography: {
      header: { ...DEFAULT_FORM_THEME.typography.header },
      question: { ...DEFAULT_FORM_THEME.typography.question },
      text: { ...DEFAULT_FORM_THEME.typography.text },
    },
  }

  const language = keys.get("language")
  if (language) {
    const value = language.value.toLowerCase()
    const known = FORM_LANGUAGES.find((code) => code === value)
    if (!known) {
      report(language.line, "badLanguage", { value: language.value })
    } else if (known !== "en") {
      // English is the absence of a language, as the theme normaliser keeps it.
      theme.language = known
    }
  }

  const layout = keys.get("layout")
  if (layout) {
    const value = layout.value.toLowerCase()
    if (value === "classic" || value === "focus") theme.layout = value
    else report(layout.line, "badLayout", { value: layout.value })
  }

  const darkMode = keys.get("dark-mode")
  if (darkMode) theme.allowDarkMode = readYesNo(darkMode, report)

  // The preset first, then any colour of its own on top of it.
  const preset = keys.get("theme")
  if (preset) {
    const name = preset.value.toLowerCase()
    if (Object.hasOwn(FORM_THEME_PRESETS, name)) {
      const chosen = name as keyof typeof FORM_THEME_PRESETS
      theme.preset = chosen
      theme.accentColor = FORM_THEME_PRESETS[chosen].accentColor
      theme.backgroundColor = FORM_THEME_PRESETS[chosen].backgroundColor
    } else {
      report(preset.line, "badTheme", { value: preset.value })
    }
  }
  for (const [key, field] of [
    ["accent", "accentColor"],
    ["background", "backgroundColor"],
  ] as const) {
    const colour = keys.get(key)
    if (!colour) continue
    if (isHexColor(colour.value)) {
      // Lower case, as the theme normaliser stores every colour.
      theme[field] = colour.value.toLowerCase()
      theme.preset = "custom"
    } else {
      report(colour.line, "badColour", { value: colour.value })
    }
  }

  readTypography(theme, keys, fonts, report)

  const settings: FormSettings = { ...DEFAULT_FORM_SETTINGS }
  const oneResponse = keys.get("one-response")
  if (oneResponse) {
    settings.allowMultipleResponses = !readYesNo(oneResponse, report)
  }
  if (confirmation.length > 0) {
    settings.confirmationMessage = confirmation
      .map((line) => line.value)
      .join("\n")
  }

  const switches = {
    allowResponseEditing: false,
    acceptingResponses: true,
    notifyOnResponse: true,
  }
  for (const [key, field] of [
    ["edit-responses", "allowResponseEditing"],
    ["accepting", "acceptingResponses"],
    ["notify", "notifyOnResponse"],
  ] as const) {
    const line = keys.get(key)
    if (line) switches[field] = readYesNo(line, report)
  }

  const quizLine = keys.get("quiz")

  return {
    theme,
    settings,
    ...switches,
    closesAt: readCloses(keys.get("closes"), report),
    maxResponses: readMaxResponses(keys.get("max-responses"), report),
    quiz: quizLine ? readYesNo(quizLine, report) : undefined,
  }
}

/** `yes` or `no`, in any case; anything else is a problem. */
export function readYesNo(line: KeyLine, report: Report): boolean {
  const value = line.value.toLowerCase()
  if (value === "yes") return true
  if (value !== "no") {
    report(line.line, "badYesNo", { key: line.key, value: line.value })
  }
  return false
}

/**
 * The three font roles. A family is matched against the catalogue ignoring
 * case and kept as the catalogue spells it; a style is checked against the
 * family named for that role, or the role's default family when none is.
 */
function readTypography(
  theme: FormTheme,
  keys: Map<string, KeyLine>,
  fonts: readonly FontCatalogEntry[] | null,
  report: Report
) {
  const needCatalogue: number[] = []

  for (const role of ROLES) {
    const typography = theme.typography[role]
    const fontLine = keys.get(`${role}-font`)
    const sizeLine = keys.get(`${role}-size`)
    const styleLine = keys.get(`${role}-style`)

    if (sizeLine) {
      const sizes: readonly number[] = FORM_TYPOGRAPHY_SIZES[role]
      const size = Number(sizeLine.value)
      if (/^\d+$/.test(sizeLine.value) && sizes.includes(size)) {
        typography.size = size
      } else {
        report(sizeLine.line, "badFontSize", { value: sizeLine.value })
      }
    }

    if (fonts === null) {
      if (fontLine) needCatalogue.push(fontLine.line)
      if (styleLine) needCatalogue.push(styleLine.line)
      continue
    }

    let family: FontCatalogEntry | undefined
    if (fontLine) {
      const name = fontLine.value.toLowerCase()
      family = fonts.find((entry) => entry.family.toLowerCase() === name)
      if (family) typography.font = family.family
      else report(fontLine.line, "unknownFont", { value: fontLine.value })
    } else {
      family = fonts.find((entry) => entry.family === typography.font)
    }

    // A family the file names wrongly says nothing about which styles fit.
    if (styleLine && !(fontLine && !family)) {
      const variant = styleLine.value.toLowerCase()
      if (family?.variants.includes(variant)) {
        typography.variant = variant
      } else {
        report(styleLine.line, "badFontStyle", {
          value: styleLine.value,
          font: typography.font,
        })
      }
    }
  }

  // One problem for the file rather than one per line: the fix is the same.
  if (needCatalogue.length > 0) {
    report(Math.min(...needCatalogue), "fontsUnavailable")
  }
}

/**
 * `YYYY-MM-DD HH:MM` in the creator's local time, or `YYYY-MM-DD` for 23:59
 * that day. A date the calendar does not have (30 February) or a time the
 * clock skips is refused rather than rolled over to another moment.
 */
function readCloses(line: KeyLine | undefined, report: Report): string | null {
  if (!line) return null
  const match = CLOSES.exec(line.value)
  const local = match ? `${match[1]}T${match[2] ?? "23:59"}` : null
  const iso = local ? localDateTimeToUtcIso(local) : null
  if (!local || !iso || utcIsoToLocalDateTime(iso) !== local) {
    report(line.line, "badDate", { value: line.value })
    return null
  }
  return iso
}

function readMaxResponses(
  line: KeyLine | undefined,
  report: Report
): number | null {
  if (!line) return null
  const value = Number(line.value)
  if (/^\d+$/.test(line.value) && isValidMaxResponses(value)) return value
  report(line.line, "badMaxResponses", { value: line.value })
  return null
}
