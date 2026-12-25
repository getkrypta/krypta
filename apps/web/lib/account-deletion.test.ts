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
})
