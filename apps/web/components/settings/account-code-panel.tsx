"use client"

import { useState } from "react"
import { HugeiconsIcon } from "@hugeicons/react"
import { RefreshIcon } from "@hugeicons/core-free-icons"
import { AccountCodeCard } from "@/components/account-code-card"
import { IdentityField, PasskeyProofButton } from "@/components/identity-proof"
import { NoticePanel } from "@/components/notice-panel"
import { Button } from "@/components/ui/button"
import { toast } from "@/components/ui/toast"
import { useIdentityProof } from "@/hooks/use-identity-proof"
import { newAccountCode } from "@/lib/account-code"
import { useAppLanguage, useAppT } from "@/lib/app-i18n"
import { useAuthStore } from "@/lib/auth-store"
import {
  beginCodeReplacement,
  type CodeReplacement,
} from "@/lib/code-replacement"
import {
  describeIdentityError,
  isPasskeyPromptDismissed,
} from "@/lib/identity-error"
import type { IdentityProof } from "@/lib/vault-access"

interface AccountCodePanelProps {
  /** Null while the list is loading, when nothing is claimed either way. */
  passkeyCount: number | null
}

interface NewCode {
  code: string
  proofKind: IdentityProof["kind"]
  replacement: CodeReplacement
}

export function AccountCodePanel({ passkeyCount }: AccountCodePanelProps) {
  const t = useAppT()
  const language = useAppLanguage()
  const accountKey = useAuthStore((state) => state.accountKey)
  const userId = useAuthStore((state) => state.userId)
  const totpEnabled = useAuthStore((state) => state.totpEnabled)
  const totpVerified = useAuthStore((state) => state.totpVerified)
  const setSession = useAuthStore((state) => state.setSession)
  const identity = useIdentityProof()
  const [proving, setProving] = useState(false)
  const [busy, setBusy] = useState(false)
  const [uncertain, setUncertain] = useState(false)
  const [justReplaced, setJustReplaced] = useState(false)
  const [newCode, setNewCode] = useState<NewCode | null>(null)

  // The server refuses this too. Saying so first keeps someone from saving a
  // code that was never going to be accepted.
  const needsSecondFactor = totpEnabled === true && totpVerified === false

  function reportFailure(err: unknown, kind: IdentityProof["kind"]) {
    if (isPasskeyPromptDismissed(err)) return
    toast.add({
      title: t("account.code.failed"),
      description: describeIdentityError(err, kind, t, language),
      type: "error",
    })
  }

  async function prove(proof: IdentityProof | null) {
    if (proof === null) return
    setBusy(true)
    try {
      const replacement = await beginCodeReplacement(proof)
      const code = await newAccountCode()
      identity.setSecret("")
      setUncertain(false)
      setJustReplaced(false)
      setNewCode({ code, proofKind: proof.kind, replacement })
    } catch (err) {
      reportFailure(err, proof.kind)
    } finally {
      setBusy(false)
    }
  }

  async function replace() {
    if (newCode === null || accountKey === null || userId === null) return
    setBusy(true)
    try {
      const outcome = await newCode.replacement.submit(newCode.code, accountKey)
      if (outcome.status === "uncertain") {
        setUncertain(true)
        return
      }
      setNewCode(null)
      setProving(false)
      if (outcome.status === "refused") {
        toast.add({
          title: t("account.code.failed"),
          description:
            outcome.error.code === "second_factor_required"
              ? t("account.code.secondFactor")
              : t("account.code.failedBody"),
          type: "error",
        })
        return
      }
      setSession({ userId, wrappedAccountKey: outcome.wrappedAccountKey })
      setJustReplaced(true)
      toast.add({ title: t("account.code.replaced"), type: "success" })
    } catch (err) {
      reportFailure(err, newCode.proofKind)
    } finally {
      setBusy(false)
    }
  }

  if (newCode !== null) {
    return (
      <div className="max-w-md">
        <AccountCodeCard
          code={newCode.code}
          title={t("accountCode.newTitle")}
          confirmLabel={t("account.code.start")}
          busyLabel={t("account.code.replacing")}
          busy={busy}
          status={
            uncertain
              ? { text: t("account.code.uncertainBody"), error: true }
              : null
          }
          onConfirm={replace}
        />
        {!uncertain && (
          <Button
            type="button"
            variant="ghost"
            className="mt-2 w-full"
            disabled={busy}
            onClick={() => setNewCode(null)}
          >
            {t("common.cancel")}
          </Button>
        )}
      </div>
    )
  }

  return (
    <div className="flex flex-col items-start gap-4">
      <p className="max-w-prose text-sm text-muted-foreground">
        {t("account.code.intro")}
      </p>
      {justReplaced && (
        <NoticePanel title={t("account.code.replacedBody")}>
          {passkeyCount !== null && passkeyCount > 0
            ? t("account.code.checkPasskeys")
            : null}
        </NoticePanel>
      )}
      {passkeyCount === 0 && (
        <NoticePanel title={t("account.code.noPasskeyTitle")}>
          {t("account.code.noPasskey")}
        </NoticePanel>
      )}
      {needsSecondFactor ? (
        <p className="text-sm text-muted-foreground">
          {t("account.code.secondFactor")}
        </p>
      ) : proving ? (
        <form
          className="flex w-full flex-col items-start gap-3"
          onSubmit={(event) => {
            event.preventDefault()
            void prove(identity.typedProof())
          }}
        >
          <p className="max-w-prose text-sm text-muted-foreground">
            {t("account.code.proveBody")}
          </p>
          <IdentityField
            field={identity}
            autoFocus
            passwordLabel={t("common.yourPassword")}
            codeLabel={t("account.code.proveLabel")}
            className="max-w-72"
          />
          <div className="flex flex-wrap gap-2">
            <Button type="submit" size="sm" disabled={busy || !identity.ready}>
              {busy ? t("common.verifying") : t("common.verify")}
            </Button>
            <PasskeyProofButton
              field={identity}
              disabled={busy}
              onClick={() => void prove({ kind: "passkey" })}
            />
            <Button
              type="button"
              variant="ghost"
              size="sm"
              disabled={busy}
              onClick={() => {
                setProving(false)
                identity.setSecret("")
              }}
            >
              {t("common.cancel")}
            </Button>
          </div>
        </form>
      ) : (
        <Button
          size="sm"
          variant="outline"
          disabled={accountKey === null}
          onClick={() => setProving(true)}
        >
          <HugeiconsIcon icon={RefreshIcon} size={16} data-icon="inline-start" />
          {t("account.code.start")}
        </Button>
      )}
    </div>
  )
}
