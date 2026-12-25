import { readFileSync } from "node:fs"
import { expect, test, type Page, type TestInfo } from "@playwright/test"
import type EnglishMessages from "../messages/en.json"
import {
  shareLinkFor,
  waitForAnimations,
  waitForInteractive,
} from "./fixtures"
import { expectNoEnglish } from "./leftover-english"

/**
 * A private account from signup to its first response, and back in by its
 * code. The browser solves the real signup puzzle, whose length is luck, so
 * creating an account is given far longer than any other step.
 */

const PUZZLE_TIMEOUT = 150_000

type Messages = typeof EnglishMessages

// Read rather than imported: Playwright's loader wants an import attribute on
// a JSON module that nothing else here uses.
function catalogue(language: string): Messages {
  const file = new URL(`../messages/${language}.json`, import.meta.url)
  return JSON.parse(readFileSync(file, "utf8")) as Messages
}

const en = catalogue("en")
const ar = catalogue("ar")

const LANGUAGES = [
  {
    name: "English",
    locale: "en-US",
    t: en,
    viewport: { width: 1280, height: 900 },
  },
  {
    name: "Arabic at phone width",
    locale: "ar-SA",
    t: ar,
    viewport: { width: 375, height: 812 },
  },
] as const

async function shoot(page: Page, info: TestInfo, name: string) {
  await waitForAnimations(page)
  await page.screenshot({
    path: info.outputPath(`${name}.png`),
    fullPage: true,
  })
}

async function expectNoSidewaysScroll(page: Page, where: string) {
  const overflow = await page.evaluate(
    () =>
      document.documentElement.scrollWidth -
      document.documentElement.clientWidth
  )
  expect(overflow, `sideways scroll on ${where}`).toBeLessThanOrEqual(0)
}

/** Fails if the code turns up in anything the page sends, body or address. */
function watchForCode(page: Page) {
  const sent: string[] = []
  page.on("request", (request) => {
    sent.push(`${request.url()}\n${request.postData() ?? ""}`)
  })
  return (code: string) => {
    const bare = code.replace(/-/g, "")
    expect(sent.length).toBeGreaterThan(0)
    expect(
      sent.filter((text) => text.includes(code) || text.includes(bare))
    ).toEqual([])
  }
}

async function readCode(page: Page): Promise<string> {
  const code = await page.getByTestId("account-code").textContent()
  expect(code?.replace(/-/g, "")).toMatch(/^[A-Z0-9]{32}$/)
  return code!
}

async function createAccount(page: Page, t: Messages): Promise<string> {
  const code = await readCode(page)
  await page.getByLabel(t.accountCode.lastFour).fill(code.slice(-4))
  await page.getByRole("button", { name: t.auth.signup.create }).click()
  await page
    .getByRole("heading", { name: t.auth.signup.passkeyTitle })
    .waitFor({ timeout: PUZZLE_TIMEOUT })
  return code
}

async function openCodeLogin(page: Page, t: Messages) {
  await waitForInteractive(page)
  await page.getByRole("tab", { name: t.auth.methods.signInCode }).click()
}

for (const { name, locale, t, viewport } of LANGUAGES) {
  test(`a private account, from signup to its first response, in ${name}`, async ({
    browser,
  }, info) => {
    test.setTimeout(PUZZLE_TIMEOUT + 90_000)
    const phone = viewport.width < 640
    const context = await browser.newContext({ locale, viewport })
    context.setDefaultTimeout(20_000)
    const page = await context.newPage()
    const expectCodeNeverSent = watchForCode(page)
    const checkScreen = async (where: string) => {
      await shoot(page, info, where)
      await expectNoSidewaysScroll(page, where)
      if (t !== en) await expectNoEnglish(page, where)
    }

    await page.goto("/signup")
    await waitForInteractive(page)
    await expect(
      page.getByRole("tab", { name: t.auth.methods.private })
    ).toHaveAttribute("aria-selected", "true")
    const code = await readCode(page)
    const shown = page.getByTestId("account-code")
    await expect(shown).toHaveCSS("direction", "ltr")
    await checkScreen("signup-private")

    // Looking at the other kind of account must not cost a saved code.
    await page.getByRole("tab", { name: t.auth.methods.email }).click()
    await expect(page.getByPlaceholder(t.common.email)).toBeVisible()
    await checkScreen("signup-email")
    await page.getByRole("tab", { name: t.auth.methods.private }).click()
    await expect(shown).toHaveText(code)

    await page.getByLabel(t.accountCode.lastFour).fill("????")
    await page.getByRole("button", { name: t.auth.signup.create }).click()
    await expect(page.getByText(t.accountCode.lastFourWrong)).toBeVisible()

    await createAccount(page, t)
    await checkScreen("signup-passkey-offer")
    await page.getByRole("button", { name: t.auth.signup.passkeySkip }).click()
    await page.waitForURL(/\/dashboard$/)
    const stored = await page.evaluate(() =>
      JSON.stringify([{ ...localStorage }, { ...sessionStorage }])
    )
    expect(stored).not.toContain(code)

    await page.locator('a[href="/dashboard/new"]').first().click()
    await page.waitForURL(/\/dashboard\/new/)
    await page
      .getByRole("button", { name: new RegExp(t.templates.blank, "i") })
      .click()
    await page
      .getByRole("textbox", { name: t.form.formTitle })
      .fill("Private form")
    await page
      .getByRole("textbox", { name: t.builder.questionLabel })
      .fill("How was it?")
    // Shortened at phone width.
    await page
      .getByRole("button", {
        name: phone ? t.newForm.publish : t.newForm.publishForm,
        exact: true,
      })
      .click()
    await page.waitForURL(/\/dashboard\/.+\?created=1/)
    const formUrl = page.url()
    const shareLink = shareLinkFor(page)

    // An owner with no address used to make this whole dialog fail to load.
    await page
      .getByRole("button", { name: t.sharing.share, exact: true })
      .click()
    await expect(page.getByText(t.sharing.noPending)).toBeVisible()
    await expect(
      page.getByText(new RegExp(`${t.privateAccount.name}.*[0-9a-f]{8}`))
    ).toBeVisible()
    await shoot(page, info, "share-dialog")
    await page.keyboard.press("Escape")

    const respondentContext = await browser.newContext()
    const respondent = await respondentContext.newPage()
    await respondent.goto(shareLink)
    await respondent.getByRole("textbox").first().fill("Quietly great")
    await respondent.getByRole("button", { name: /Submit|إرسال/ }).click()
    await expect(respondent.getByText(/Thanks!|شكرًا/).first()).toBeVisible()
    await respondentContext.close()

    await page.goto("/dashboard/settings")
    await expect(page.getByText(t.account.code.noPasskeyTitle)).toBeVisible()
    await expect(
      page.getByRole("heading", { name: t.account.recoveryHeading })
    ).toHaveCount(0)
    await checkScreen("settings")
    await page.getByRole("button", { name: t.account.delete.start }).click()
    await expect(page.getByLabel(t.account.delete.codeLabel)).toBeVisible()
    await shoot(page, info, "settings-delete")
    await page.keyboard.press("Escape")

    if (phone) {
      await page.getByRole("button", { name: t.header.accountMenu }).click()
      await page.getByRole("menuitem", { name: t.header.logOut }).click()
    } else {
      await page.getByRole("button", { name: t.header.logOut }).click()
    }
    await page.waitForURL(/\/login$/)
    await openCodeLogin(page, t)
    await checkScreen("login-code")
    await page
      .getByLabel(t.accountCode.label)
      .fill(code.toLowerCase().replace(/-/g, " "))
    await page
      .getByRole("button", { name: t.auth.login.submit, exact: true })
      .click()
    await page.waitForURL(/\/dashboard$/)

    await page.goto(formUrl)
    await page.getByRole("tab", { name: t.tabs.responses }).click()
    await expect(page.getByText("Quietly great").first()).toBeVisible()

    // A browser that kept the session but not the key asks for the code.
    await page.evaluate(async () => {
      for (const { name: database } of await indexedDB.databases()) {
        if (database) indexedDB.deleteDatabase(database)
      }
    })
    await page.goto("/dashboard")
    await page.waitForURL(/\/unlock/)
    await waitForInteractive(page)
    await checkScreen("unlock")
    await page.getByLabel(t.accountCode.label).fill(code)
    await page.getByRole("button", { name: t.auth.unlock.submit }).click()
    await page.waitForURL(/\/dashboard$/)

    expectCodeNeverSent(code)
    await context.close()
  })
}

test("a passkey replaces a lost code, and then deletes the account", async ({
  page,
}, info) => {
  test.setTimeout(PUZZLE_TIMEOUT + 90_000)
  const t = en
  const cdp = await page.context().newCDPSession(page)
  await cdp.send("WebAuthn.enable")
  await cdp.send("WebAuthn.addVirtualAuthenticator", {
    options: {
      protocol: "ctap2",
      ctap2Version: "ctap2_1",
      transport: "internal",
      hasResidentKey: true,
      hasUserVerification: true,
      hasPrf: true,
      isUserVerified: true,
      automaticPresenceSimulation: true,
    },
  })
  const expectCodeNeverSent = watchForCode(page)

  await page.goto("/signup")
  await waitForInteractive(page)
  const lostCode = await createAccount(page, t)
  await page.getByRole("button", { name: t.account.passkeys.add }).click()
  await page.waitForURL(/\/dashboard$/)

  await page.getByRole("button", { name: t.header.logOut }).click()
  await page.waitForURL(/\/login$/)
  await waitForInteractive(page)
  await page.getByRole("button", { name: t.auth.login.passkey }).click()
  await page.waitForURL(/\/dashboard$/)

  await page.goto("/dashboard/settings")
  await page.getByRole("button", { name: t.account.code.start }).click()
  await page
    .getByRole("button", { name: t.identity.usePasskey })
    .first()
    .click()
  await expect(
    page.getByRole("heading", { name: t.accountCode.newTitle })
  ).toBeVisible()
  const newCode = await readCode(page)
  expect(newCode).not.toBe(lostCode)
  await shoot(page, info, "replace-code")
  await page.getByLabel(t.accountCode.lastFour).fill(newCode.slice(-4))
  await page.getByRole("button", { name: t.account.code.start }).click()
  await expect(page.getByText(t.account.code.checkPasskeys)).toBeVisible()
  await shoot(page, info, "replaced-code")

  await page.getByRole("button", { name: t.header.logOut }).click()
  await page.waitForURL(/\/login$/)
  await openCodeLogin(page, t)
  const logIn = page.getByRole("button", {
    name: t.auth.login.submit,
    exact: true,
  })
  await page.getByLabel(t.accountCode.label).fill(lostCode)
  await logIn.click()
  await expect(page.getByText(t.auth.login.invalidCode)).toBeVisible()
  await page.getByLabel(t.accountCode.label).fill(newCode)
  await logIn.click()
  await page.waitForURL(/\/dashboard$/)

  await page.goto("/dashboard/settings")
  await page.getByRole("button", { name: t.account.delete.start }).click()
  await page
    .getByRole("dialog")
    .getByRole("button", { name: t.identity.usePasskey })
    .click()
  await page.waitForURL(/\/login$/)
  await openCodeLogin(page, t)
  await page.getByLabel(t.accountCode.label).fill(newCode)
  await logIn.click()
  await expect(page.getByText(t.auth.login.invalidCode)).toBeVisible()

  expectCodeNeverSent(lostCode)
  expectCodeNeverSent(newCode)
})
