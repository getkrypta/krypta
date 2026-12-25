"use client"

import { useState } from "react"
import { HugeiconsIcon } from "@hugeicons/react"
import { Delete02Icon } from "@hugeicons/core-free-icons"
import { IdentityField, PasskeyProofButton } from "@/components/identity-proof"
import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog"
import { useIdentityProof } from "@/hooks/use-identity-proof"
import { deleteOwnAccount, describeDeletionError } from "@/lib/account-deletion"
import { useAppLanguage, useAppT } from "@/lib/app-i18n"
import { isPasskeyPromptDismissed } from "@/lib/identity-error"
import {
  requestReauthenticationReceipt,
  type IdentityProof,
} from "@/lib/vault-access"

interface DeleteAccountPanelProps {
  /** Clears what this browser holds and leaves, once the account is gone. */
  onDeleted: () => Promise<void>
}

export function DeleteAccountPanel({ onDeleted }: DeleteAccountPanelProps) {
  const t = useAppT()
  const language = useAppLanguage()
  const identity = useIdentityProof()
  const [open, setOpen] = useState(false)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)

  function changeOpen(next: boolean) {
    if (busy) return
    setOpen(next)
    setError(null)
    identity.setSecret("")
  }

  async function handleDelete(proof: IdentityProof | null) {
    if (proof === null) return
    setBusy(true)
    setError(null)
    try {
      await deleteOwnAccount(await requestReauthenticationReceipt(proof))
    } catch (err) {
      if (!isPasskeyPromptDismissed(err)) {
        setError(describeDeletionError(err, proof.kind, t, language))
      }
      setBusy(false)
      return
    }
    await onDeleted()
  }

  return (
    <>
      <p className="mt-1 max-w-prose text-sm text-muted-foreground">
        {t("account.delete.body")}
      </p>
      <Dialog open={open} onOpenChange={changeOpen}>
        <DialogTrigger
          render={<Button variant="destructive" size="sm" className="mt-4" />}
        >
          <HugeiconsIcon
            icon={Delete02Icon}
            size={16}
            data-icon="inline-start"
          />
          {t("account.delete.start")}
        </DialogTrigger>
        <DialogContent>
          <form
            className="contents"
            onSubmit={(event) => {
              event.preventDefault()
              void handleDelete(identity.typedProof())
            }}
          >
            <DialogHeader>
              <DialogTitle>{t("account.delete.question")}</DialogTitle>
              <DialogDescription>{t("account.delete.body")}</DialogDescription>
            </DialogHeader>
            <IdentityField
              field={identity}
              passwordLabel={t("account.delete.passwordLabel")}
              codeLabel={t("account.delete.codeLabel")}
            />
            <p
              role="alert"
              className="text-sm text-destructive empty:hidden"
            >
              {error}
            </p>
            <DialogFooter>
              <PasskeyProofButton
                field={identity}
                disabled={busy}
                onClick={() => void handleDelete({ kind: "passkey" })}
              />
              <Button
                type="submit"
                variant="destructive"
                size="sm"
                disabled={busy || !identity.ready}
              >
                {busy
                  ? t("account.delete.deleting")
                  : t("account.delete.confirm")}
              </Button>
            </DialogFooter>
          </form>
        </DialogContent>
      </Dialog>
    </>
  )
}
