"use client"

import { useEffect, useState, type ReactNode } from "react"
import { useRouter } from "next/navigation"
import { HugeiconsIcon } from "@hugeicons/react"
import { FingerPrintIcon } from "@hugeicons/core-free-icons"
import { AccountCodeCard } from "@/components/account-code-card"
import { AuthShell } from "@/components/auth-shell"
import { LogInLink } from "@/components/signup/log-in-link"
import { Button } from "@/components/ui/button"
import { toast } from "@/components/ui/toast"
import { VaultRetryForm } from "@/components/vault-retry-form"
import { usePasskeySupported } from "@/hooks/use-passkey-supported"
import { createCodeAccount } from "@/lib/account-code"
import { AccountSharingKeyError } from "@/lib/account-sharing-key"
import { ApiClientError } from "@/lib/api"
import { useAppLanguage, useAppT } from "@/lib/app-i18n"
import { describeApiError } from "@/lib/api-error-text"
import type { SafeAuthReturn } from "@/lib/auth-return"
import { useAuthStore } from "@/lib/auth-store"
import {
  describeIdentityError,
  isPasskeyPromptDismissed,
} from "@/lib/identity-error"
import { enrollPasskey } from "@/lib/passkey"
import type { SignupPuzzle } from "@/lib/signup-puzzle"
import {
  bootstrapVaultWithUnlockKey,
  requestReauthenticationReceipt,
} from "@/lib/vault-access"

/** A code and the puzzle being solved behind it. The page owns both, so
 * looking at the other tab does not throw away a code already saved. */
export interface PrivateSignupDraft {
  code: string | null
  puzzle: SignupPuzzle
  /** Drops the code once the account exists. */
  forget: () => void
}

interface PrivateSignupProps {
  draft: PrivateSignupDraft
  /** The choice between kinds of account, frozen while one is being made. */
  renderTabs: (disabled: boolean) => ReactNode
  authReturn: SafeAuthReturn
  beginInteractiveAuth: () => void
}

type Step = "code" | "vault-retry" | "passkey"

/** How long creating may take before the page says what it is waiting for. */
const EXPLAIN_WAIT_AFTER_MS = 1500

export function PrivateSignup({
  draft,
  renderTabs,
  authReturn,
  beginInteractiveAuth,
}: PrivateSignupProps) {
  const router = useRouter()
  const t = useAppT()
  const language = useAppLanguage()
  const passkeySupported = usePasskeySupported()
  const [step, setStep] = useState<Step>("code")
  const [creating, setCreating] = useState(false)
  const [slow, setSlow] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [userId, setUserId] = useState<string | null>(null)
  // Enough to prove the account for a passkey, and useless for opening it.
  const [codeVerifier, setCodeVerifier] = useState<string | null>(null)

  useEffect(() => {
    if (!creating) return
    const timer = window.setTimeout(() => setSlow(true), EXPLAIN_WAIT_AFTER_MS)
    return () => window.clearTimeout(timer)
  }, [creating])

  function finish() {
    if (passkeySupported) setStep("passkey")
    else router.replace(authReturn)
  }

  async function handleCreate() {
    if (draft.code === null) return
    beginInteractiveAuth()
    setError(null)
    setSlow(false)
    setCreating(true)
    try {
      const account = await createCodeAccount(draft.code, draft.puzzle)
      // From here the account exists, so nothing below may create another.
      setCodeVerifier(account.verifier)
      setUserId(account.userId)
      try {
        await bootstrapVaultWithUnlockKey(
          account.userId,
          null,
          account.unlockKey,
          account.wrappedAccountKey
        )
      } catch {
        setStep("vault-retry")
        return
      } finally {
        draft.forget()
      }
      finish()
    } catch (err) {
      setError(creationError(err))
    } finally {
      setCreating(false)
    }
  }

  function creationError(err: unknown): string {
    if (err instanceof ApiClientError) {
      if (err.code === "rate_limited") return t("auth.signup.tooManySignups")
      if (err.code === "code_accounts_disabled") {
        return describeApiError(err, t, language)
      }
    }
    return t("auth.signup.createFailed")
  }

  if (step === "vault-retry" && userId !== null) {
    return (
      <AuthShell>
        <VaultRetryForm
          title={t("auth.signup.vaultRetryTitle")}
          userId={userId}
          onReady={finish}
        />
      </AuthShell>
    )
  }

  if (step === "passkey") {
    return (
      <AuthShell>
        <PasskeyOffer
          codeVerifier={codeVerifier}
          onDone={() => router.replace(authReturn)}
        />
      </AuthShell>
    )
  }

  if (draft.code === null) {
    return (
      <AuthShell>
        {renderTabs(true)}
        <p role="status" className="mt-6 text-sm text-muted-foreground">
          {userId === null
            ? t("auth.signup.preparing")
            : t("auth.signup.creating")}
        </p>
      </AuthShell>
    )
  }

  const tabs = renderTabs(creating)
  return (
    <AuthShell>
      {tabs !== null && <div className="mb-6">{tabs}</div>}
      <AccountCodeCard
        code={draft.code}
        title={t("accountCode.title")}
        confirmLabel={t("auth.signup.create")}
        busyLabel={t("auth.signup.creating")}
        busy={creating}
        status={
          error !== null
            ? { text: error, error: true }
            : creating && slow
              ? { text: t("auth.signup.puzzleNote"), error: false }
              : null
        }
        onConfirm={handleCreate}
      />
      <p className="mt-4 text-center text-xs text-muted-foreground">
        {t("auth.signup.unusedNote")}
      </p>
      <LogInLink authReturn={authReturn} withCode />
    </AuthShell>
  )
}

interface PasskeyOfferProps {
  codeVerifier: string | null
  onDone: () => void
}

function PasskeyOffer({ codeVerifier, onDone }: PasskeyOfferProps) {
  const t = useAppT()
  const language = useAppLanguage()
  const accountKey = useAuthStore((state) => state.accountKey)
  const [busy, setBusy] = useState(false)

  async function handleAdd() {
    setBusy(true)
    try {
      if (codeVerifier === null || accountKey === null) {
        throw new AccountSharingKeyError()
      }
      const receipt = await requestReauthenticationReceipt({
        kind: "code_verifier",
        codeVerifier,
      })
      await enrollPasskey(
        accountKey,
        t("account.passkeys.defaultName"),
        receipt
      )
      toast.add({ title: t("account.passkeys.added"), type: "success" })
      onDone()
    } catch (err) {
      if (!isPasskeyPromptDismissed(err)) {
        toast.add({
          title: t("account.passkeys.addFailed"),
          description: describeIdentityError(
            err,
            "code_verifier",
            t,
            language
          ),
          type: "error",
        })
      }
    } finally {
      setBusy(false)
    }
  }

  return (
    <div className="flex flex-col gap-4">
      <div className="mb-2">
        <h1 className="font-heading text-2xl font-medium tracking-[-0.01em]">
          {t("auth.signup.passkeyTitle")}
        </h1>
        <p className="mt-1.5 text-sm text-muted-foreground">
          {t("auth.signup.passkeyBody")}
        </p>
      </div>
      <Button type="button" onClick={handleAdd} disabled={busy}>
        <HugeiconsIcon
          icon={FingerPrintIcon}
          size={16}
          data-icon="inline-start"
        />
        {busy ? t("account.passkeys.waiting") : t("account.passkeys.add")}
      </Button>
      <Button type="button" variant="ghost" onClick={onDone} disabled={busy}>
        {t("auth.signup.passkeySkip")}
      </Button>
    </div>
  )
}
