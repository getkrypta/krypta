import { useState } from "react"
import { useAuthStore, type AccountType } from "@/lib/auth-store"
import type { IdentityProof } from "@/lib/vault-access"

export interface IdentityProofField {
  /** Null while the account's kind is still being read. */
  accountType: AccountType | null
  secret: string
  setSecret: (value: string) => void
  /** Whether the field holds something that could be sent. */
  ready: boolean
  /** The proof typed into the field, for the kind of account signed in. */
  typedProof: () => IdentityProof | null
}

/**
 * The password or account code a settings panel asks for before a change. One
 * hook, so no panel has to remember that a private account has no password.
 */
export function useIdentityProof(): IdentityProofField {
  const accountType = useAuthStore((state) => state.accountType)
  const email = useAuthStore((state) => state.email)
  const [secret, setSecret] = useState("")

  function typedProof(): IdentityProof | null {
    if (accountType === "code") return { kind: "code", code: secret }
    if (accountType === "email" && email !== null) {
      return { kind: "password", email, password: secret }
    }
    return null
  }

  return {
    accountType,
    secret,
    setSecret,
    ready: secret !== "" && typedProof() !== null,
    typedProof,
  }
}
