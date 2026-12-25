"use client"

import {
  deriveCodeUnlockKey,
  deriveCodeVerifier,
  generateAccountCode,
  generateAccountKey,
  normalizeAccountCode,
  normalizeBase32,
  wrapAccountKey,
} from "@krypta/crypto"
import { apiFetch, ApiClientError } from "./api"
import type { AppLanguage } from "./app-locale"
import type { AppTranslator } from "./app-translator"
import type { SignupPuzzle } from "./signup-puzzle"
import { ensureSodiumReady } from "./sodium-ready"

/**
 * The account code of a private account, in the browser.
 *
 * The code is the whole login and the only thing that opens the account key,
 * so nothing here puts it in a request, a URL, storage or an error. The API
 * sees the verifier, which opens nothing.
 */

const ACCOUNT_CODE_CHARS = 32
const CONFIRMATION_CHARS = 4

/** How often a rejected puzzle is solved again before giving up. */
const REGISTRATION_ATTEMPTS = 3

/** What was typed is not a whole account code. Carries no part of it. */
export class AccountCodeFormatError extends Error {
  constructor() {
    super("not a complete account code")
    this.name = "AccountCodeFormatError"
  }
}

/** The code as the derivations expect it, however it was typed. */
export function parseAccountCode(typed: string): string {
  if (normalizeBase32(typed).length !== ACCOUNT_CODE_CHARS) {
    throw new AccountCodeFormatError()
  }
  try {
    return normalizeAccountCode(typed)
  } catch {
    throw new AccountCodeFormatError()
  }
}

/** Whether the typed characters are the end of the code. */
export function confirmsAccountCode(code: string, typed: string): boolean {
  const end = normalizeBase32(typed)
  return (
    end.length === CONFIRMATION_CHARS && normalizeBase32(code).endsWith(end)
  )
}

export async function newAccountCode(): Promise<string> {
  await ensureSodiumReady()
  return generateAccountCode()
}

/** The text of the downloaded file; see `recoveryFileText` for the BOM. */
export function accountCodeFileText(
  code: string,
  t: AppTranslator,
  language: AppLanguage
): string {
  return (
    (language === "en" ? "" : "\uFEFF") +
    `${t("accountCode.fileTitle")}\n\n` +
    `${code}\n\n` +
    t("accountCode.fileBody")
  )
}

interface SignedInWire {
  user_id: string
  wrapped_account_key: string
}

export type SignInWire =
  | SignedInWire
  | { totp_required: true; pending_token: string }

export interface OpenedCode {
  /** Finds the account and proves the code. Safe to send. */
  verifier: string
  /** Opens the account key. Stays in this browser. */
  unlockKey: string
}

export async function openAccountCode(typed: string): Promise<OpenedCode> {
  await ensureSodiumReady()
  const code = parseAccountCode(typed)
  return {
    verifier: deriveCodeVerifier(code),
    unlockKey: deriveCodeUnlockKey(code),
  }
}

export function loginWithCodeVerifier(
  verifier: string
): Promise<SignInWire> {
  return apiFetch<SignInWire>("/auth/code/login", {
    method: "POST",
    body: JSON.stringify({ code_verifier: verifier }),
  })
}

export interface CreatedCodeAccount extends OpenedCode {
  userId: string
  wrappedAccountKey: string
}

/**
 * Creates the account behind a code the person has saved.
 *
 * The server spends a puzzle before it checks anything else, so every failure
 * needs a new one, always with the same code. A 400 can also mean the account
 * already exists because an earlier answer was lost on the way back; the code
 * itself settles that, since only this browser and its owner have seen it.
 */
export async function createCodeAccount(
  code: string,
  puzzle: SignupPuzzle
): Promise<CreatedCodeAccount> {
  const opened = await openAccountCode(code)
  const wrappedAccountKey = wrapAccountKey(
    generateAccountKey(),
    opened.unlockKey
  )

  for (let attempt = 1; ; attempt += 1) {
    const { challenge, answer } = await puzzle.solved()
    puzzle.discard()
    try {
      const account = await apiFetch<SignedInWire>("/auth/code/register", {
        method: "POST",
        body: JSON.stringify({
          challenge,
          answer,
          code_verifier: opened.verifier,
          wrapped_account_key: wrappedAccountKey,
        }),
      })
      return {
        ...opened,
        userId: account.user_id,
        wrappedAccountKey: account.wrapped_account_key,
      }
    } catch (error) {
      if (!(error instanceof ApiClientError)) throw error
      if (error.code === "puzzle_rejected" && attempt < REGISTRATION_ATTEMPTS) {
        continue
      }
      if (error.code === "bad_request") {
        const existing = await loginWithCodeVerifier(opened.verifier).catch(
          () => null
        )
        if (existing !== null && "user_id" in existing) {
          return {
            ...opened,
            userId: existing.user_id,
            wrappedAccountKey: existing.wrapped_account_key,
          }
        }
      }
      throw error
    }
  }
}

/**
 * Makes `newCode` the account's code. The account key is re-wrapped, never
 * replaced, so every form stays readable. The server ends every other session
 * and answers with a new cookie for this one.
 */
export async function replaceAccountCode(input: {
  reauthenticationReceipt: string
  newCode: string
  accountKey: string
}): Promise<{ wrappedAccountKey: string }> {
  const { verifier, unlockKey } = await openAccountCode(input.newCode)
  const replaced = await apiFetch<SignedInWire>("/auth/code/replace", {
    method: "POST",
    body: JSON.stringify({
      reauthentication_receipt: input.reauthenticationReceipt,
      code_verifier: verifier,
      wrapped_account_key: wrapAccountKey(input.accountKey, unlockKey),
    }),
  })
  return { wrappedAccountKey: replaced.wrapped_account_key }
}
