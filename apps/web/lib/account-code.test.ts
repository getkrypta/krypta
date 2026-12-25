import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest"
import {
  deriveCodeUnlockKey,
  deriveCodeVerifier,
  generateAccountKey,
  normalizeBase32,
  unwrapAccountKey,
} from "@krypta/crypto"
import { ensureSodiumReady } from "./sodium-ready"
import { appTranslator } from "./app-translator"

const apiFetch = vi.hoisted(() => vi.fn())
vi.mock("./api", async (original) => ({
  ...(await original<typeof import("./api")>()),
  apiFetch,
}))

import { ApiClientError } from "./api"
import {
  AccountCodeFormatError,
  accountCodeFileText,
  confirmsAccountCode,
  createCodeAccount,
  newAccountCode,
  openAccountCode,
  replaceAccountCode,
} from "./account-code"
import type { SignupPuzzle } from "./signup-puzzle"

beforeAll(() => ensureSodiumReady())
beforeEach(() => {
  apiFetch.mockReset()
})

function countingPuzzle() {
  let issued = 0
  return {
    start: vi.fn(),
    solved: vi.fn(async () => {
      issued += 1
      return { challenge: `challenge-${issued}`, answer: issued }
    }),
    discard: vi.fn(),
    stop: vi.fn(),
  } satisfies SignupPuzzle
}

const bodies = () =>
  apiFetch.mock.calls.map(([, init]) => JSON.parse(init.body as string))

/** Everything sent, checked for the code in every shape it could take. */
function expectNeverSent(code: string) {
  const sent = JSON.stringify(apiFetch.mock.calls)
  expect(sent).not.toContain(code)
  expect(sent).not.toContain(normalizeBase32(code))
  expect(sent).not.toContain(deriveCodeUnlockKey(code))
}

describe("reading a typed code", () => {
  it("opens the same account however the code was typed", async () => {
    const code = await newAccountCode()
    expect(await openAccountCode(` ${code.toLowerCase().replace(/-/g, " ")} `))
      .toEqual({
        verifier: deriveCodeVerifier(code),
        unlockKey: deriveCodeUnlockKey(code),
      })
  })

  it("refuses part of a code without repeating it", async () => {
    const part = (await newAccountCode()).slice(0, 12)
    const failure = await openAccountCode(part).catch((error) => error)
    expect(failure).toBeInstanceOf(AccountCodeFormatError)
    expect(String(failure)).not.toContain(part)
  })

  it("accepts only the last four characters as proof it was saved", async () => {
    const code = await newAccountCode()
    const end = code.slice(-4)
    expect(confirmsAccountCode(code, end)).toBe(true)
    expect(confirmsAccountCode(code, ` ${end.toLowerCase()} `)).toBe(true)
    expect(confirmsAccountCode(code, end.slice(1))).toBe(false)
    expect(confirmsAccountCode(code, "")).toBe(false)
    expect(confirmsAccountCode("AAAA-BBBB", "AAAA")).toBe(false)
  })
})

describe("createCodeAccount", () => {
  it("sends the verifier and a wrapper the code opens, never the code", async () => {
    const code = await newAccountCode()
    apiFetch.mockImplementation(async (_path, init) => ({
      user_id: "user-one",
      wrapped_account_key: JSON.parse(init.body).wrapped_account_key,
    }))

    const account = await createCodeAccount(code, countingPuzzle())

    expect(apiFetch.mock.calls[0]![0]).toBe("/auth/code/register")
    expect(bodies()[0]).toMatchObject({
      challenge: "challenge-1",
      answer: 1,
      code_verifier: deriveCodeVerifier(code),
    })
    expect(account.userId).toBe("user-one")
    expect(() =>
      unwrapAccountKey(account.wrappedAccountKey, deriveCodeUnlockKey(code))
    ).not.toThrow()
    expectNeverSent(code)
  })

  it("solves another puzzle for the same code when one is rejected", async () => {
    const code = await newAccountCode()
    apiFetch
      .mockRejectedValueOnce(new ApiClientError("puzzle_rejected", "again"))
      .mockResolvedValue({ user_id: "u", wrapped_account_key: "w" })

    await createCodeAccount(code, countingPuzzle())

    const [first, second] = bodies()
    expect(second.challenge).not.toBe(first.challenge)
    expect(second.code_verifier).toBe(first.code_verifier)
  })

  it("stops after three rejected puzzles", async () => {
    apiFetch.mockRejectedValue(new ApiClientError("puzzle_rejected", "again"))
    await expect(
      createCodeAccount(await newAccountCode(), countingPuzzle())
    ).rejects.toMatchObject({ code: "puzzle_rejected" })
    expect(apiFetch).toHaveBeenCalledTimes(3)
  })

  it.each(["rate_limited", "code_accounts_disabled"])(
    "does not retry %s, and leaves no spent puzzle behind",
    async (code) => {
      apiFetch.mockRejectedValue(new ApiClientError(code, "no"))
      const puzzle = countingPuzzle()
      await expect(
        createCodeAccount(await newAccountCode(), puzzle)
      ).rejects.toMatchObject({ code })
      expect(apiFetch).toHaveBeenCalledTimes(1)
      expect(puzzle.discard).toHaveBeenCalled()
    }
  )

  it("signs in when the account already exists from a lost answer", async () => {
    apiFetch
      .mockRejectedValueOnce(new ApiClientError("bad_request", "Invalid"))
      .mockResolvedValue({ user_id: "u", wrapped_account_key: "stored" })

    const account = await createCodeAccount(
      await newAccountCode(),
      countingPuzzle()
    )

    expect(apiFetch.mock.calls[1]![0]).toBe("/auth/code/login")
    expect(account.wrappedAccountKey).toBe("stored")
  })
})

describe("replaceAccountCode", () => {
  it("keeps the account key and never sends the new code", async () => {
    const code = await newAccountCode()
    const accountKey = generateAccountKey()
    apiFetch.mockImplementation(async (_path, init) => ({
      user_id: "u",
      wrapped_account_key: JSON.parse(init.body).wrapped_account_key,
    }))

    const { wrappedAccountKey } = await replaceAccountCode({
      reauthenticationReceipt: "receipt",
      newCode: code,
      accountKey,
    })

    expect(apiFetch.mock.calls[0]![0]).toBe("/auth/code/replace")
    expect(bodies()[0].reauthentication_receipt).toBe("receipt")
    expect(unwrapAccountKey(wrappedAccountKey, deriveCodeUnlockKey(code))).toBe(
      accountKey
    )
    expectNeverSent(code)
  })
})

describe("accountCodeFileText", () => {
  it.each(["en", "ar"] as const)("holds the code in %s", (language) => {
    const text = accountCodeFileText(
      "AAAA-BBBB",
      appTranslator(language),
      language
    )
    expect(text).toContain("\n\nAAAA-BBBB\n\n")
    expect(text.startsWith("\uFEFF")).toBe(language === "ar")
  })
})
