import { readFileSync } from "node:fs"
import {
  expect,
  test,
  type BrowserContext,
  type Page,
  type TestInfo,
} from "@playwright/test"
import type EnglishMessages from "../messages/en.json"
import { shareLinkFor, waitForAnimations, waitForInteractive } from "./fixtures"
import { expectNoEnglish } from "./leftover-english"

/**
 * Two private accounts share a form with a link: the owner makes it, someone
 * with no account signs up from it, the owner says yes, and that person reads
 * a response. Each signup solves the real puzzle, whose length is luck.
 */

const PUZZLE_TIMEOUT = 150_000
const TITLES = { en: "Visitor survey", ar: "استبيان الزوار" }
const ANSWER = "Quietly great"

type Messages = typeof EnglishMessages

function catalogue(language: string): Messages {
  const file = new URL(`../messages/${language}.json`, import.meta.url)
  return JSON.parse(readFileSync(file, "utf8")) as Messages
}

const en = catalogue("en")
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
    t: catalogue("ar"),
    viewport: { width: 375, height: 812 },
  },
]

/**
 * Everything a browser sends, from every page it opens. The fragment is left
 * off the address, because Playwright reports it and a browser never sends it.
 */
function recordRequests(context: BrowserContext): string[] {
  const sent: string[] = []
  context.on("request", (request) => {
    sent.push(
      [
        request.url().split("#")[0],
        request.postData() ?? "",
        JSON.stringify(request.headers()),
      ].join("\n")
    )
  })
  return sent
}

function stored(page: Page): Promise<string> {
  return page.evaluate(() =>
    JSON.stringify([
      { ...localStorage },
      { ...sessionStorage },
      document.cookie,
      window.history.state as unknown,
    ])
  )
}

async function signUpHere(page: Page, t: Messages) {
  const code = await page.getByTestId("account-code").textContent()
  await page.getByLabel(t.accountCode.lastFour).fill(code!.slice(-4))
  await page.getByRole("button", { name: t.auth.signup.create }).click()
  await page
    .getByRole("heading", { name: t.auth.signup.passkeyTitle })
    .waitFor({ timeout: PUZZLE_TIMEOUT })
  await page.getByRole("button", { name: t.auth.signup.passkeySkip }).click()
}

async function shoot(page: Page, info: TestInfo, name: string) {
  await waitForAnimations(page)
  await page.screenshot({ path: info.outputPath(`${name}.png`) })
}

for (const { name, locale, t, viewport } of LANGUAGES) {
  test(`two private accounts share a form with a link, in ${name}`, async ({
    browser,
  }, info) => {
    test.setTimeout(2 * PUZZLE_TIMEOUT + 120_000)
    const phone = viewport.width < 640
    const title = t === en ? TITLES.en : TITLES.ar
    const checkScreen = async (page: Page, where: string) => {
      await shoot(page, info, where)
      const overflow = await page.evaluate(
        () =>
          document.documentElement.scrollWidth -
          document.documentElement.clientWidth
      )
      expect(overflow, `sideways scroll on ${where}`).toBeLessThanOrEqual(0)
      // An account's short name is hex, which can hold a run of letters.
      if (t !== en) await expectNoEnglish(page, where, /\b[0-9a-f]{8}\b/g)
    }

    const ownerContext = await browser.newContext({
      locale,
      viewport,
      permissions: ["clipboard-read", "clipboard-write"],
    })
    const guestContext = await browser.newContext({ locale, viewport })
    ownerContext.setDefaultTimeout(20_000)
    guestContext.setDefaultTimeout(20_000)
    const sent = [recordRequests(ownerContext), recordRequests(guestContext)]
    const owner = await ownerContext.newPage()
    const guest = await guestContext.newPage()

    // The owner, a form, and one answer to it.
    await owner.goto("/signup")
    await waitForInteractive(owner)
    await signUpHere(owner, t)
    await owner.waitForURL(/\/dashboard$/)
    await owner.locator('a[href="/dashboard/new"]').first().click()
    await owner
      .getByRole("button", { name: new RegExp(t.templates.blank, "i") })
      .click()
    await owner.getByRole("textbox", { name: t.form.formTitle }).fill(title)
    await owner
      .getByRole("textbox", { name: t.builder.questionLabel })
      .fill("How was it?")
    await owner
      .getByRole("button", {
        name: phone ? t.newForm.publish : t.newForm.publishForm,
        exact: true,
      })
      .click()
    await owner.waitForURL(/\/dashboard\/.+\?created=1/)
    const formId = new URL(owner.url()).pathname.split("/").at(-1)!

    const respondentContext = await browser.newContext()
    const respondent = await respondentContext.newPage()
    await respondent.goto(shareLinkFor(owner))
    await respondent.getByRole("textbox").first().fill(ANSWER)
    await respondent.getByRole("button", { name: /Submit|إرسال/ }).click()
    await expect(respondent.getByText(/Thanks!|شكرًا/).first()).toBeVisible()
    await respondentContext.close()

    // A private owner is offered a link and nothing that asks for an address.
    const share = owner.getByRole("button", {
      name: t.sharing.share,
      exact: true,
    })
    await share.click()
    await expect(owner.getByText(t.sharing.noPending)).toBeVisible()
    await expect(owner.getByLabel(t.sharing.emailLabel)).toHaveCount(0)
    await owner.getByRole("button", { name: t.sharing.createLink }).click()
    const shownLink = owner.getByLabel(t.sharing.newLink)
    await expect(shownLink).toBeVisible()
    const link = await shownLink.inputValue()
    await expect(owner.getByText(t.sharing.linkInvitation)).toBeVisible()
    await shoot(owner, info, "owner-link-created")

    // Closed and opened again, the same link is made again from its nonce.
    await owner.keyboard.press("Escape")
    await expect(shownLink).toHaveCount(0)
    await share.click()
    await owner.getByRole("button", { name: t.sharing.copyLink }).click()
    await expect(owner.getByText(t.sharing.linkCopied)).toBeVisible()
    expect(await owner.evaluate(() => navigator.clipboard.readText())).toBe(
      link
    )
    await shoot(owner, info, "owner-link-pending")

    const fragment = new URLSearchParams(new URL(link).hash.slice(1))
    const secret = fragment.get("invite")!
    expect(secret).toMatch(/^[A-Za-z0-9_-]{43}$/)
    expect(fragment.get("form")).toBe(formId)
    expect(fragment.get("pk")).toBeTruthy()

    // Someone with no account signs up from the link. Every step from here to
    // the yes is a client-side navigation, or the link would be lost.
    await guest.goto(link)
    await expect(
      guest.getByRole("heading", { name: t.invitation.signInTitle })
    ).toBeVisible()
    expect(guest.url()).toMatch(/\/invitations\/accept$/)
    await checkScreen(guest, "guest-signed-out")
    await guest
      .getByRole("link", { name: t.invitation.createAccount })
      .or(guest.getByRole("button", { name: t.invitation.createAccount }))
      .click()
    await expect(
      guest.getByRole("tab", { name: t.auth.methods.private })
    ).toHaveAttribute("aria-selected", "true")
    expect(await stored(guest)).not.toContain(secret)
    await signUpHere(guest, t)

    await expect(
      guest.getByRole("heading", { name: t.invitation.readyTitle })
    ).toBeVisible()
    await expect(guest.getByText(t.invitation.ownerConfirms)).toBeVisible()
    await checkScreen(guest, "guest-ready")
    await guest
      .getByRole("button", { name: t.invitation.accept, exact: true })
      .click()
    await expect(
      guest.getByRole("heading", { name: t.invitation.acceptedTitle })
    ).toBeVisible()
    const guestName = /[0-9a-f]{8}/.exec(
      await guest.getByText(new RegExp(t.privateAccount.name)).innerText()
    )![0]
    await checkScreen(guest, "guest-awaiting-owner")
    expect(await stored(guest)).not.toContain(secret)

    // A server that puts another key in the guest's place gets no question.
    const give = owner.getByRole("button", { name: t.linkMember.give })
    await owner.route("**/sharing/provisioning", async (route) => {
      const response = await route.fetch()
      const body = (await response.json()) as {
        data: { items: { recipient_sharing_public_key: string }[] }
      }
      for (const item of body.data.items) {
        const key = item.recipient_sharing_public_key
        item.recipient_sharing_public_key =
          (key.startsWith("A") ? "B" : "A") + key.slice(1)
      }
      await route.fulfill({ response, json: body })
    })
    await owner.goto("/dashboard")
    await expect(owner.getByText(t.linkMember.unapprovedHint)).toBeVisible()
    await expect(give).toHaveCount(0)
    await checkScreen(owner, "owner-unapproved")
    await owner.unroute("**/sharing/provisioning")

    // The real one is asked about by name, and nothing opens before the yes.
    await owner.goto("/dashboard")
    await expect(give).toBeVisible()
    await expect(owner.getByText(guestName)).toBeVisible()
    await checkScreen(owner, "owner-question")
    await guest.getByRole("button", { name: t.invitation.toDashboard }).click()
    await guest.waitForURL(/\/dashboard$/)
    await waitForInteractive(guest)
    await expect(guest.getByText(t.dashboard.awaiting).first()).toBeVisible()
    await expect(guest.getByText(title)).toHaveCount(0)
    await give.click()
    await expect(owner.getByText(t.linkMember.given)).toBeVisible()
    await expect(give).toHaveCount(0)

    await guest.goto("/dashboard")
    await guest.getByText(title).first().click()
    await guest.waitForURL(new RegExp(`/dashboard/${formId}`))
    await guest.getByRole("tab", { name: t.tabs.responses }).click()
    await expect(guest.getByText(ANSWER).first()).toBeVisible()

    // Used once, the link opens nothing for anyone.
    await owner.goto(link)
    await expect(
      owner.getByText(t.invitation.linkUnavailableBody)
    ).toBeVisible()
    await checkScreen(owner, "link-used")

    for (const requests of sent) {
      expect(requests.length).toBeGreaterThan(0)
      expect(requests.filter((text) => text.includes(secret))).toEqual([])
    }
    expect(await stored(owner)).not.toContain(secret)
    await ownerContext.close()
    await guestContext.close()
  })
}
