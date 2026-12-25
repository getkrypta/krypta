import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest"
import {
  deriveCodeUnlockKey,
  deriveCodeVerifier,
  generateAccountCode,
  generateAccountKey,
  wrapAccountKey,
} from "@krypta/crypto"
import { ensureSodiumReady } from "./sodium-ready"

const mocks = vi.hoisted(() => ({
  apiFetch: vi.fn(),
  reauthenticateWithPasskey: vi.fn(),
}))

vi.mock("./api", async (original) => ({
  ...(await original<typeof import("./api")>()),
  apiFetch: mocks.apiFetch,
}))
vi.mock("./passkey", () => ({
  reauthenticateWithPasskey: mocks.reauthenticateWithPasskey,
}))
vi.mock("./account-sharing-key", () => ({
  AccountSharingKeyError: class AccountSharingKeyError extends Error {},
  ensureAccountSharingKey: vi.fn().mockResolvedValue({}),
}))
vi.mock("./device-key", () => ({
  loadPersistedAccountKey: vi.fn(),
  persistAccountKey: vi.fn().mockResolvedValue(undefined),
}))

import { useAuthStore } from "./auth-store"
import {
  requestReauthenticationReceipt,
  unlockVaultWithCode,
  unlockVaultWithPasskey,
} from "./vault-access"

beforeAll(() => ensureSodiumReady())
beforeEach(() => {
  mocks.apiFetch.mockReset()
  mocks.reauthenticateWithPasskey.mockReset()
  useAuthStore.getState().clear()
  useAuthStore.getState().setSession({
    userId: "user-one",
    email: null,
    accountType: "code",
  })
})

describe("private account vault", () => {
  it("unlocks with the code, sending only its verifier", async () => {
    const code = generateAccountCode()
    const accountKey = generateAccountKey()
    mocks.apiFetch.mockResolvedValue({
      user_id: "user-one",
      wrapped_account_key: wrapAccountKey(accountKey, deriveCodeUnlockKey(code)),
    })

    await unlockVaultWithCode(code.toLowerCase())

    expect(useAuthStore.getState().accountKey).toBe(accountKey)
    expect(useAuthStore.getState().accountType).toBe("code")
    const [path, init] = mocks.apiFetch.mock.calls[0]!
    expect(path).toBe("/auth/reauthenticate")
    expect(JSON.parse(init.body)).toEqual({
      code_verifier: deriveCodeVerifier(code),
    })
  })

  it("unlocks with a passkey", async () => {
    mocks.reauthenticateWithPasskey.mockResolvedValue({
      userId: "user-one",
      reauthenticationReceipt: "receipt",
      openAccountKey: () => "the-account-key",
    })
    await unlockVaultWithPasskey()
    expect(useAuthStore.getState().accountKey).toBe("the-account-key")
    expect(useAuthStore.getState().accountType).toBe("code")
  })

  it("refuses a passkey proof that answers for another account", async () => {
    mocks.reauthenticateWithPasskey.mockResolvedValue({
      userId: "user-two",
      reauthenticationReceipt: "receipt",
      openAccountKey: () => "another-key",
    })
    await expect(unlockVaultWithPasskey()).rejects.toThrow()
    expect(useAuthStore.getState().accountKey).toBeNull()
  })

  it("takes a receipt from the code or from a passkey", async () => {
    const code = generateAccountCode()
    mocks.apiFetch.mockResolvedValue({ reauthentication_receipt: "by-code" })
    mocks.reauthenticateWithPasskey.mockResolvedValue({
      reauthenticationReceipt: "by-passkey",
    })

    expect(await requestReauthenticationReceipt({ kind: "code", code })).toBe(
      "by-code"
    )
    expect(JSON.stringify(mocks.apiFetch.mock.calls)).not.toContain(code)
    expect(await requestReauthenticationReceipt({ kind: "passkey" })).toBe(
      "by-passkey"
    )
  })
})
