import { describe, expect, it } from "vitest"
import { SELF_HOSTING } from "./index"
import type { DocsBlock, DocsDoc } from "./types"

/*
 * The two languages of a docs page must give the same instructions. These
 * cannot prove the Arabic reads well (a person checks that), but they catch a
 * dropped step, a list that lost an entry, a command or setting name that one
 * language changed, or a link only one of them carries. Commands are compared
 * whole: a typo in one language's command is the failure that matters most.
 */
const codes = (text: string) =>
  [...text.matchAll(/`([^`]+)`/g)].map((m) => m[1]).sort()
const links = (text: string) =>
  [...text.matchAll(/\]\(([^)]+)\)/g)].map((m) => m[1]).sort()

function texts(block: DocsBlock): string[] {
  switch (block.kind) {
    case "text":
    case "note":
      return [block.text]
    case "list":
      return block.items
    case "steps":
      return block.items.map((item) => item.text)
    case "code":
      return []
    case "table":
      return [...block.head, ...block.rows.flat()]
  }
}

function shape(block: DocsBlock): unknown {
  switch (block.kind) {
    case "list":
      return ["list", block.items.length]
    case "steps":
      return ["steps", block.items.map((item) => item.code ?? null)]
    case "code":
      return ["code", block.code]
    case "table":
      return ["table", block.head.length, block.rows.map((r) => r.length)]
    default:
      return [block.kind]
  }
}

function everyText(doc: DocsDoc): string[] {
  return [
    doc.title,
    doc.description,
    doc.lead,
    ...doc.sections.flatMap((s) => [s.title, ...s.blocks.flatMap(texts)]),
  ]
}

describe.each(Object.entries(SELF_HOSTING))("self-hosting %s", (_, doc) => {
  it("has the same sections and blocks in both languages", () => {
    expect(doc.ar.sections.map((s) => s.blocks.map(shape))).toEqual(
      doc.en.sections.map((s) => s.blocks.map(shape))
    )
  })

  it("names the same commands, settings and links in both languages", () => {
    const pairs = (d: DocsDoc) => [
      d.lead,
      ...d.sections.flatMap((s) => s.blocks.flatMap(texts)),
    ]
    const en = pairs(doc.en)
    const ar = pairs(doc.ar)
    expect(ar.length).toBe(en.length)
    en.forEach((text, i) => {
      expect(codes(ar[i]), `code in "${text.slice(0, 50)}"`).toEqual(
        codes(text)
      )
      expect(links(ar[i]), `links in "${text.slice(0, 50)}"`).toEqual(
        links(text)
      )
    })
  })

  it("has no empty text and no dashes the house style forbids", () => {
    for (const text of [...everyText(doc.en), ...everyText(doc.ar)]) {
      expect(text.trim().length).toBeGreaterThan(0)
      // Built from code points, so the source itself carries no dash.
      expect(text).not.toMatch(
        new RegExp(`[${String.fromCodePoint(0x2013, 0x2014)}]`)
      )
    }
  })
})
