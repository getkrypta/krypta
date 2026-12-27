"use client"

import Link from "next/link"
import { useAppT } from "@/lib/app-i18n"
import type { SafeAuthReturn } from "@/lib/auth-return"

interface LogInLinkProps {
  authReturn: SafeAuthReturn
  /** Opens the login page on the email field; it opens on the code otherwise. */
  withEmail?: boolean
}

export function LogInLink({ authReturn, withEmail = false }: LogInLinkProps) {
  const t = useAppT()
  const query = new URLSearchParams()
  if (authReturn === "/invitations/accept") query.set("next", authReturn)
  if (withEmail) query.set("with", "email")
  const search = query.toString()
  return (
    <p className="mt-4 text-center text-sm text-muted-foreground">
      {t("auth.signup.haveAccount")}{" "}
      <Link
        href={search === "" ? "/login" : `/login?${search}`}
        className="text-foreground underline underline-offset-4 hover:no-underline"
      >
        {t("auth.signup.logIn")}
      </Link>
    </p>
  )
}
