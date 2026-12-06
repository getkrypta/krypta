"use client"

import { useState } from "react"
import { Switch } from "@/components/ui/switch"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { useAppT } from "@/lib/app-i18n"
import { MIN_FORM_PASSWORD_LENGTH } from "@/lib/form-lock"

interface FormPasswordRowProps {
  locked: boolean
  /** null removes the password. Rejects when the save failed. */
  onChange: (password: string | null) => Promise<void>
}

/*
 * "Require a password", in the Availability group. Turning it on asks for the
 * password before anything is saved, so a form is never locked with nothing
 * to unlock it. The password is shown as typed: it is a shared phrase the
 * owner is about to send to people, not their own secret, and a typo here
 * would lock everyone out.
 */
export function FormPasswordRow({ locked, onChange }: FormPasswordRowProps) {
  const t = useAppT()
  const [editing, setEditing] = useState(false)
  const [password, setPassword] = useState("")
  const [saving, setSaving] = useState(false)
  const [failed, setFailed] = useState(false)

  const tooShort = password.length < MIN_FORM_PASSWORD_LENGTH

  function startEditing() {
    setPassword("")
    setFailed(false)
    setEditing(true)
  }

  async function save(next: string | null) {
    setSaving(true)
    setFailed(false)
    try {
      await onChange(next)
      setEditing(false)
      setPassword("")
    } catch {
      setFailed(true)
    } finally {
      setSaving(false)
    }
  }

  function handleSwitch(checked: boolean) {
    if (checked) {
      startEditing()
    } else if (locked) {
      void save(null)
    } else {
      setEditing(false)
    }
  }

  return (
    <div className="p-4">
      <div className="flex items-start justify-between gap-5">
        <div className="min-w-0">
          <p className="text-sm font-medium">{t("formSettings.password")}</p>
          <p className="mt-1 text-sm leading-relaxed text-muted-foreground">
            {locked
              ? t("formSettings.passwordOnBody")
              : t("formSettings.passwordBody")}
          </p>
        </div>
        <div className="mt-0.5 shrink-0">
          <Switch
            aria-label={t("formSettings.password")}
            checked={locked || editing}
            disabled={saving}
            onCheckedChange={handleSwitch}
          />
        </div>
      </div>

      {editing ? (
        <form
          className="mt-3 flex flex-col gap-2 sm:flex-row sm:items-start"
          onSubmit={(event) => {
            event.preventDefault()
            if (!tooShort && !saving) void save(password)
          }}
        >
          <div className="sm:max-w-64 sm:flex-1">
            <Input
              aria-label={t("formSettings.passwordField")}
              placeholder={t("formSettings.passwordPlaceholder")}
              autoComplete="off"
              spellCheck={false}
              autoFocus
              value={password}
              onChange={(event) => setPassword(event.target.value)}
            />
            <p className="mt-1.5 text-xs text-muted-foreground">
              {t("formSettings.passwordHint", {
                min: MIN_FORM_PASSWORD_LENGTH,
              })}
            </p>
          </div>
          <div className="flex gap-2">
            <Button type="submit" disabled={tooShort || saving}>
              {t("formSettings.passwordSave")}
            </Button>
            <Button
              type="button"
              variant="ghost"
              disabled={saving}
              onClick={() => setEditing(false)}
            >
              {t("common.cancel")}
            </Button>
          </div>
        </form>
      ) : (
        locked && (
          <Button
            type="button"
            variant="outline"
            size="sm"
            className="mt-3"
            disabled={saving}
            onClick={startEditing}
          >
            {t("formSettings.passwordChange")}
          </Button>
        )
      )}

      {failed && (
        <p role="alert" className="mt-2 text-sm text-destructive">
          {t("formSettings.passwordFailed")}
        </p>
      )}
    </div>
  )
}
