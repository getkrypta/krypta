"use client"

import { useState } from "react"
import { HugeiconsIcon } from "@hugeicons/react"
import {
  CheckmarkCircle02Icon,
  UnavailableIcon,
} from "@hugeicons/core-free-icons"
import { CredentialInput } from "@/components/credential-input"
import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { toast } from "@/components/ui/toast"
import { blockForm, unblockForm } from "@/lib/admin"
import { ApiClientError } from "@/lib/api"
import { useAppT } from "@/lib/app-i18n"
import { useAuthStore } from "@/lib/auth-store"
import { formIdFromLink, withoutFragment } from "@/lib/form-takedown"
import { requestReauthenticationReceipt } from "@/lib/vault-access"

type Action = "block" | "unblock"

/** Stops one form, or lets it run again, from a link someone reported. */
export function FormTakedown() {
  const t = useAppT()
  const [link, setLink] = useState("")
  const [action, setAction] = useState<Action>("block")
  const [open, setOpen] = useState(false)
  const [password, setPassword] = useState("")
  const [pending, setPending] = useState(false)
  const formId = formIdFromLink(link)

  function changeOpen(next: boolean): void {
    if (pending) return
    setOpen(next)
    if (!next) setPassword("")
  }

  function ask(next: Action): void {
    setAction(next)
    setOpen(true)
  }

  async function confirm(): Promise<void> {
    if (formId === null) return
    setPending(true)
    let proved = false
    try {
      const email = useAuthStore.getState().email
      if (email === null) throw new Error("no authenticated session")
      // A receipt is spent by one request, so every action asks for its own.
      const receipt = await requestReauthenticationReceipt({
        kind: "password",
        email,
        password,
      })
      proved = true
      if (action === "block") await blockForm(formId, receipt)
      else await unblockForm(formId, receipt)
      setOpen(false)
      setLink("")
      toast.add({
        title:
          action === "block"
            ? t("admin.forms.blocked")
            : t("admin.forms.unblocked"),
        type: "success",
      })
    } catch (error) {
      const missing =
        error instanceof ApiClientError && error.code === "not_found"
      toast.add({
        title: !proved
          ? t("admin.actions.verifyFailed")
          : missing
            ? t("admin.forms.notFound")
            : t("admin.forms.failed"),
        description: missing ? undefined : t("admin.accounts.tryAgain"),
        type: "error",
      })
    } finally {
      setPassword("")
      setPending(false)
    }
  }

  return (
    <section>
      <h1 className="font-heading text-2xl font-medium tracking-[-0.01em]">
        {t("admin.forms.title")}
      </h1>
      <p className="mt-1 max-w-prose text-sm text-muted-foreground">
        {t("admin.forms.body")}
      </p>

      <div className="mt-8 rounded-xl border border-border p-4">
        <label className="grid gap-1.5 text-sm font-medium">
          {t("admin.forms.linkLabel")}
          <Input
            dir="ltr"
            value={link}
            // Reduced to the id at once, so the key in a pasted link is
            // neither shown nor held.
            onChange={(event) =>
              setLink(
                formIdFromLink(event.target.value) ??
                  withoutFragment(event.target.value)
              )
            }
            autoComplete="off"
            spellCheck={false}
            aria-describedby="form-takedown-hint"
          />
        </label>
        <p
          id="form-takedown-hint"
          aria-live="polite"
          className="mt-1.5 text-xs text-muted-foreground"
        >
          {link.trim() !== "" && formId === null
            ? t("admin.forms.linkInvalid")
            : t("admin.forms.linkHint")}
        </p>
        <div className="mt-4 flex flex-wrap gap-2">
          <Button
            variant="destructive"
            size="sm"
            disabled={formId === null}
            onClick={() => ask("block")}
          >
            <HugeiconsIcon
              icon={UnavailableIcon}
              size={14}
              data-icon="inline-start"
            />
            {t("admin.forms.block")}
          </Button>
          <Button
            variant="outline"
            size="sm"
            disabled={formId === null}
            onClick={() => ask("unblock")}
          >
            <HugeiconsIcon
              icon={CheckmarkCircle02Icon}
              size={14}
              data-icon="inline-start"
            />
            {t("admin.forms.unblock")}
          </Button>
        </div>
      </div>

      <Dialog open={open} onOpenChange={changeOpen}>
        <DialogContent>
          <form
            className="contents"
            onSubmit={(event) => {
              event.preventDefault()
              void confirm()
            }}
          >
            <DialogHeader>
              <DialogTitle>
                {action === "block"
                  ? t("admin.forms.blockQuestion")
                  : t("admin.forms.unblockQuestion")}
              </DialogTitle>
              <DialogDescription>
                {action === "block"
                  ? t("admin.forms.blockBody")
                  : t("admin.forms.unblockBody")}
              </DialogDescription>
            </DialogHeader>
            <p className="text-xs break-all text-muted-foreground">
              <code dir="ltr">{formId}</code>
            </p>
            <label className="grid gap-1.5 text-sm font-medium">
              {t("common.password")}
              <CredentialInput
                type="password"
                value={password}
                onChange={(event) => setPassword(event.target.value)}
                autoComplete="current-password"
                disabled={pending}
              />
            </label>
            <DialogFooter>
              <DialogClose
                render={<Button type="button" variant="outline" size="sm" />}
              >
                {t("common.cancel")}
              </DialogClose>
              <Button
                type="submit"
                variant={action === "block" ? "destructive" : "default"}
                size="sm"
                disabled={pending || password.length === 0}
              >
                {pending
                  ? t("common.saving")
                  : action === "block"
                    ? t("admin.forms.block")
                    : t("admin.forms.unblock")}
              </Button>
            </DialogFooter>
          </form>
        </DialogContent>
      </Dialog>
    </section>
  )
}
