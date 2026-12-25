import { beforeEach, describe, expect, it, vi } from "vitest"

const mocks = vi.hoisted(() => ({
  apiFetch: vi.fn(),
  loginWithCodeVerifier: vi.fn(),
  requestReauthenticationReceipt: vi.fn(),
}))
vi.mock("@krypta/crypto", () => ({
  wrapAccountKey: (key: string, unlockKey: string) => `${key}|${unlockKey}`,
}))
vi.mock("./api", async (original) => ({
  ...(await original<typeof import("./api")>()),
  apiFetch: mocks.apiFetch,
}))
vi.mock("./account-code", () => ({
  AccountCodeFormatError: class extends Error {},
  loginWithCodeVerifier: mocks.loginWithCodeVerifier,
  openAccountCode: async () => ({ verifier: "verifier", unlockKey: "unlock" }),
}))
vi.mock("./passkey", () => ({
  PasskeyUnsupportedError: class extends Error {},
}))
vi.mock("./vault-access", () => ({
  requestReauthenticationReceipt: mocks.requestReauthenticationReceipt,
}))

import {
  describeConversionError,
  finishConversion,
  SecondFactorRejectedError,
  startConversion,
} from "./account-conversion"
import { ApiClientError } from "./api"
import { appTranslator } from "./app-translator"

const refusal = (code: string) => new ApiClientError(code, "server text")
const account = { email: "a@example.com", password: "a password" }
const finish = (mayBeConverted = false) =>
  finishConversion({
    mayBeConverted,
    emailCode: "123456",
    newCode: "THE-NEW-CODE",
    accountKey: "account-key",
  })

beforeEach(() => {
  vi.resetAllMocks()
  mocks.requestReauthenticationReceipt.mockResolvedValue("receipt")
})

describe("starting a conversion", () => {
  it("sends a two-factor code only when there is one", async () => {
    await startConversion({ ...account, totpCode: null })
    await startConversion({ ...account, totpCode: "654321" })
    const bodies = mocks.apiFetch.mock.calls.map(([, init]) =>
      JSON.parse(init.body)
    )
    expect(bodies).toEqual([
      { reauthentication_receipt: "receipt" },
      { reauthentication_receipt: "receipt", totp_code: "654321" },
    ])
  })

  it("tells a wrong two-factor code from a wrong password", async () => {
    mocks.apiFetch.mockRejectedValue(refusal("unauthorized"))
    await expect(
      startConversion({ ...account, totpCode: "000000" })
    ).rejects.toBeInstanceOf(SecondFactorRejectedError)

    mocks.requestReauthenticationReceipt.mockRejectedValue(
      refusal("unauthorized")
    )
    await expect(
      startConversion({ ...account, totpCode: "000000" })
    ).rejects.toMatchObject({ code: "unauthorized" })
  })
})

describe("finishing a conversion", () => {
  it("wraps the same account key and never sends the code itself", async () => {
    mocks.apiFetch.mockResolvedValue({ wrapped_account_key: "wrapped" })
    expect(await finish()).toEqual({
      status: "converted",
      wrappedAccountKey: "wrapped",
    })
    const [path, init] = mocks.apiFetch.mock.calls[0]
    expect(path).toBe("/account/convert/finish")
    expect(JSON.parse(init.body)).toEqual({
      code: "123456",
      code_verifier: "verifier",
      wrapped_account_key: "account-key|unlock",
    })
    expect(init.body).not.toContain("THE-NEW-CODE")
  })

  it("reports a refusal without trying the new code", async () => {
    const error = refusal("email_code_rejected")
    mocks.apiFetch.mockRejectedValue(error)
    expect(await finish()).toEqual({ status: "refused", error })
    expect(mocks.loginWithCodeVerifier).not.toHaveBeenCalled()
  })

  it.each([
    ["a lost connection", new TypeError("Failed to fetch")],
    ["a server error", refusal("internal_error")],
    ["a session the lost answer had ended", refusal("unauthorized")],
  ])("finds out by signing in after %s", async (_, error) => {
    mocks.apiFetch.mockRejectedValue(error)
    mocks.loginWithCodeVerifier.mockResolvedValueOnce({
      user_id: "id",
      wrapped_account_key: "stored",
    })
    expect(await finish()).toEqual({
      status: "converted",
      wrappedAccountKey: "stored",
    })

    mocks.loginWithCodeVerifier.mockResolvedValueOnce({
      totp_required: true,
      pending_token: "token",
    })
    expect(await finish()).toEqual({ status: "converted_signed_out" })
  })

  it("claims nothing while a lost request may still be running", async () => {
    mocks.apiFetch.mockRejectedValue(new TypeError("Failed to fetch"))
    for (const answer of [refusal("unauthorized"), new TypeError("offline")]) {
      mocks.loginWithCodeVerifier.mockRejectedValueOnce(answer)
      expect(await finish()).toEqual({ status: "uncertain" })
    }
  })

  it("does not call the emailed code wrong once an answer was lost", async () => {
    const error = refusal("email_code_rejected")
    mocks.apiFetch.mockRejectedValue(error)
    mocks.loginWithCodeVerifier.mockResolvedValueOnce({
      user_id: "id",
      wrapped_account_key: "stored",
    })
    expect(await finish(true)).toEqual({
      status: "converted",
      wrappedAccountKey: "stored",
    })

    mocks.loginWithCodeVerifier.mockRejectedValueOnce(refusal("unauthorized"))
    expect(await finish(true)).toEqual({ status: "refused", error })
  })

  it("reports an ended session when the new code does not work either", async () => {
    const error = refusal("unauthorized")
    mocks.apiFetch.mockRejectedValue(error)
    mocks.loginWithCodeVerifier.mockRejectedValue(refusal("unauthorized"))
    expect(await finish()).toEqual({ status: "refused", error })
  })
})

describe("what a refused conversion says", () => {
  it.each(["en", "ar"] as const)("is different for each, in %s", (language) => {
    const t = appTranslator(language)
    const messages = [
      new SecondFactorRejectedError(),
      ...[
        "unauthorized",
        "email_code_rejected",
        "admin_account",
        "membership_awaiting_keys",
        "code_accounts_disabled",
        "checkout_in_progress",
        "second_factor_required",
        "rate_limited",
      ].map(refusal),
    ].map((error) => describeConversionError(error, t, language))
    expect(new Set(messages).size).toBe(messages.length)
    expect(messages).not.toContain("server text")
  })
})
