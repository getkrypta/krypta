"use client"

import { HugeiconsIcon } from "@hugeicons/react"
import { FingerPrintIcon } from "@hugeicons/core-free-icons"
import { Button } from "@/components/ui/button"
import { CredentialInput } from "@/components/credential-input"
import type { IdentityProofField } from "@/hooks/use-identity-proof"
import { usePasskeySupported } from "@/hooks/use-passkey-supported"
import { useAppT } from "@/lib/app-i18n"

interface IdentityFieldProps {
  field: IdentityProofField
  passwordLabel: string
  codeLabel: string
  className?: string
  autoFocus?: boolean
}

/**
 * The password or account code field. It has no `name`, so a form submitted
 * before the page has hydrated cannot put its value in the address bar.
 */
export function IdentityField({
  field,
  passwordLabel,
  codeLabel,
  className,
  autoFocus,
}: IdentityFieldProps) {
  const t = useAppT()
  const isPrivate = field.accountType === "code"
  return (
    <CredentialInput
      required
      type="password"
      autoComplete="current-password"
      autoFocus={autoFocus}
      disabled={field.accountType === null}
      value={field.secret}
      onChange={(event) => field.setSecret(event.target.value)}
      placeholder={
        isPrivate ? t("accountCode.label") : t("common.yourPassword")
      }
      aria-label={isPrivate ? codeLabel : passwordLabel}
      className={className}
    />
  )
}

interface PasskeyProofButtonProps {
  field: IdentityProofField
  disabled: boolean
  onClick: () => void
  size?: "sm" | "default"
}

/** The other way a private account proves itself, and the only one left to
 * someone who has lost the code. */
export function PasskeyProofButton({
  field,
  disabled,
  onClick,
  size = "sm",
}: PasskeyProofButtonProps) {
  const t = useAppT()
  const supported = usePasskeySupported()
  if (field.accountType !== "code" || !supported) return null
  return (
    <Button
      type="button"
      variant="outline"
      size={size}
      disabled={disabled}
      onClick={onClick}
    >
      <HugeiconsIcon icon={FingerPrintIcon} size={14} data-icon="inline-start" />
      {t("identity.usePasskey")}
    </Button>
  )
}
