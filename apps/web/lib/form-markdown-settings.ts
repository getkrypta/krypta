import format from "../../../packages/forms-core/form-format.json"

/**
 * The keys of a markdown form's settings block: the `key: value` lines
 * between the opening `---` and the next one. The block is read by the Rust
 * core (`packages/forms-core/src/markdown/settings.rs`), through `parseFormMarkdown`
 * in `form-markdown.ts`; these lists stay here for the format guide and its
 * tests.
 */

/** Every key the block accepts, in the order the format guide lists them. */
export const SETTINGS_KEYS: readonly string[] = format.settingsKeys

/** `confirmation` may be repeated: each line is a further line of it. */
export const REPEATABLE_SETTINGS: ReadonlySet<string> = new Set(
  format.repeatableSettings
)
