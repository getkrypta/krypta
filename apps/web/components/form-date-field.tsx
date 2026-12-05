"use client"

import { useState } from "react"
import dynamic from "next/dynamic"
import type { Question } from "@krypta/crypto"
import { HugeiconsIcon } from "@hugeicons/react"
import { Calendar03Icon } from "@hugeicons/core-free-icons"
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover"
import { useFormPortalContainer } from "@/components/form-theme-surface"
import { useFormLanguage, useFormT } from "@/lib/form-i18n"
import {
  displayDateAnswer,
  formatDateAnswer,
  parseDateAnswer,
} from "@/lib/form-date-answer"
import { cn } from "@/lib/utils"

/*
 * The calendar is most of this field's weight (the date picker library and
 * its date functions), and most forms have no date question, so it loads the
 * first time a date field is opened. The placeholder holds the popover at
 * the calendar's size while it arrives.
 */
const FormDateCalendar = dynamic(
  () => import("@/components/form-date-calendar").then((m) => m.FormDateCalendar),
  { ssr: false, loading: () => <div className="h-72 w-[17.5rem]" /> }
)

/*
 * A date question, drawn with the form's own calendar rather than the
 * browser's picker, which ignores the form's theme and differs on every
 * system. The answer is still the `YYYY-MM-DD` string the native input wrote
 * (lib/form-date-answer.ts).
 */
export function FormDateField({
  question,
  value,
  onChange,
}: {
  question: Question
  value: string | undefined
  onChange: (value: string) => void
}) {
  const t = useFormT()
  const language = useFormLanguage()
  const container = useFormPortalContainer()
  const [open, setOpen] = useState(false)
  // A restored draft that is not a calendar day shows as unanswered.
  const date = parseDateAnswer(value)
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger
        id={question.id}
        className={cn(
          "flex w-full items-center justify-between gap-2 rounded-lg border border-input bg-transparent text-start outline-none transition-colors focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50",
          "form-theme-input form-theme-text",
          !date && "text-muted-foreground"
        )}
      >
        <span>{date ? displayDateAnswer(date, language) : t("pickDate")}</span>
        <HugeiconsIcon
          icon={Calendar03Icon}
          strokeWidth={2}
          className="size-4 shrink-0 text-muted-foreground"
        />
      </PopoverTrigger>
      <PopoverContent
        container={container}
        align="start"
        className="form-theme-popup w-auto p-3"
      >
        <FormDateCalendar
          selected={date}
          onSelect={(picked) => {
            onChange(picked ? formatDateAnswer(picked) : "")
            if (picked) setOpen(false)
          }}
          language={language}
        />
        {date && !question.required && (
          <button
            type="button"
            onClick={() => {
              onChange("")
              setOpen(false)
            }}
            className="mt-2 w-full rounded-md py-1.5 text-sm text-muted-foreground hover:bg-muted hover:text-foreground"
          >
            {t("clearDate")}
          </button>
        )}
      </PopoverContent>
    </Popover>
  )
}
