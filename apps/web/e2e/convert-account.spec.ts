import { readFileSync } from "node:fs"
import type EnglishMessages from "../messages/en.json"
import {
  createVerifiedAccount,
  expect,
  nextVerificationCodeFor,
  shareLinkFor,
  startBlankForm,
  test,
  unlockAccount,
  verificationCodeFor,
  waitForAnimations,
  waitForInteractive,
} from "./fixtures"
import { expectNoEnglish } from "./leftover-english"

type Messages = typeof EnglishMessages

// Read rather than imported, as in private-account.spec.ts.
function catalogue(language: string): Messages {
  const file = new URL(`../messages/${language}.json`, import.meta.url)
  return JSON.parse(readFileSync(file, "utf8")) as Messages
}

/**
 * An email account made private: the form it made before still opens, the new
 * code signs in, and the address and password no longer do.
 */
test("an email account becomes private and keeps its forms", async ({
  page,
}, info) => {
  test.setTimeout(120_000)
  const t = catalogue("en")
  const account = await createVerifiedAccount("convert")
  const signupCode = await verificationCodeFor(account.email)
  const sent: string[] = []
  page.on("request", (request) => sent.push(request.postData() ?? ""))
  const shoot = async (name: string) => {
    await waitForAnimations(page)
    await page.screenshot({
      path: info.outputPath(`${name}.png`),
      fullPage: true,
    })
  }

  await unlockAccount(page, account)
  await page.goto("/dashboard/new")
  await startBlankForm(page)
  await page
    .getByRole("textbox", { name: t.form.formTitle })
    .fill("Made before converting")
  await page
    .getByRole("textbox", { name: t.builder.questionLabel })
    .fill("How was it?")
  await page.getByRole("button", { name: t.newForm.publishForm }).click()
  await page.waitForURL(/\/dashboard\/.+\?created=1/)
  const shareLink = shareLinkFor(page)

  await page.goto("/dashboard/settings")
  await expect(page.getByText(t.account.convert.remainsTitle)).toBeVisible()
  await shoot("explain")
  await page.getByRole("button", { name: t.account.convert.start }).click()
  const password = page.getByLabel(t.account.convert.passwordLabel)
  const sendCode = page.getByRole("button", {
    name: t.account.convert.sendCode,
  })
  await password.fill("not the password at all")
  await sendCode.click()
  await expect(
    page.getByText(t.account.twoFactor.passwordRejected)
  ).toBeVisible()
  await password.fill(account.password)
  await shoot("prove")
  await sendCode.click()

  const newCode = (await page.getByTestId("account-code").textContent())!
  await shoot("save-code")
  await page.getByLabel(t.accountCode.lastFour).fill(newCode.slice(-4))
  await page.getByRole("button", { name: t.common.continue }).click()

  const emailCode = await nextVerificationCodeFor(account.email, signupCode)
  const emailField = page.getByLabel(t.account.convert.emailCodeLabel)
  const confirm = page.getByRole("button", { name: t.account.convert.confirm })
  await emailField.fill(emailCode === "000000" ? "000001" : "000000")
  await confirm.click()
  await expect(
    page.getByText(t.account.convert.emailCodeRejected)
  ).toBeVisible()
  await shoot("confirm")
  await emailField.fill(emailCode)
  await confirm.click()

  // The page turns into a private account's without a reload.
  await expect(
    page.getByRole("heading", { name: t.account.code.heading })
  ).toBeVisible()
  await expect(
    page.getByRole("heading", { name: t.account.convert.heading })
  ).toHaveCount(0)
  await expect(page.getByText(account.email)).toHaveCount(0)
  await expect(page.getByText(t.account.convert.cleanUpTitle)).toBeVisible()
  await shoot("converted")

  await page.getByRole("button", { name: t.header.logOut }).click()
  await page.waitForURL(/\/login$/)
  await waitForInteractive(page)
  const logIn = page.getByRole("button", {
    name: t.auth.login.submit,
    exact: true,
  })
  await page.getByRole("tab", { name: t.auth.methods.signInEmail }).click()
  await page.getByPlaceholder(t.common.email).fill(account.email)
  await page.getByLabel(t.common.password).fill(account.password)
  await logIn.click()
  await expect(page.getByText(t.auth.login.invalidCredentials)).toBeVisible()

  await page.getByRole("tab", { name: t.auth.methods.signInCode }).click()
  await page.getByLabel(t.accountCode.label).fill(newCode)
  await logIn.click()
  await page.waitForURL(/\/dashboard$/)
  await expect(page.getByText("Made before converting")).toBeVisible()

  await page.goto(shareLink)
  await expect(page.getByText("How was it?")).toBeVisible()

  const bare = newCode.replace(/-/g, "")
  expect(
    sent.filter((body) => body.includes(newCode) || body.includes(bare))
  ).toEqual([])
})

test("the page is wholly in Arabic at phone width", async ({
  browser,
}, info) => {
  const t = catalogue("ar")
  const account = await createVerifiedAccount("convert-ar")
  const context = await browser.newContext({
    locale: "ar-SA",
    viewport: { width: 375, height: 812 },
  })
  await context.addCookies(account.sessionCookies)
  const page = await context.newPage()
  await page.goto("/unlock")
  await waitForInteractive(page)
  await page.getByLabel(t.common.password).fill(account.password)
  await page.getByRole("button", { name: t.auth.unlock.submit }).click()
  await page.waitForURL(/\/dashboard$/)
  await page.goto("/dashboard/settings")
  const start = page.getByRole("button", { name: t.account.convert.start })
  await start.scrollIntoViewIfNeeded()
  await waitForAnimations(page)
  await page.screenshot({
    path: info.outputPath("explain-ar.png"),
    fullPage: true,
  })
  await expectNoEnglish(page, "settings, making the account private")
  const overflow = await page.evaluate(
    () =>
      document.documentElement.scrollWidth -
      document.documentElement.clientWidth
  )
  expect(overflow).toBeLessThanOrEqual(0)
  await context.close()
})
