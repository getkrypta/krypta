import type { AppLanguage } from "@/lib/app-locale"

/*
 * Docs pages as data, one document per language, rendered by
 * components/docs/docs-document.tsx. Inline marks are `code`, **bold** and
 * [text](url); nothing else is interpreted, so a document cannot inject
 * markup. Commands, file names and setting names are code and stay English in
 * both languages; docs-content.test.ts holds the two languages to the same
 * commands, the same structure and the same links.
 */
export type DocsBlock =
  | { kind: "text"; text: string }
  /** A quiet callout for a consequence worth stopping on. */
  | { kind: "note"; text: string }
  | { kind: "list"; items: string[] }
  /** Numbered steps, each with an optional command under it. */
  | { kind: "steps"; items: { text: string; code?: string }[] }
  | { kind: "code"; code: string }
  | { kind: "table"; head: string[]; rows: string[][] }

export interface DocsSection {
  title: string
  blocks: DocsBlock[]
}

export interface DocsDoc {
  title: string
  description: string
  lead: string
  sections: DocsSection[]
}

export type LocalizedDocsDoc = Record<AppLanguage, DocsDoc>
