"use client"

import { useState, type ReactNode } from "react"
import { HugeiconsIcon } from "@hugeicons/react"
import {
  CheckmarkCircle02Icon,
  Copy01Icon,
  Download01Icon,
} from "@hugeicons/core-free-icons"
import { Button } from "@/components/ui/button"
import { CredentialInput } from "@/components/credential-input"
import { NoticePanel } from "@/components/notice-panel"
import { toast } from "@/components/ui/toast"
import { accountCodeFileText, confirmsAccountCode } from "@/lib/account-code"
import { useAppLanguage, useAppT } from "@/lib/app-i18n"

interface AccountCodeCardProps {
  code: string
  title: string
  confirmLabel: string
  busyLabel: string
  busy: boolean
  /** What went wrong with the last attempt, or what is taking so long. */
  status: { text: string; error: boolean } | null
  /** Called only once the end of the code has been typed back. */
  onConfirm: () => void
  /** Sits between the heading and the code, for the signup tabs. */
  children?: ReactNode
}

/**
 * Shows an account code the one time it is shown, and lets the person go on
 * only after typing its last four characters: a checkbox is ticked by reflex,
 * and an unsaved code costs the whole account.
 */
export function AccountCodeCard({
  code,
  title,
  confirmLabel,
  busyLabel,
  busy,
  status,
  onConfirm,
  children,
}: AccountCodeCardProps) {
  const t = useAppT()
  const language = useAppLanguage()
  const [ending, setEnding] = useState("")
  const [mismatch, setMismatch] = useState(false)

  async function copyCode() {
    try {
      await navigator.clipboard.writeText(code)
      toast.add({ title: t("accountCode.copied"), type: "success" })
    } catch {
      toast.add({
        title: t("common.copyFailed"),
        description: t("accountCode.copyFailedHint"),
        type: "error",
      })
    }
  }

  function downloadCode() {
    const url = URL.createObjectURL(
      new Blob([accountCodeFileText(code, t, language)], {
        type: "text/plain;charset=utf-8",
      })
    )
    const link = document.createElement("a")
    link.href = url
    link.download = "krypta-account-code.txt"
    link.click()
    // On the next tick: some browsers read the blob after the click returns.
    window.setTimeout(() => URL.revokeObjectURL(url), 0)
  }

  function handleSubmit(event: React.FormEvent) {
    event.preventDefault()
    if (busy) return
    if (!confirmsAccountCode(code, ending)) {
      setMismatch(true)
      return
    }
    onConfirm()
  }

  const message = mismatch
    ? { text: t("accountCode.lastFourWrong"), error: true }
    : status

  return (
    <form onSubmit={handleSubmit} className="flex flex-col gap-4">
      <div>
        <h1 className="font-heading text-2xl font-medium tracking-[-0.01em]">
          {title}
        </h1>
        <p className="mt-1.5 text-sm text-muted-foreground">
          {t("accountCode.body")}
        </p>
      </div>
      {children}

      <code
        dir="ltr"
        data-testid="account-code"
        className="block rounded-lg border border-primary/25 bg-primary/[0.04] p-4 text-center font-mono text-sm leading-6 tracking-wide break-words select-all"
      >
        {code}
      </code>
      {/* What a password manager reads when it offers to save this form. It
          has no name, so no submit can carry it anywhere. */}
      <input
        type="password"
        autoComplete="new-password"
        value={code}
        readOnly
        tabIndex={-1}
        aria-hidden
        className="sr-only"
      />

      <div className="flex gap-2">
        <Button
          type="button"
          variant="outline"
          size="sm"
          className="flex-1"
          onClick={copyCode}
        >
          <HugeiconsIcon icon={Copy01Icon} size={14} data-icon="inline-start" />
          {t("common.copy")}
        </Button>
        <Button
          type="button"
          variant="outline"
          size="sm"
          className="flex-1"
          onClick={downloadCode}
        >
          <HugeiconsIcon
            icon={Download01Icon}
            size={14}
            data-icon="inline-start"
          />
          {t("auth.recoveryCard.download")}
        </Button>
      </div>

      <NoticePanel title={t("accountCode.warningTitle")}>
        {t("accountCode.warning")}
      </NoticePanel>

      <label className="flex flex-col gap-2 text-sm">
        <span>{t("accountCode.lastFour")}</span>
        <CredentialInput
          required
          autoComplete="off"
          autoCapitalize="characters"
          autoCorrect="off"
          spellCheck={false}
          maxLength={8}
          value={ending}
          aria-invalid={mismatch}
          onChange={(event) => {
            setEnding(event.target.value)
            setMismatch(false)
          }}
          className="max-w-32 font-mono tracking-widest uppercase"
        />
      </label>

      <p
        aria-live="polite"
        className={`text-sm empty:hidden ${
          message?.error ? "text-destructive" : "text-muted-foreground"
        }`}
      >
        {message?.text}
      </p>
      <Button type="submit" disabled={busy}>
        <HugeiconsIcon
          icon={CheckmarkCircle02Icon}
          size={16}
          data-icon="inline-start"
        />
        {busy ? busyLabel : confirmLabel}
      </Button>
    </form>
  )
}
