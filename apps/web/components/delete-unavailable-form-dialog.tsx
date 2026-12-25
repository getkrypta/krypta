"use client"

import { useState } from "react"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import { useAppT } from "@/lib/app-i18n"

/**
 * Deleting a form this account cannot open. Its settings page, where a form is
 * otherwise deleted, does not load, and the form keeps taking answers its owner
 * cannot read. A collaborator's grant may still open it, so the text says to
 * have them export first.
 */
export function DeleteUnavailableFormDialog({
  open,
  onOpenChange,
  onDelete,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  onDelete: () => Promise<void>
}) {
  const t = useAppT()
  const [confirmation, setConfirmation] = useState("")
  const [deleting, setDeleting] = useState(false)
  const [failed, setFailed] = useState(false)

  function changeOpen(next: boolean) {
    if (deleting) return
    setConfirmation("")
    setFailed(false)
    onOpenChange(next)
  }

  async function submit() {
    if (confirmation !== "DELETE" || deleting) return
    setDeleting(true)
    setFailed(false)
    try {
      await onDelete()
      setConfirmation("")
    } catch {
      setFailed(true)
    } finally {
      setDeleting(false)
    }
  }

  return (
    <Dialog open={open} onOpenChange={changeOpen}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t("dashboard.deleteUnavailableTitle")}</DialogTitle>
          <DialogDescription>
            {t("dashboard.deleteUnavailableBody")}
          </DialogDescription>
        </DialogHeader>
        <form
          onSubmit={(event) => {
            event.preventDefault()
            void submit()
          }}
          className="grid gap-3"
        >
          <p className="text-sm text-muted-foreground">
            {t("formSettings.dangerBody")}
          </p>
          <Input
            dir="ltr"
            aria-label={t("formSettings.typeDelete")}
            value={confirmation}
            onChange={(event) => setConfirmation(event.target.value)}
            autoComplete="off"
            disabled={deleting}
          />
          {failed ? (
            <p className="text-sm text-destructive" aria-live="polite">
              {t("formSettings.deleteFailed")}
            </p>
          ) : null}
          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={deleting}
              onClick={() => changeOpen(false)}
            >
              {t("common.cancel")}
            </Button>
            <Button
              type="submit"
              variant="destructive"
              size="sm"
              disabled={confirmation !== "DELETE" || deleting}
            >
              {deleting
                ? t("formSettings.deleting")
                : t("formSettings.deleteForm")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
