import { describe, expect, test } from "vitest"
import { formIdFromLink, withoutFragment } from "./form-takedown"

const ID = "3f2b8c1e-9d4a-4e6f-8a7b-1c2d3e4f5a6b"
const KEY = "c2VjcmV0LWtleQ"

describe("formIdFromLink", () => {
  test.each([
    ["a full link", `https://krypta.example/f/${ID}#key=${KEY}&pk=abc`],
    [
      "a link with a query",
      `https://krypta.example/f/${ID}?ref=mail#key=${KEY}`,
    ],
    ["an edit link", `https://krypta.example/f/${ID}/r#token=t&key=${KEY}`],
    ["a dashboard link", `https://krypta.example/dashboard/${ID}`],
    ["another host", `http://elsewhere.test/f/${ID}#key=${KEY}`],
    ["a link with no scheme", `krypta.example/f/${ID}/`],
    ["a bare id", ID],
    ["an id with spaces around it", `  ${ID}\n`],
    ["an id in capitals", ID.toUpperCase()],
    ["an id that still carries the key", `${ID}#key=${KEY}`],
  ])("reads the id from %s, and only the id", (_, input) => {
    expect(formIdFromLink(input)).toBe(ID)
  })

  test.each([
    ["nothing", ""],
    ["words", "please take this down"],
    ["a link to another page", "https://krypta.example/security"],
    ["a shortened id", `https://krypta.example/f/${ID.slice(0, -1)}`],
    ["an id with something stuck to it", `https://krypta.example/f/${ID}0`],
    // An id after the # is part of what must not be read.
    ["an id only in the fragment", `https://krypta.example/#/f/${ID}`],
  ])("refuses %s", (_, input) => {
    expect(formIdFromLink(input)).toBeNull()
  })
})

test("withoutFragment drops the key and keeps the rest", () => {
  expect(withoutFragment(`https://x.test/f/a#key=${KEY}#again`)).toBe(
    "https://x.test/f/a"
  )
  expect(withoutFragment("plain")).toBe("plain")
})
