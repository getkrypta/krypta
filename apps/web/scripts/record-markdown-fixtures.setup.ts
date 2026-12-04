// Vitest setup for scripts/record-markdown-fixtures.ts. It wraps the real
// parser (the core's, called through lib/form-markdown.ts) and the close-date
// conversions so that every parseFormMarkdown call made by
// form-markdown.test.ts is recorded, without editing either file.
import { readFileSync, writeFileSync } from "node:fs"
import { afterAll, vi } from "vitest"
import type { FontCatalogEntry } from "../lib/fonts"

type Close = {
  local: string
  iso: string | null
  roundTrip: string | null | undefined
}
type Recorded = {
  source: string
  fonts: readonly FontCatalogEntry[] | null
  ids: string[]
  closes: { local: string; utc: string | null }[]
  result: unknown
}

const recorded: Recorded[] = []
let active: Close[] | null = null

vi.mock("../lib/form-close-date", async (importActual) => {
  const actual = await importActual<typeof import("../lib/form-close-date")>()
  return {
    ...actual,
    localDateTimeToUtcIso: (local: string) => {
      const iso = actual.localDateTimeToUtcIso(local)
      active?.push({ local, iso, roundTrip: undefined })
      return iso
    },
    utcIsoToLocalDateTime: (iso: string) => {
      const back = actual.utcIsoToLocalDateTime(iso)
      const open = active?.findLast(
        (c) => c.iso === iso && c.roundTrip === undefined
      )
      if (open) open.roundTrip = back
      return back
    },
  }
})

vi.mock("../lib/form-markdown", async (importActual) => {
  const actual = await importActual<typeof import("../lib/form-markdown")>()
  return {
    ...actual,
    parseFormMarkdown: (
      source: string,
      context: Parameters<typeof actual.parseFormMarkdown>[1]
    ) => {
      const ids: string[] = []
      const newId = context.newId
      const outer = active
      active = []
      try {
        const result = actual.parseFormMarkdown(source, {
          ...context,
          newId: newId
            ? () => {
                const id = newId()
                ids.push(id)
                return id
              }
            : undefined,
        })
        recorded.push({
          source,
          fonts: context.fonts ?? null,
          ids,
          closes: active.map((c) => ({
            local: c.local,
            // Accepted only when the round trip returns the same local string,
            // exactly as readCloses decides.
            utc: c.iso !== null && c.roundTrip === c.local ? c.iso : null,
          })),
          result,
        })
        return result
      } finally {
        active = outer
      }
    },
  }
})

// The CATALOGUE constant in form-markdown.test.ts, which the example case is
// recorded with. The run fails if the suite stops using exactly this catalogue.
const CATALOGUE: FontCatalogEntry[] = [
  {
    id: "fraunces",
    family: "Fraunces",
    category: "serif",
    variants: ["regular", "italic", "700"],
  },
  {
    id: "schibsted-grotesk",
    family: "Schibsted Grotesk",
    category: "sans-serif",
    variants: ["regular", "700"],
  },
  {
    id: "inter",
    family: "Inter",
    category: "sans-serif",
    variants: ["regular", "700"],
  },
]

afterAll(async () => {
  const { parseFormMarkdown } = await import("../lib/form-markdown")
  if (
    !recorded.some((c) => JSON.stringify(c.fonts) === JSON.stringify(CATALOGUE))
  )
    throw new Error(
      "the suite's font catalogue no longer matches CATALOGUE here"
    )
  let next = 0
  parseFormMarkdown(readFileSync("public/form-example.md", "utf8"), {
    fonts: CATALOGUE,
    newId: () => `q${++next}`,
  })
  writeFileSync(process.env.MARKDOWN_FIXTURES_RAW!, JSON.stringify(recorded))
})
