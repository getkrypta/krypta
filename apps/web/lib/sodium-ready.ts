"use client"
import { ensureCryptoReady } from "@krypta/crypto"

/**
 * Readies the crypto core (the Rust client core, compiled to WebAssembly)
 * before any synchronous crypto call. The core caches its own instantiation,
 * so every caller shares one.
 */
export function ensureSodiumReady(): Promise<void> {
  return ensureCryptoReady()
}
