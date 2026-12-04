import format from "../../../packages/forms-core/form-format.json"
import { SETTINGS_KEYS } from "./form-markdown-settings"

/**
 * The markdown format's vocabulary and limits, read from the format file the
 * Rust reader shares. Kept apart from `form-markdown.ts`, which calls the
 * reader in the crypto package's forms module, so a page that only describes
 * the format (the guide, a server component) imports no crypto code at all.
 */

export { SETTINGS_KEYS }

/** The largest file the import accepts, checked before it is read. */
export const FORM_MARKDOWN_MAX_BYTES: number = format.formMarkdownMaxBytes

/** Every code the reader can emit; each is a key under `formImport.problems`. */
export const IMPORT_PROBLEM_CODES: readonly string[] = format.importProblemCodes

/**
 * The keys a question accepts, in the order the format guide lists them.
 * Anything else is `unknownKey`.
 */
export const QUESTION_KEYS: readonly string[] = format.questionKeys
