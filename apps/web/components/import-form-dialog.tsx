"use client"

import { useRef, useState } from "react"
import Link from "next/link"
import { HugeiconsIcon } from "@hugeicons/react"
import { FileImportIcon, Loading03Icon } from "@hugeicons/core-free-icons"
import { useAppT } from "@/lib/app-i18n"
import { readFormMarkdownFile } from "@/lib/form-markdown-file"
import type { FormStart, ImportProblem } from "@/lib/form-markdown"
import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog"
import { ImportProblems } from "@/components/import-problems"

type Outcome =
  | { kind: "problems"; fileName: string; problems: ImportProblem[] }
  | { kind: "unreadable" }

/*
 * The file is read here, in the browser, and never sent anywhere: no request
 * carries it, its name or its contents, and nothing about it is logged. The
 * only fetch on this path is the font catalogue, a static file inside
 * readFormMarkdownFile. Strict: a file with any problem imports nothing.
 */
export function ImportFormDialog({
  onImport,
  cardClassName,
}: {
  onImport: (form: FormStart) => void
  /** The gallery's card look, so this card matches its neighbours. */
  cardClassName: string
}) {
  const t = useAppT()
  const inputRef = useRef<HTMLInputElement>(null)
  // Bumped on every pick and on close, so a read that finishes late (after
  // another pick, or after the dialog closed) changes nothing.
  const readRef = useRef(0)
  const [open, setOpen] = useState(false)
  const [busy, setBusy] = useState(false)
  const [outcome, setOutcome] = useState<Outcome | null>(null)

  function handleOpenChange(next: boolean) {
    setOpen(next)
    if (!next) {
      readRef.current += 1
      setBusy(false)
    }
  }

  async function handleFile(file: File) {
    const read = ++readRef.current
    setBusy(true)
    setOutcome(null)
    try {
      const result = await readFormMarkdownFile(file)
      if (read !== readRef.current) return
      if (result.ok) {
        setOpen(false)
        onImport(result.form)
      } else {
        setOutcome({
          kind: "problems",
          fileName: file.name,
          problems: result.problems,
        })
      }
    } catch {
      // The file can vanish or lose permission between the pick and the
      // read. Deliberately not logged: the error can carry the file's name.
      if (read === readRef.current) setOutcome({ kind: "unreadable" })
    } finally {
      if (read === readRef.current) setBusy(false)
    }
  }

  return (
    <Dialog
      open={open}
      onOpenChange={handleOpenChange}
      onOpenChangeComplete={(isOpen) => {
        if (!isOpen) setOutcome(null)
      }}
    >
      <DialogTrigger
        render={<button type="button" className={cardClassName} />}
      >
        <HugeiconsIcon icon={FileImportIcon} size={20} aria-hidden="true" />
        <span className="font-medium">{t("templates.import")}</span>
        <span className="text-sm text-muted-foreground">
          {t("templates.importDescription")}
        </span>
      </DialogTrigger>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>{t("formImport.title")}</DialogTitle>
          <DialogDescription>{t("formImport.description")}</DialogDescription>
        </DialogHeader>
        <input
          ref={inputRef}
          type="file"
          accept=".md,.markdown,text/markdown,text/plain"
          className="sr-only"
          tabIndex={-1}
          aria-label={t("formImport.choose")}
          onChange={(event) => {
            const file = event.target.files?.[0]
            // Cleared so the same file, edited, can be chosen again.
            event.target.value = ""
            if (file) void handleFile(file)
          }}
        />
        <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
          <Button
            type="button"
            disabled={busy}
            onClick={() => inputRef.current?.click()}
          >
            {busy && (
              <HugeiconsIcon
                icon={Loading03Icon}
                size={16}
                className="animate-spin"
                data-icon="inline-start"
              />
            )}
            {busy ? t("formImport.reading") : t("formImport.choose")}
          </Button>
          <Button
            variant="link"
            className="px-0"
            nativeButton={false}
            render={<Link href="/dashboard/new/markdown" />}
          >
            {t("formImport.guide")}
          </Button>
          <Button
            variant="link"
            className="px-0"
            nativeButton={false}
            render={<a href="/form-example.md" download />}
          >
            {t("formImport.example")}
          </Button>
        </div>
        {outcome?.kind === "problems" && (
          <ImportProblems
            fileName={outcome.fileName}
            problems={outcome.problems}
          />
        )}
        {outcome?.kind === "unreadable" && (
          <p role="alert" className="text-sm text-destructive">
            {t("formImport.readFailed")}
          </p>
        )}
      </DialogContent>
    </Dialog>
  )
}
