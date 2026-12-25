"use client"

import { Suspense, useCallback, useEffect, useState } from "react"
import { useSearchParams } from "next/navigation"
import { AuthMethodTabs, type AuthMethod } from "@/components/auth-method-tabs"
import type { SignupStage } from "@/components/signup/signup-stage"
import { AuthShell } from "@/components/auth-shell"
import { EmailSignup } from "@/components/signup/email-signup"
import { LogInLink } from "@/components/signup/log-in-link"
import { PrivateSignup } from "@/components/signup/private-signup"
import { Button } from "@/components/ui/button"
import { useRedirectIfAuthenticated } from "@/hooks/use-redirect-if-authenticated"
import { newAccountCode } from "@/lib/account-code"
import { apiFetch } from "@/lib/api"
import { useAppT } from "@/lib/app-i18n"
import { safeAuthReturn } from "@/lib/auth-return"
import { heldLinkInvitation } from "@/lib/pending-link-invitation"
import { createSignupPuzzle } from "@/lib/signup-puzzle"

interface SignupOptions {
  email: boolean
  code: boolean
}

type OptionsState = SignupOptions | "loading" | "failed"

function SignupPageContent() {
  const searchParams = useSearchParams()
  const [authReturn] = useState(() => safeAuthReturn(searchParams.get("next")))
  const beginInteractiveAuth = useRedirectIfAuthenticated(authReturn)
  const t = useAppT()
  const [options, setOptions] = useState<OptionsState>("loading")
  // An emailed invitation can only be accepted by the address it was sent to,
  // so someone arriving from one starts on the kind of account that has one.
  // A link takes either kind, so it leaves the usual choice alone.
  const [chosen, setChosen] = useState<AuthMethod>(
    authReturn === "/invitations/accept" && heldLinkInvitation() === null
      ? "email"
      : "private"
  )
  const [code, setCode] = useState<string | null>(null)
  const [codeFailed, setCodeFailed] = useState(false)
  // Kept after `code` is dropped, so forgetting a used code never makes the
  // effect below produce another one.
  const [codeUsed, setCodeUsed] = useState(false)
  const [puzzle] = useState(() => createSignupPuzzle())
  const [stage, setStage] = useState<SignupStage>("choosing")

  const loadOptions = useCallback(() => {
    return apiFetch<SignupOptions>("/auth/signup-options").then(
      setOptions,
      () => setOptions("failed")
    )
  }, [])

  useEffect(() => {
    void loadOptions()
  }, [loadOptions])

  const open = typeof options === "object" ? options : null
  const method: AuthMethod | null =
    open === null || (!open.email && !open.code)
      ? null
      : !open.code
        ? "email"
        : !open.email
          ? "private"
          : chosen

  const showsPrivate = method === "private"
  useEffect(() => {
    if (!showsPrivate || codeUsed || code !== null || codeFailed) return
    let cancelled = false
    newAccountCode().then(
      (made) => {
        if (!cancelled) setCode(made)
      },
      () => {
        if (!cancelled) setCodeFailed(true)
      }
    )
    return () => {
      cancelled = true
    }
  }, [showsPrivate, code, codeUsed, codeFailed])

  // The search runs while the person saves the code, so that by the time they
  // have, there is usually nothing left to wait for.
  const wantsPuzzle = showsPrivate && code !== null
  useEffect(() => {
    if (wantsPuzzle) puzzle.start()
  }, [puzzle, wantsPuzzle])
  useEffect(() => () => puzzle.stop(), [puzzle])

  const forget = useCallback(() => {
    setCodeUsed(true)
    setCode(null)
  }, [])

  if (options === "failed" || codeFailed) {
    return (
      <AuthShell>
        <p role="alert" className="text-sm text-muted-foreground">
          {t("auth.signup.optionsFailed")}
        </p>
        <Button
          className="mt-4"
          variant="outline"
          onClick={() => {
            setCodeFailed(false)
            setOptions("loading")
            void loadOptions()
          }}
        >
          {t("common.tryAgain")}
        </Button>
      </AuthShell>
    )
  }
  if (options === "loading") return <SignupFallback />
  if (method === null) {
    return (
      <AuthShell>
        <p role="status" className="text-center text-sm text-muted-foreground">
          {t("auth.signup.closed")}
        </p>
        <LogInLink authReturn={authReturn} />
      </AuthShell>
    )
  }

  const panels = [
    {
      method: "private" as const,
      label: t("auth.methods.private"),
      content: (
        <PrivateSignup
          draft={{ code, puzzle, forget }}
          onStageChange={setStage}
          authReturn={authReturn}
          beginInteractiveAuth={beginInteractiveAuth}
        />
      ),
    },
    {
      method: "email" as const,
      label: t("auth.methods.email"),
      content: (
        <EmailSignup
          onStageChange={setStage}
          authReturn={authReturn}
          beginInteractiveAuth={beginInteractiveAuth}
        />
      ),
    },
  ]

  return (
    <AuthShell>
      <AuthMethodTabs
        value={method}
        onChange={setChosen}
        disabled={stage === "busy" || (showsPrivate && code === null)}
        listHidden={stage === "chosen" || !options.email || !options.code}
        options={panels}
      />
    </AuthShell>
  )
}

function SignupFallback() {
  const t = useAppT()
  return (
    <AuthShell>
      <p role="status" className="text-sm text-muted-foreground">
        {t("auth.signup.loading")}
      </p>
    </AuthShell>
  )
}

export default function SignupPage() {
  return (
    <Suspense fallback={<SignupFallback />}>
      <SignupPageContent />
    </Suspense>
  )
}
