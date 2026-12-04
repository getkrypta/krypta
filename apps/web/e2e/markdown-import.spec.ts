import { readFileSync } from "node:fs"
import { expect, test, unlock } from "./fixtures"

const example = readFileSync(
  new URL("../public/form-example.md", import.meta.url)
)
// Read from the file rather than hard-coded, so the example can change
// without this test falling behind it.
const exampleText = example.toString("utf8")
const exampleTitle = /^# (.+)$/m.exec(exampleText)?.[1]
const exampleQuestions = exampleText.match(/^## /gm)?.length ?? 0

test("a markdown file fills the builder and publishes", async ({
  page,
  sharedAccount,
}) => {
  await page.context().addCookies(sharedAccount.sessionCookies)
  await page.goto("/unlock")
  await unlock(page, sharedAccount.password)
  await page.getByRole("button", { name: /new form/i }).click()
  await page.waitForURL(/\/dashboard\/new$/)
  await page.getByRole("button", { name: /import from markdown/i }).click()
  const dialog = page.getByRole("dialog", { name: "Import from Markdown" })

  await dialog.locator('input[type="file"]').setInputFiles({
    name: "form-example.md",
    mimeType: "text/markdown",
    buffer: example,
  })

  expect(exampleTitle).toBeTruthy()
  await expect(page.getByRole("textbox", { name: "Form title" })).toHaveValue(
    exampleTitle ?? ""
  )
  await expect(page.getByLabel("Question label")).toHaveCount(exampleQuestions)

  await page.getByRole("button", { name: /publish form/i }).click()
  await page.waitForURL(/\/dashboard\/[^/]+\?created=1/)
})

test("a file with problems imports nothing", async ({
  page,
  sharedAccount,
}) => {
  await page.context().addCookies(sharedAccount.sessionCookies)
  await page.goto("/unlock")
  await unlock(page, sharedAccount.password)
  await page.getByRole("button", { name: /new form/i }).click()
  await page.waitForURL(/\/dashboard\/new$/)
  await page.getByRole("button", { name: /import from markdown/i }).click()
  const dialog = page.getByRole("dialog", { name: "Import from Markdown" })

  await dialog.locator('input[type="file"]').setInputFiles({
    name: "bad.md",
    mimeType: "text/markdown",
    buffer: Buffer.from("# T\n\n## Q\ntype: ratings\n"),
  })

  await expect(dialog.getByText("Line 4")).toBeVisible()
  await expect(
    dialog.getByText('"ratings" is not a question type.', { exact: false })
  ).toBeVisible()
  await expect(dialog.getByText("bad.md")).toBeVisible()
  await expect(page.getByRole("textbox", { name: "Form title" })).toHaveCount(0)
})
