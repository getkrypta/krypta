import {
  choose,
  expect,
  shareLinkFor,
  startBlankForm,
  test,
  unlock,
} from "./fixtures"

/*
 * The dropdown and date questions are the app's own Select and calendar, not
 * the browser's controls, so a respondent answers them by clicking through a
 * list and a month grid. What is stored must still be the option text and the
 * `YYYY-MM-DD` day the native controls produced.
 */
test("a respondent answers a dropdown and a date with the form's own pickers", async ({
  page,
  browser,
  sharedAccount,
}) => {
  await page.context().addCookies(sharedAccount.sessionCookies)
  await page.goto("/unlock")
  await unlock(page, sharedAccount.password)
  await page.getByRole("button", { name: /new form/i }).click()
  await page.waitForURL(/\/dashboard\/new/)
  await startBlankForm(page)

  await page.getByLabel("Form title").fill("Pickers form")
  await page.getByLabel("Question label").fill("Favourite colour")
  await choose(page.getByRole("combobox", { name: "Question type" }), "Dropdown")
  await page.getByRole("textbox", { name: "Option 1" }).fill("Red")
  await page.getByRole("button", { name: "+ Add option" }).click()
  await page.getByRole("textbox", { name: "Option 2" }).fill("Blue")
  await page.getByRole("button", { name: "Add question" }).click()
  await page.getByLabel("Question label").nth(1).fill("When did it start?")
  await choose(page.getByRole("combobox", { name: "Question type" }), "Date")

  await page.getByRole("button", { name: /publish form/i }).click()
  await page.waitForURL(/\/dashboard\/[^/]+\?created=1/)
  const shareLink = shareLinkFor(page)

  const context = await browser.newContext()
  const respondent = await context.newPage()
  await respondent.goto(shareLink)
  await expect(respondent.locator("select")).toHaveCount(0)
  await expect(respondent.locator('input[type="date"]')).toHaveCount(0)

  await choose(respondent.getByRole("combobox", { name: "Favourite colour" }), "Blue")
  await expect(
    respondent.getByRole("combobox", { name: "Favourite colour" })
  ).toHaveText("Blue")

  await respondent.getByRole("button", { name: "When did it start?" }).click()
  await choose(respondent.getByRole("combobox", { name: /month/i }), "March")
  await choose(respondent.getByRole("combobox", { name: /year/i }), "2001")
  await respondent.getByRole("button", { name: /March 15(th)?, 2001/ }).click()
  await expect(
    respondent.getByRole("button", { name: "When did it start?" })
  ).toHaveText("March 15, 2001")

  await respondent.getByRole("button", { name: "Submit" }).click()
  await expect(respondent.getByText(/thanks/i)).toBeVisible()
  await context.close()

  await page.reload()
  await page.getByRole("tab", { name: "Responses" }).click()
  await expect(page.getByText("2001-03-15").first()).toBeVisible()
  await expect(page.getByText("Blue", { exact: true }).first()).toBeVisible()
})
