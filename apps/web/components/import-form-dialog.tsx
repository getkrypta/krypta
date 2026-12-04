"use client"

import { useEffect, useRef, useState, type DragEvent } from "react"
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
  const [dragging, setDragging] = useState(false)

  // A file dropped beside the zone would otherwise be opened by the browser
  // in place of this page, throwing away the form being built. While the
  // dialog is open, a drop anywhere but the zone does nothing.
  useEffect(() => {
    if (!open) return
    const ignore = (event: globalThis.DragEvent) => event.preventDefault()
    window.addEventListener("dragover", ignore)
    window.addEventListener("drop", ignore)
    return () => {
      window.removeEventListener("dragover", ignore)
      window.removeEventListener("drop", ignore)
    }
  }, [open])

  function handleDrop(event: DragEvent<HTMLButtonElement>) {
    event.preventDefault()
    setDragging(false)
    const file = event.dataTransfer.files[0]
    if (file && !busy) void handleFile(file)
  }

  function handleOpenChange(next: boolean) {
    setOpen(next)
    if (!next) {
      readRef.current += 1
      setBusy(false)
      setDragging(false)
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
        <button
          type="button"
          disabled={busy}
          data-dragging={dragging || undefined}
          onClick={() => inputRef.current?.click()}
          onDragEnter={(event) => {
            event.preventDefault()
            setDragging(true)
          }}
          onDragOver={(event) => {
            event.preventDefault()
            event.dataTransfer.dropEffect = "copy"
          }}
          onDragLeave={(event) => {
            // Leaving for a child is not leaving the zone.
            if (!event.currentTarget.contains(event.relatedTarget as Node))
              setDragging(false)
          }}
          onDrop={handleDrop}
          className="flex w-full flex-col items-center justify-center gap-2 rounded-xl border border-dashed border-border px-6 py-10 text-center transition-colors duration-150 ease-out outline-none hover:bg-muted/40 focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50 disabled:cursor-progress data-dragging:border-primary data-dragging:bg-primary/5"
        >
          <HugeiconsIcon
            icon={busy ? Loading03Icon : FileImportIcon}
            size={24}
            aria-hidden="true"
            className={
              busy
                ? "animate-spin text-muted-foreground"
                : "text-muted-foreground"
            }
          />
          <span className="font-medium">
            {busy
              ? t("formImport.reading")
              : dragging
                ? t("formImport.dropActive")
                : t("formImport.dropTitle")}
          </span>
          <span className="text-sm text-muted-foreground">
            {t("formImport.dropHint")}
          </span>
        </button>
        <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
          <Button
            variant="link"
            className="px-0"
            nativeButton={false}
            render={
              <Link href="/docs/markdown" target="_blank" rel="noopener" />
            }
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
