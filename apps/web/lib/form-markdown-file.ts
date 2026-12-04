import { ensureFormsReady } from "@krypta/crypto/forms"
import type { FontCatalogEntry } from "./fonts"
import { loadFontCatalog } from "./font-catalog-client"
import {
  FORM_MARKDOWN_MAX_BYTES,
  parseFormMarkdown,
  type FormMarkdownResult,
} from "./form-markdown"

/**
 * Reads a file the creator picked and turns it into a form, entirely in the
 * browser: a size check, the file's text, the font catalogue (a static file
 * the page already uses) and the parse, which runs in the crypto package's
 * forms module and so waits for it to be ready. Nothing about the file is
 * sent or logged. A file over the limit is refused before it is read or the
 * catalogue is fetched. A catalogue that fails to load is not fatal: the
 * reader is told, and only a file with font or style lines is refused.
 */
export async function readFormMarkdownFile(
  file: Blob,
  loadFonts: () => Promise<readonly FontCatalogEntry[]> = loadFontCatalog
): Promise<FormMarkdownResult> {
  if (file.size > FORM_MARKDOWN_MAX_BYTES) {
    return { ok: false, problems: [{ line: 0, code: "tooLarge" }] }
  }
  const source = await file.text()
  let fonts: readonly FontCatalogEntry[] | null
  try {
    fonts = await loadFonts()
  } catch {
    fonts = null
  }
  await ensureFormsReady()
  return parseFormMarkdown(source, { fonts })
}
