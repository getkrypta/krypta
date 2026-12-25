import { describe, expect, it, vi } from "vitest"

const apiFetch = vi.hoisted(() => vi.fn())
vi.mock("./api", async (original) => ({
  ...(await original<typeof import("./api")>()),
  apiFetch,
}))

import { deleteOwnAccount, describeDeletionError } from "./account-deletion"
import { ApiClientError } from "./api"
import { appTranslator } from "./app-translator"

const refusals = [
  "second_factor_required",
  "last_admin",
  "active_subscription",
  "shared_forms",
  "checkout_in_progress",
]

describe("deleting your own account", () => {
  it("sends the receipt and nothing else", async () => {
    await deleteOwnAccount("receipt")
    expect(apiFetch).toHaveBeenCalledWith("/account", {
      method: "DELETE",
      body: JSON.stringify({ reauthentication_receipt: "receipt" }),
    })
  })

  it.each(["en", "ar"] as const)(
    "gives every refusal its own message in %s",
    (language) => {
      const t = appTranslator(language)
      const messages = [...refusals, "internal_error", "unauthorized"].map(
        (code) =>
          describeDeletionError(
            new ApiClientError(code, "server text"),
            "code",
            t,
            language
          )
      )
      expect(new Set(messages).size).toBe(messages.length)
      expect(messages).not.toContain("server text")
    }
  )

  it.each(["en", "ar"] as const)(
    "never claims the account is still there when it cannot know, in %s",
    async (language) => {
      const t = appTranslator(language)
      apiFetch.mockRejectedValueOnce(new TypeError("Failed to fetch"))
      const lost: unknown = await deleteOwnAccount("receipt").catch(
        (error: unknown) => error
      )
      const internal = new ApiClientError("internal_error", "server text")
      for (const error of [lost, internal]) {
        expect(describeDeletionError(error, "code", t, language)).toBe(
          t("account.delete.unconfirmed")
        )
      }
    }
  )

  it("still says the proof failed when the connection drops before the request", () => {
    const t = appTranslator("en")
    expect(
      describeDeletionError(new TypeError("Failed to fetch"), "code", t, "en")
    ).toBe(t("identity.failed"))
  })
})
