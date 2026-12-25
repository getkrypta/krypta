"use client"

import { createContext, useContext, type ReactNode } from "react"

const OperatorContact = createContext<string | null>(null)

/**
 * Hands the operator's address from a server layout to client pages. It is
 * read from the environment at request time (`lib/legal.ts`), which a client
 * component cannot do. Null when the operator has not set one.
 */
export function OperatorContactProvider({
  email,
  children,
}: {
  email: string | null
  children: ReactNode
}) {
  return <OperatorContact value={email}>{children}</OperatorContact>
}

export function useOperatorContact(): string | null {
  return useContext(OperatorContact)
}
