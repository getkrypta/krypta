"use client"

import { Suspense, useEffect, useState } from "react"
import { useRouter, useSearchParams } from "next/navigation"
import { HugeiconsIcon } from "@hugeicons/react"
import {
  FingerPrintIcon,
  SquareUnlock01Icon,
} from "@hugeicons/core-free-icons"
import { apiFetch, ApiClientError } from "@/lib/api"
import { AccountSharingKeyError } from "@/lib/account-sharing-key"
import { safeAuthReturn } from "@/lib/auth-return"
import {
  getPendingAccountKey,
  useAuthStore,
  type AccountType,
} from "@/lib/auth-store"
import { AccountCodeFormatError } from "@/lib/account-code"
import { isPasskeyPromptDismissed } from "@/lib/identity-error"
import {
  unlockVaultWithCode,
  unlockVaultWithPasskey,
  unlockVaultWithPassword,
} from "@/lib/vault-access"
import { usePasskeySupported } from "@/hooks/use-passkey-supported"
import { ensureSodiumReady } from "@/lib/sodium-ready"
import { Button } from "@/components/ui/button"
import { CredentialInput } from "@/components/credential-input"
import { useAppT } from "@/lib/app-i18n"
import { AuthShell } from "@/components/auth-shell"
import { VaultRetryForm } from "@/components/vault-retry-form"

function UnlockPageContent() {
  const router = useRouter()
  const t = useAppT()
  const searchParams = useSearchParams()
  const [authReturn] = useState(() => safeAuthReturn(searchParams.get("next")))
  const [vaultRetryRequested] = useState(
    () => searchParams.get("vault") === "retry"
  )
  const accountType = useAuthStore((s) => s.accountType)
  const isPrivate = accountType === "code"
  const passkeySupported = usePasskeySupported()
  const [secret, setSecret] = useState("")
  const [error, setError] = useState<string | null>(null)
  const [loading, setLoading] = useState(false)
  const [vaultRetryUserId, setVaultRetryUserId] = useState<string | null>(
    null
  )
  // Why the password or code is being asked for again. A flag rather than a stored
  // message so the effect that sets it needs no translator (and so does not
  // re-run, refetching the session, when the language changes).
  const [vaultNotice, setVaultNotice] = useState(false)
  const setSession = useAuthStore((s) => s.setSession)
  // Starts loading the crypto core while the person types, so sign-in does not
  // wait for the download and compile after the button is pressed. Submitting
  // awaits it again, which also retries a load that failed here.
  useEffect(() => {
    ensureSodiumReady().catch(() => {})
  }, [])

  useEffect(() => {
    apiFetch<{
      user_id: string
      email: string | null
      account_type: AccountType
      instance_admin: boolean
      totp_enabled: boolean
      second_factor_verified: boolean
    }>("/auth/me")
      .then((me) => {
        setSession({
          userId: me.user_id,
          email: me.email,
          accountType: me.account_type,
          instanceAdmin: me.instance_admin,
          totpEnabled: me.totp_enabled,
          totpVerified: me.second_factor_verified,
        })
        if (vaultRetryRequested) {
          if (getPendingAccountKey(me.user_id) !== null) {
            setVaultRetryUserId(me.user_id)
          }
          setVaultNotice(true)
        }
      })
      .catch(() => {
        router.replace(
          authReturn === "/invitations/accept"
            ? "/login?next=%2Finvitations%2Faccept"
            : "/login"
        )
      })
  }, [authReturn, router, setSession, vaultRetryRequested])

  async function unlock(kind: "typed" | "passkey") {
    setError(null)
    setVaultNotice(false)
    setLoading(true)
    try {
      if (kind === "passkey") await unlockVaultWithPasskey()
      else if (isPrivate) await unlockVaultWithCode(secret)
      else await unlockVaultWithPassword(secret)
      router.replace(authReturn)
    } catch (err) {
      if (kind === "passkey" && isPasskeyPromptDismissed(err)) return
      const { userId } = useAuthStore.getState()
      if (
        err instanceof AccountSharingKeyError &&
        userId !== null &&
        getPendingAccountKey(userId) !== null
      ) {
        setVaultRetryUserId(userId)
        return
      }
      setError(unlockError(err, kind))
    } finally {
      setLoading(false)
    }
  }

  function unlockError(err: unknown, kind: "typed" | "passkey"): string {
    if (err instanceof AccountSharingKeyError) {
      return t("common.vaultInitFailed")
    }
    if (err instanceof AccountCodeFormatError) {
      return t("accountCode.incomplete")
    }
    if (err instanceof ApiClientError && err.code === "rate_limited") {
      return t("common.tooManyWait")
    }
    if (kind === "passkey") {
      return err instanceof ApiClientError && err.code === "not_found"
        ? t("identity.noPasskey")
        : t("auth.unlock.passkeyFailed")
    }
    if (err instanceof ApiClientError && err.code === "unauthorized") {
      return isPrivate
        ? t("auth.unlock.incorrectCode")
        : t("auth.unlock.incorrectPassword")
    }
    return t("auth.unlock.unlockFailed")
  }

  const secretLabel = isPrivate
    ? t("accountCode.label")
    : t("common.password")
  const shownError = error ?? (vaultNotice ? t("common.vaultInitFailed") : null)

  if (vaultRetryUserId !== null) {
    return (
      <AuthShell>
        <VaultRetryForm
          title={t("auth.login.finishUnlocking")}
          userId={vaultRetryUserId}
          onReady={() => router.replace(authReturn)}
        />
      </AuthShell>
    )
  }

  // Which secret to ask for depends on the kind of account.
  if (accountType === null) return <UnlockFallback />

  return (
    <AuthShell>
      <form
        onSubmit={(event) => {
          event.preventDefault()
          void unlock("typed")
        }}
        className="flex flex-col gap-4">
        <div className="mb-2">
          <h1 className="font-heading text-2xl font-medium tracking-[-0.01em]">
            {t("auth.unlock.title")}
          </h1>
          <p className="mt-1.5 text-sm text-muted-foreground">
            {isPrivate ? t("auth.unlock.bodyPrivate") : t("auth.unlock.body")}
          </p>
        </div>
        <CredentialInput
          type="password"
          required
          autoComplete="current-password"
          placeholder={secretLabel}
          aria-label={secretLabel}
          value={secret}
          onChange={(e) => setSecret(e.target.value)}
        />
        <p
          className={`text-sm text-destructive transition-opacity duration-150 ease-out ${
            shownError ? "opacity-100" : "h-0 opacity-0"
          }`}
          aria-live="polite"
        >
          {shownError}
        </p>
        <Button
          type="submit"
          disabled={loading}
          className="transition-transform duration-150 ease-out active:scale-[0.97]"
        >
          {!loading && (
            <HugeiconsIcon
              icon={SquareUnlock01Icon}
              size={16}
              data-icon="inline-start"
            />
          )}
          {loading ? t("auth.unlock.submitting") : t("auth.unlock.submit")}
        </Button>
        {isPrivate && passkeySupported && (
          <Button
            type="button"
            variant="outline"
            disabled={loading}
            onClick={() => void unlock("passkey")}
          >
            <HugeiconsIcon
              icon={FingerPrintIcon}
              size={16}
              data-icon="inline-start"
            />
            {t("identity.usePasskey")}
          </Button>
        )}
      </form>
    </AuthShell>
  )
}

function UnlockFallback() {
  const t = useAppT()
  return (
    <AuthShell>
      <p role="status" className="text-sm text-muted-foreground">
        {t("auth.unlock.loading")}
      </p>
    </AuthShell>
  )
}

export default function UnlockPage() {
  return (
    <Suspense fallback={<UnlockFallback />}>
      <UnlockPageContent />
    </Suspense>
  )
}
