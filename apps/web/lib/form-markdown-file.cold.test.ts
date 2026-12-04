import { describe, expect, it } from "vitest"
import { parseFormMarkdown } from "./form-markdown"
import { readFormMarkdownFile } from "./form-markdown-file"

// Runs in the "unready" vitest project: nothing readies the forms module
// before this file, which is the state of the New form page opened directly
// in a fresh tab. Reading a file must ready it itself.
describe("readFormMarkdownFile from a cold start", () => {
  it("readies the forms module before parsing", async () => {
    const file = "# Hi\n\n## Name\n"
    expect(() => parseFormMarkdown(file, { fonts: null })).toThrow(
      "the forms module is not ready"
    )
    const result = await readFormMarkdownFile(new Blob([file]), async () => [])
    expect(result).toMatchObject({
      ok: true,
      form: { title: "Hi", questions: [{ label: "Name" }] },
    })
  })
})
