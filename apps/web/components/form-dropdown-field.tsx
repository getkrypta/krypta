"use client"

import type { Question } from "@krypta/crypto"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { useFormPortalContainer } from "@/components/form-theme-surface"
import { useFormT } from "@/lib/form-i18n"
import { distinctOptions } from "@/lib/question-options"

/*
 * A dropdown question, drawn with the app's Select rather than the browser's
 * own list, which ignores the form's colours and fonts and looks different on
 * every system. The list opens inside the form surface, so it keeps the
 * form's theme and direction; `.form-theme-popup` in globals.css maps the
 * popup tokens onto the form's card.
 */
export function FormDropdownField({
  question,
  value,
  onChange,
}: {
  question: Question
  value: string | undefined
  onChange: (value: string) => void
}) {
  const t = useFormT()
  const container = useFormPortalContainer()
  return (
    <Select
      value={value ? value : null}
      onValueChange={(next) => onChange(typeof next === "string" ? next : "")}
      required={question.required}
    >
      <SelectTrigger
        id={question.id}
        className="w-full data-[size=default]:h-auto form-theme-input form-theme-text"
      >
        <SelectValue
          dir="auto"
          placeholder={t("selectOption")}
          className="whitespace-normal"
        />
      </SelectTrigger>
      <SelectContent
        container={container}
        alignItemWithTrigger={false}
        className="form-theme-popup"
      >
        {distinctOptions(question.options).map((option) => (
          <SelectItem key={option} value={option} className="form-theme-text">
            <span dir="auto" className="whitespace-normal">
              {option}
            </span>
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  )
}
