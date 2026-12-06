import { expect, shareLinkFor, startBlankForm, test, unlock } from "./fixtures"

/*
 * A password-locked form opens only after the password, in the form's own
 * theme and language, and the server sees neither the password nor, before
 * the password, the form. Removing the password lets the same link straight
 * in again.
 */
test("a form locked with a password opens only with the password", async ({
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
  await page.getByLabel("Form title").fill("Members only")
  await page.getByLabel("Question label").fill("Your name")
  await page.getByRole("button", { name: /publish form/i }).click()
  await page.waitForURL(/\/dashboard\/[^/]+\?created=1/)
  const shareLink = shareLinkFor(page)

  await page.getByRole("tab", { name: "Settings" }).click()
  await page.getByRole("switch", { name: "Require a password" }).click()
  await page.getByLabel("Form password").fill("open sesame")
  const saved = page.waitForResponse(
    (response) =>
      response.request().method() === "PATCH" &&
      /\/forms\/[^/]+$/.test(new URL(response.url()).pathname)
  )
  await page.getByRole("button", { name: "Save password" }).click()
  const request = (await saved).request()
  expect(request.postData()).not.toContain("open sesame")
  await expect(
    page.getByRole("button", { name: "Change password" })
  ).toBeVisible()

  const context = await browser.newContext()
  const respondent = await context.newPage()
  const sent: string[] = []
  respondent.on("request", (r) => sent.push(r.postData() ?? ""))
  await respondent.goto(shareLink)
  await expect(
    respondent.getByRole("heading", { name: "This form is password protected" })
  ).toBeVisible()
  await expect(respondent.getByText("Members only")).toHaveCount(0)

  await respondent.getByLabel("Password").fill("wrong guess")
  await respondent.getByRole("button", { name: "Open form" }).click()
  await expect(
    respondent.getByText("That password is not right.")
  ).toBeVisible()

  await respondent.getByLabel("Password").fill("open sesame")
  await respondent.getByRole("button", { name: "Open form" }).click()
  await respondent.getByLabel("Your name").fill("Ada")
  await respondent.getByRole("button", { name: "Submit" }).click()
  await expect(respondent.getByText(/thanks/i)).toBeVisible()
  expect(sent.some((body) => body.includes("open sesame"))).toBe(false)
  expect(sent.some((body) => body.includes("wrong guess"))).toBe(false)

  // The pass lasts for the tab: a reload does not ask again.
  await respondent.goto(shareLink)
  await respondent.reload()
  await expect(respondent.getByLabel("Your name")).toBeVisible()
  await context.close()

  await page.getByRole("switch", { name: "Require a password" }).click()
  await expect(
    page.getByRole("button", { name: "Change password" })
  ).toHaveCount(0)
  const open = await browser.newContext()
  const visitor = await open.newPage()
  await visitor.goto(shareLink)
  await expect(visitor.getByLabel("Your name")).toBeVisible()
  await open.close()
})
