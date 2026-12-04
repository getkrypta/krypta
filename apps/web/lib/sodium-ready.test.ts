import { describe, expect, it } from "vitest"
import { generateSealKeyPair, sealBox, unsealBox } from "@krypta/crypto"
import { ensureSodiumReady } from "./sodium-ready"

function base64UrlLength(value: string): number {
  return Buffer.from(value, "base64url").length
}

describe("ensureSodiumReady", () => {
  it("readies the crypto the app seals with", async () => {
    await ensureSodiumReady()
    const pair = generateSealKeyPair()
    expect(base64UrlLength(pair.publicKey)).toBe(1216)
    expect(unsealBox(sealBox("قهوة", pair.publicKey), pair.privateKey)).toBe(
      "قهوة"
    )
  })
})
