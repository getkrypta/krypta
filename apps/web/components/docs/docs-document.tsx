import Link from "next/link"
import { HugeiconsIcon } from "@hugeicons/react"
import { InformationCircleIcon } from "@hugeicons/core-free-icons"
import type { ReactNode } from "react"
import {
  DOCS_HEADING,
  DOCS_TITLE,
  DocsCode,
} from "@/components/docs/docs-article"
import { DocsToc } from "@/components/docs/docs-toc"
import type { DocsBlock, DocsDoc } from "@/lib/docs-content/types"

/*
 * A docs page from its document (lib/docs-content): the title and lead, each
 * section with an anchor, and an "On this page" list beside the text on a
 * wide screen. Commands and code are left to right in both languages.
 */

const INLINE = /(`[^`]+`|\*\*[^*]+\*\*|\[[^\]]+\]\([^)]+\))/g

/* The three inline marks, and nothing else, so a document cannot inject
   markup. Bold may hold code. */
function inline(text: string): ReactNode[] {
  return text.split(INLINE).map((part, i) => {
    if (part.startsWith("`") && part.endsWith("`") && part.length > 2) {
      return (
        <code
          key={i}
          dir="ltr"
          className="rounded-md bg-muted px-1.5 py-0.5 font-mono text-[0.85em] [overflow-wrap:anywhere] text-foreground"
        >
          {part.slice(1, -1)}
        </code>
      )
    }
    if (part.startsWith("**") && part.endsWith("**") && part.length > 4) {
      return (
        <strong key={i} className="font-semibold text-foreground">
          {inline(part.slice(2, -2))}
        </strong>
      )
    }
    const link = /^\[([^\]]+)\]\(([^)]+)\)$/.exec(part)
    if (link) {
      const [, label, href] = link
      const className =
        "font-medium text-foreground underline decoration-foreground/30 underline-offset-4 transition-[text-decoration-color] duration-150 hover:decoration-foreground"
      return href.startsWith("/") ? (
        <Link key={i} href={href} className={className}>
          {label}
        </Link>
      ) : (
        <a
          key={i}
          href={href}
          target="_blank"
          rel="noopener noreferrer"
          className={className}
        >
          {label}
        </a>
      )
    }
    return part
  })
}

/* The anchor of a section, shared by its heading and the "On this page" list. */
function sectionId(index: number): string {
  return `section-${index + 1}`
}

function Block({ block }: { block: DocsBlock }) {
  switch (block.kind) {
    case "text":
      return (
        <p className="mt-4 leading-relaxed text-muted-foreground">
          {inline(block.text)}
        </p>
      )
    case "note":
      // A tinted panel with an icon, evenly bordered: never a coloured
      // stripe down one edge of a rounded box.
      return (
        <div className="mt-5 flex gap-3 rounded-xl border border-sidebar-primary/25 bg-sidebar-primary/[0.07] px-4 py-3.5">
          <HugeiconsIcon
            icon={InformationCircleIcon}
            size={18}
            strokeWidth={2}
            aria-hidden="true"
            className="mt-[0.2em] shrink-0 text-sidebar-primary"
          />
          <p className="text-[15px] leading-relaxed text-muted-foreground">
            {inline(block.text)}
          </p>
        </div>
      )
    case "list":
      return (
        <ul className="mt-4 flex flex-col gap-3">
          {block.items.map((item, i) => (
            <li
              key={i}
              className="relative ps-5 leading-relaxed text-muted-foreground before:absolute before:start-0 before:top-[0.7em] before:size-1.5 before:rounded-full before:bg-foreground/30"
            >
              {inline(item)}
            </li>
          ))}
        </ul>
      )
    case "steps":
      return (
        <ol className="mt-6 flex flex-col">
          {block.items.map((item, i) => (
            <li
              key={i}
              className="relative grid grid-cols-[2rem_minmax(0,1fr)] gap-x-4 pb-8 last:pb-0"
            >
              {/* The rail joining the steps stops at the last one. */}
              {i < block.items.length - 1 && (
                <span
                  aria-hidden="true"
                  className="absolute start-4 top-9 bottom-1 w-px -translate-x-1/2 bg-border rtl:translate-x-1/2"
                />
              )}
              <span
                aria-hidden="true"
                className="flex size-8 items-center justify-center rounded-full border border-border font-mono text-sm text-muted-foreground"
              >
                {i + 1}
              </span>
              <div className="pt-1">
                <p className="leading-relaxed text-muted-foreground">
                  {inline(item.text)}
                </p>
                {item.code && <DocsCode>{item.code}</DocsCode>}
              </div>
            </li>
          ))}
        </ol>
      )
    case "code":
      return <DocsCode>{block.code}</DocsCode>
    case "table":
      return (
        <>
          {/* On a phone each row stacks: the setting, then what it means. */}
          <dl className="mt-5 flex flex-col divide-y divide-border rounded-lg border border-border sm:hidden">
            {block.rows.map((row, r) => (
              <div key={r} className="px-4 py-3.5">
                <dt className="text-foreground">{inline(row[0])}</dt>
                {row.slice(1).map((cell, c) => (
                  <dd
                    key={c}
                    className="mt-1.5 text-sm leading-relaxed text-muted-foreground"
                  >
                    {block.head.length > 2 && c === 0 ? (
                      <span className="font-mono text-foreground">
                        {block.head[1]}: {inline(cell)}
                      </span>
                    ) : (
                      inline(cell)
                    )}
                  </dd>
                ))}
              </div>
            ))}
          </dl>
          <div className="mt-5 hidden overflow-x-auto rounded-lg border border-border sm:block">
            <table className="w-full min-w-[34rem] border-collapse text-start text-sm">
              <thead className="bg-muted/50">
                <tr>
                  {block.head.map((cell, i) => (
                    <th
                      key={i}
                      className="px-4 py-2.5 text-start font-medium text-foreground"
                    >
                      {cell}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {block.rows.map((row, r) => (
                  <tr key={r} className="border-t border-border align-top">
                    {row.map((cell, c) => (
                      <td
                        key={c}
                        className={`px-4 py-3 leading-relaxed ${c === 0 ? "text-foreground" : "text-muted-foreground"}`}
                      >
                        {inline(cell)}
                      </td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </>
      )
  }
}

export function DocsDocument({
  doc,
  onThisPage,
}: {
  doc: DocsDoc
  /** "On this page", in the page's language. */
  onThisPage: string
}) {
  return (
    <div className="mx-auto flex w-full max-w-6xl gap-12 px-6 py-12 sm:px-10 sm:py-16">
      <article className="max-w-3xl min-w-0 flex-1">
        <h1 className={DOCS_TITLE}>{doc.title}</h1>
        <p className="mt-5 text-lg leading-relaxed text-muted-foreground">
          {inline(doc.lead)}
        </p>
        {doc.sections.map((section, i) => (
          <section
            key={section.title}
            id={sectionId(i)}
            className="mt-14 scroll-mt-20"
          >
            <h2 className={DOCS_HEADING}>{section.title}</h2>
            {section.blocks.map((block, b) => (
              <Block key={b} block={block} />
            ))}
          </section>
        ))}
      </article>
      <DocsToc
        label={onThisPage}
        sections={doc.sections.map((section, i) => ({
          id: sectionId(i),
          title: section.title,
        }))}
      />
    </div>
  )
}
