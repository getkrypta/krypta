"use client"

import Link from "next/link"
import { useState } from "react"
import { AccountCodeCard } from "@/components/account-code-card"
import { CredentialInput } from "@/components/credential-input"
import { IdentityField } from "@/components/identity-proof"
import { NoticePanel } from "@/components/notice-panel"
import { Button } from "@/components/ui/button"
import { toast } from "@/components/ui/toast"
import { useIdentityProof } from "@/hooks/use-identity-proof"
import { newAccountCode } from "@/lib/account-code"
import {
  describeConversionError,
  finishConversion,
  startConversion,
} from "@/lib/account-conversion"
import { ApiClientError } from "@/lib/api"
import { useAppLanguage, useAppT } from "@/lib/app-i18n"
import { useAuthStore } from "@/lib/auth-store"

type Step = "explain" | "prove" | "save" | "confirm"

interface ConvertAccountPanelProps {
  /** Converted, but only a sign-in with the new code opens the account. */
  onSignedOut: () => Promise<void>
  /** Converted and still signed in. This panel leaves the screen with it. */
  onConverted: () => void
}

/**
 * Makes an email account private. That the old address can outlive this is
 * read before the first button, with the full list on /security, and nothing changes until the mailed code is entered at the
 * very end, after the new account code has been saved.
 */
export function ConvertAccountPanel({
  onSignedOut,
  onConverted,
}: ConvertAccountPanelProps) {
  const t = useAppT()
  const language = useAppLanguage()
  const email = useAuthStore((state) => state.email)
  const userId = useAuthStore((state) => state.userId)
  const accountKey = useAuthStore((state) => state.accountKey)
  const isAdmin = useAuthStore((state) => state.instanceAdmin === true)
  const totpWanted = useAuthStore(
    (state) => state.totpEnabled === true && state.totpVerified !== true
  )
  const setSession = useAuthStore((state) => state.setSession)
  const identity = useIdentityProof()
  const [step, setStep] = useState<Step>("explain")
  // The server's word outranks what this page last heard about two-factor.
  const [totpDemanded, setTotpDemanded] = useState(false)
  const [totpCode, setTotpCode] = useState("")
  // Kept when starting again, so nobody is left with two saved codes.
  const [newCode, setNewCode] = useState<string | null>(null)
  const [emailCode, setEmailCode] = useState("")
  const [busy, setBusy] = useState(false)
  const [uncertain, setUncertain] = useState(false)
  const [error, setError] = useState<string | null>(null)

  const asksTotp = totpWanted || totpDemanded

  function goTo(next: Step) {
    setStep(next)
    setError(null)
    setEmailCode("")
    setTotpCode("")
    identity.setSecret("")
  }

  async function prove(event: React.FormEvent) {
    event.preventDefault()
    if (busy || email === null) return
    setBusy(true)
    setError(null)
    try {
      const code = newCode ?? (await newAccountCode())
      await startConversion({
        email,
        password: identity.secret,
        totpCode: asksTotp ? totpCode.trim() : null,
      })
      setNewCode(code)
      goTo("save")
    } catch (err) {
      if (
        err instanceof ApiClientError &&
        err.code === "second_factor_required"
      ) {
        setTotpDemanded(true)
      }
      setError(describeConversionError(err, t, language))
    } finally {
      setBusy(false)
    }
  }

  async function convert(event: React.FormEvent) {
    event.preventDefault()
    if (busy || newCode === null || accountKey === null || userId === null) {
      return
    }
    setBusy(true)
    setError(null)
    try {
      const outcome = await finishConversion({
        emailCode: emailCode.trim(),
        newCode,
        accountKey,
        mayBeConverted: uncertain,
      })
      switch (outcome.status) {
        case "uncertain":
          setUncertain(true)
          setError(t("account.convert.uncertain"))
          return
        case "refused":
          setUncertain(false)
          setError(describeConversionError(outcome.error, t, language))
          return
        case "converted_signed_out":
          await onSignedOut()
          return
        case "converted":
          toast.add({ title: t("account.convert.done"), type: "success" })
          onConverted()
          // The account is another kind from here on, so the settings page
          // takes this panel, and the code in it, off the screen.
          setSession({
            userId,
            email: null,
            accountType: "code",
            wrappedAccountKey: outcome.wrappedAccountKey,
            ...(asksTotp ? { totpVerified: true } : {}),
          })
      }
    } catch {
      setError(t("common.somethingWrong"))
    } finally {
      setBusy(false)
    }
  }

  const alert = (
    <p role="alert" className="text-sm text-destructive empty:hidden">
      {error}
    </p>
  )

  if (step === "save" && newCode !== null) {
    return (
      <div className="max-w-md">
        <AccountCodeCard
          code={newCode}
          title={t("accountCode.newTitle")}
          confirmLabel={t("common.continue")}
          busyLabel={t("common.continue")}
          busy={false}
          status={null}
          onConfirm={() => goTo("confirm")}
        >
          <p className="text-sm text-muted-foreground">
            {t("account.convert.saveHint")}
          </p>
        </AccountCodeCard>
        <Button
          type="button"
          variant="ghost"
          className="mt-2 w-full"
          onClick={() => goTo("explain")}
        >
          {t("common.cancel")}
        </Button>
      </div>
    )
  }

  if (step === "confirm") {
    return (
      <form onSubmit={convert} className="flex flex-col items-start gap-3">
        <p className="max-w-prose text-sm text-muted-foreground">
          {t.rich("account.convert.emailSent", {
            account: email ?? "",
            name: (chunks) => (
              <bdi dir="ltr" className="font-medium text-foreground">
                {chunks}
              </bdi>
            ),
          })}
        </p>
        <p className="max-w-prose text-sm text-muted-foreground">
          {t("account.convert.alsoEnds")}
        </p>
        <CredentialInput
          required
          autoFocus
          inputMode="numeric"
          autoComplete="one-time-code"
          placeholder="123456"
          aria-label={t("account.convert.emailCodeLabel")}
          className="max-w-40"
          value={emailCode}
          onChange={(event) => setEmailCode(event.target.value)}
        />
        {alert}
        <div className="flex flex-wrap gap-2">
          <Button
            type="submit"
            variant="destructive"
            size="sm"
            disabled={busy || emailCode.trim() === ""}
          >
            {busy ? t("account.convert.working") : t("account.convert.confirm")}
          </Button>
          {!uncertain && (
            <>
              <Button
                type="button"
                variant="outline"
                size="sm"
                disabled={busy}
                onClick={() => goTo("prove")}
              >
                {t("account.convert.newEmailCode")}
              </Button>
              <Button
                type="button"
                variant="ghost"
                size="sm"
                disabled={busy}
                onClick={() => goTo("explain")}
              >
                {t("common.cancel")}
              </Button>
            </>
          )}
        </div>
      </form>
    )
  }

  if (step === "prove") {
    return (
      <form onSubmit={prove} className="flex flex-col items-start gap-3">
        <p className="max-w-prose text-sm text-muted-foreground">
          {asksTotp
            ? t("account.convert.proveBodyTotp")
            : t("account.convert.proveBody")}
        </p>
        <IdentityField
          field={identity}
          autoFocus
          passwordLabel={t("account.convert.passwordLabel")}
          codeLabel={t("accountCode.label")}
          className="max-w-72"
        />
        {asksTotp && (
          <CredentialInput
            required
            autoComplete="one-time-code"
            placeholder="123456"
            aria-label={t("account.convert.totpLabel")}
            className="max-w-40"
            value={totpCode}
            onChange={(event) => setTotpCode(event.target.value)}
          />
        )}
        {alert}
        <div className="flex flex-wrap gap-2">
          <Button
            type="submit"
            size="sm"
            disabled={
              busy || !identity.ready || (asksTotp && totpCode.trim() === "")
            }
          >
            {busy ? t("common.verifying") : t("account.convert.sendCode")}
          </Button>
          <Button
            type="button"
            variant="ghost"
            size="sm"
            disabled={busy}
            onClick={() => goTo("explain")}
          >
            {t("common.cancel")}
          </Button>
        </div>
      </form>
    )
  }

  if (isAdmin) {
    return (
      <p className="max-w-prose text-sm text-muted-foreground">
        {t("account.convert.adminAccount")}
      </p>
    )
  }

  return (
    <div className="flex flex-col items-start gap-4 text-sm">
      <p className="max-w-prose text-muted-foreground">
        {t("account.convert.intro")}
      </p>
      <NoticePanel title={t("account.convert.remainsTitle")}>
        {t.rich("account.convert.remainsBody", {
          link: (chunks) => (
            <Link
              href="/security#making-an-account-private"
              className="text-foreground underline underline-offset-4 hover:no-underline"
            >
              {chunks}
            </Link>
          ),
        })}
      </NoticePanel>
      <Button
        size="sm"
        variant="outline"
        disabled={accountKey === null || email === null}
        onClick={() => goTo("prove")}
      >
        {t("account.convert.start")}
      </Button>
    </div>
  )
}
