"use client"

import { useState } from "react"
import { HugeiconsIcon } from "@hugeicons/react"
import { RotateClockwiseIcon } from "@hugeicons/core-free-icons"
import { Button } from "@/components/ui/button"
import { useAppT } from "@/lib/app-i18n"
import { retryPendingVault } from "@/lib/vault-access"

interface VaultRetryFormProps {
  title: string
  userId: string
  onReady: () => void
}

/** The account exists and is signed in; only opening its vault failed. */
export function VaultRetryForm({
  title,
  userId,
  onReady,
}: VaultRetryFormProps) {
  const t = useAppT()
  const [loading, setLoading] = useState(false)

  async function handleSubmit(event: React.FormEvent) {
    event.preventDefault()
    setLoading(true)
    try {
      await retryPendingVault(userId)
      onReady()
    } catch {
      // The message below already says what is wrong and what to do.
    } finally {
      setLoading(false)
    }
  }

  return (
    <form onSubmit={handleSubmit} className="flex flex-col gap-4">
      <div className="mb-2">
        <h1 className="font-heading text-2xl font-medium tracking-[-0.01em]">
          {title}
        </h1>
        <p
          className="mt-1.5 text-sm text-muted-foreground"
          aria-live="polite"
        >
          {t("common.vaultInitFailed")}
        </p>
      </div>
      <Button type="submit" disabled={loading}>
        <HugeiconsIcon
          icon={RotateClockwiseIcon}
          size={16}
          data-icon="inline-start"
        />
        {loading ? t("common.tryingAgain") : t("common.tryAgain")}
      </Button>
    </form>
  )
}
