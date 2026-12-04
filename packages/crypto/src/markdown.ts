import { requireForms } from "./forms-runtime";

/** One family in the font catalogue a markdown form's settings are checked against. */
export interface MarkdownFontEntry {
  id: string;
  family: string;
  category: string;
  variants: readonly string[];
}

export interface MarkdownParseContext {
  /** null: the catalogue could not be loaded. */
  fonts: readonly MarkdownFontEntry[] | null;
  /** A fresh question id, asked for once per question in file order. */
  newId: () => string;
  /**
   * A local `YYYY-MM-DDTHH:MM` in the creator's time zone as a UTC ISO
   * string, or null when that local moment does not exist on their clock.
   */
  localToUtc: (local: string) => string | null;
}

/**
 * Reads a form written in krypta's markdown structure, in the core. Returns
 * `{ ok: true, form }` or `{ ok: false, problems }`, as parsed JSON; the web
 * app owns the types. Nothing about the file leaves this call.
 */
export function parseFormMarkdown(source: string, context: MarkdownParseContext): unknown {
  const fonts = context.fonts === null ? undefined : JSON.stringify(context.fonts);
  return JSON.parse(
    requireForms().parseFormMarkdown(source, fonts, context.newId, context.localToUtc),
  );
}

/** The markdown format's shared vocabulary and limits, as the core holds them. */
export function formFormatJson(): string {
  return requireForms().formFormatJson();
}
