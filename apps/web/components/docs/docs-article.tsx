import type { ReactNode } from "react"

/* The type scale every docs page shares: a page title and a section heading. */
export const DOCS_TITLE =
  "font-heading text-[clamp(2rem,4.5vw,3rem)] leading-[1.05] font-semibold tracking-[-0.02em]"
export const DOCS_HEADING =
  "font-heading text-2xl font-semibold tracking-[-0.02em]"

export const DOCS_CODE =
  "overflow-x-auto rounded-lg border border-border bg-muted/40 p-4 font-mono text-sm leading-relaxed"

/*
 * The command that installs the command-line client, per platform. The
 * commands are the root README's; change it first, then these. This module
 * holds them because both the CLI guide (a server page) and the install panel
 * (a client component) show them, and it is safe to import from either.
 */
export const CLI_INSTALL = {
  unix: "curl -fsSL https://getkrypta.com/install | bash",
  windows: 'powershell -c "irm https://getkrypta.com/install.ps1 | iex"',
} as const

/*
 * One docs page inside the docs layout: its title, an optional lead, and the
 * page. The layout owns the sidebar and the top bar, so this carries only the
 * measure and the type scale every guide shares.
 */
export function DocsArticle({
  title,
  lead,
  children,
}: {
  title: string
  lead?: string
  children: ReactNode
}) {
  return (
    <article className="mx-auto w-full max-w-3xl px-6 py-12 sm:px-10 sm:py-16">
      <h1 className={DOCS_TITLE}>{title}</h1>
      {lead && (
        <p className="mt-5 text-lg leading-relaxed text-muted-foreground">
          {lead}
        </p>
      )}
      {children}
    </article>
  )
}

/* A command or file, English and left to right in both languages. */
export function DocsCode({ children }: { children: ReactNode }) {
  return (
    <pre dir="ltr" className={`mt-4 ${DOCS_CODE}`}>
      {children}
    </pre>
  )
}
