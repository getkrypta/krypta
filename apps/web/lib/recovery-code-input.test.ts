import { describe, expect, it } from "vitest"
import { normalizeBase32 } from "@krypta/crypto"
import { recoveryCodeInputValue } from "./recovery-code-input"
import { ensureSodiumReady } from "./sodium-ready"

// Nothing in this file readies the core before the first test runs, which is
// the state of /recover opened directly in a fresh tab.
describe("recoveryCodeInputValue", () => {
  it("keeps what was typed before the core is ready, then formats it", async () => {
    expect(() => normalizeBase32("a")).toThrow("crypto is not ready")

    const typed = "abcd efgh ijkl mnoo"
    let shown = ""
    expect(() => {
      shown = recoveryCodeInputValue(typed, false)
    }).not.toThrow()
    expect(shown).toBe(typed)

    await ensureSodiumReady()
    shown = recoveryCodeInputValue(shown, true)
    expect(shown).toBe("ABCD-EFGH-1JK1-MN00")
    expect(recoveryCodeInputValue(shown + "x", true)).toBe(
      "ABCD-EFGH-1JK1-MN00-X"
    )
  })

  it("stops at the length of a recovery code", async () => {
    await ensureSodiumReady()
    expect(recoveryCodeInputValue("A".repeat(40), true)).toBe(
      Array(8).fill("AAAA").join("-")
    )
  })
})
