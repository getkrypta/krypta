import { beforeEach, describe, expect, it, vi } from "vitest"

const mocks = vi.hoisted(() => ({
  replaceAccountCode: vi.fn(),
  requestReauthenticationReceipt: vi.fn(),
}))
vi.mock("./account-code", () => ({
  replaceAccountCode: mocks.replaceAccountCode,
}))
vi.mock("./vault-access", () => ({
  requestReauthenticationReceipt: mocks.requestReauthenticationReceipt,
}))

import { ApiClientError } from "./api"
import { beginCodeReplacement } from "./code-replacement"

const proof = { kind: "passkey" } as const

beforeEach(() => {
  vi.resetAllMocks()
  let issued = 0
  mocks.requestReauthenticationReceipt.mockImplementation(
    async () => `receipt-${(issued += 1)}`
  )
  mocks.replaceAccountCode.mockResolvedValue({ wrappedAccountKey: "wrapped" })
})

const spentReceipts = () =>
  mocks.replaceAccountCode.mock.calls.map(
    ([input]) => input.reauthenticationReceipt
  )

describe("replacing an account code", () => {
  it("proves the account before a new code is asked about", async () => {
    mocks.requestReauthenticationReceipt.mockRejectedValue(
      new ApiClientError("unauthorized", "no")
    )
    await expect(beginCodeReplacement(proof)).rejects.toMatchObject({
      code: "unauthorized",
    })
    expect(mocks.replaceAccountCode).not.toHaveBeenCalled()
  })

  it("renews a receipt that would expire while the code was being saved", async () => {
    let time = 0
    const replacement = await beginCodeReplacement(proof, () => time)
    time = 6 * 60_000
    expect(await replacement.submit("new", "key")).toEqual({
      status: "replaced",
      wrappedAccountKey: "wrapped",
    })
    expect(spentReceipts()).toEqual(["receipt-2"])
  })

  it("reports a refusal, after which the old code still works", async () => {
    const error = new ApiClientError("second_factor_required", "no")
    mocks.replaceAccountCode.mockRejectedValue(error)
    const replacement = await beginCodeReplacement(proof)
    expect(await replacement.submit("new", "key")).toEqual({
      status: "refused",
      error,
    })
  })

  it("never claims the old code works once an answer was lost", async () => {
    mocks.replaceAccountCode.mockRejectedValueOnce(new TypeError("network"))
    const replacement = await beginCodeReplacement(proof)
    expect(await replacement.submit("new", "key")).toEqual({
      status: "uncertain",
    })
    mocks.requestReauthenticationReceipt.mockRejectedValue(
      new ApiClientError("unauthorized", "no")
    )
    expect(await replacement.submit("new", "key")).toEqual({
      status: "uncertain",
    })
  })
})
