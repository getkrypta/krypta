"use client"

import { useState } from "react"
import type { FormTheme } from "@krypta/crypto"
import { HugeiconsIcon } from "@hugeicons/react"
import { LockPasswordIcon } from "@hugeicons/core-free-icons"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/spinner"
import { FormThemeSurface } from "@/components/form-theme-surface"
import { ApiClientError } from "@/lib/api"
import { unlockForm } from "@/lib/form-lock"
import { useFormT } from "@/lib/form-i18n"
import type { FormRenderMode } from "@/lib/form-theme"

type LockError = "lockWrong" | "lockRateLimited" | "lockFailed"

interface FormLockScreenProps {
  formId: string
  theme: FormTheme
  mode: FormRenderMode
  /** The pass ran out while the respondent was filling the form in. */
  expired?: boolean
  onUnlocked: () => void
  /** The form was taken down while this screen was open. */
  onUnavailable: (error: ApiClientError) => void
}

/**
 * A password-locked form's first screen, in the form's own theme and language
 * (both came with the locked answer, encrypted under the link key). The
 * password is turned into a check value here and never sent.
 */
export function FormLockScreen({ theme, mode, ...props }: FormLockScreenProps) {
  return (
    <FormThemeSurface
      theme={theme}
      mode={mode}
      className="flex min-h-svh flex-col items-center justify-center px-4"
    >
      <LockCard {...props} />
    </FormThemeSurface>
  )
}

function LockCard({
  formId,
  expired = false,
  onUnlocked,
  onUnavailable,
}: Omit<FormLockScreenProps, "theme" | "mode">) {
  // Inside the surface, so it reads the form's language from it.
  const t = useFormT()
  const [password, setPassword] = useState("")
  const [checking, setChecking] = useState(false)
  const [error, setError] = useState<LockError | null>(null)

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault()
    if (password.length === 0 || checking) return
    setChecking(true)
    setError(null)
    try {
      await unlockForm(formId, password)
      onUnlocked()
    } catch (err) {
      if (err instanceof ApiClientError && err.code === "form_unavailable") {
        onUnavailable(err)
        return
      }
      if (err instanceof ApiClientError && err.code === "form_locked") {
        setError("lockWrong")
      } else if (err instanceof ApiClientError && err.code === "rate_limited") {
        setError("lockRateLimited")
      } else {
        setError("lockFailed")
      }
      setChecking(false)
    }
  }

  return (
    <form
      onSubmit={handleSubmit}
      className="w-full max-w-md rounded-2xl border border-border bg-card p-8"
    >
      <span className="form-theme-accent-text mx-auto flex size-10 items-center justify-center rounded-full bg-[color-mix(in_oklab,var(--form-accent)_12%,transparent)]">
        <HugeiconsIcon icon={LockPasswordIcon} size={20} strokeWidth={1.8} />
      </span>
      {/*
       * The question font, not the header font: a header face is often a
       * display family with one regular weight, which turns a short prompt
       * like this one thin. The question font is the form's reading face.
       */}
      <h1 className="form-theme-question mt-5 text-center font-semibold text-balance">
        {t("lockTitle")}
      </h1>
      <p className="form-theme-text mt-2 text-center text-pretty text-muted-foreground">
        {expired ? t("lockExpired") : t("lockHint")}
      </p>
      <label
        htmlFor="form-password"
        className="form-theme-text mt-6 block text-sm font-medium"
      >
        {t("lockPassword")}
      </label>
      <Input
        id="form-password"
        type="password"
        autoComplete="off"
        autoFocus
        required
        value={password}
        aria-invalid={error === "lockWrong" || undefined}
        aria-describedby={error ? "form-password-error" : undefined}
        onChange={(e) => setPassword(e.target.value)}
        className="form-theme-input form-theme-text mt-2"
      />
      {error && (
        <p
          id="form-password-error"
          role="alert"
          className="form-theme-text mt-2 text-sm text-destructive"
        >
          {t(error)}
        </p>
      )}
      <button
        type="submit"
        disabled={checking || password.length === 0}
        className="form-theme-button form-theme-accent-bg mt-6 inline-flex h-10 w-full items-center justify-center gap-2 rounded-full px-5 text-sm font-medium disabled:opacity-60"
      >
        {checking && <Spinner className="size-4" />}
        {checking ? t("lockChecking") : t("lockSubmit")}
      </button>
    </form>
  )
}
