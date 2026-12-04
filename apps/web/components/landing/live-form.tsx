"use client"

import { useState, type FormEvent } from "react"
import { AnimatePresence, motion, useReducedMotion } from "motion/react"
import type { FormTheme, Question } from "@krypta/crypto"
import { HugeiconsIcon } from "@hugeicons/react"
import { ArrowRight02Icon } from "@hugeicons/core-free-icons"
import { Bezel } from "@/components/bezel"
import { Button } from "@/components/ui/button"
import { ClassicFormFields } from "@/components/classic-form-fields"
import { FormQuestionField } from "@/components/form-question-field"
import { FormThemeSurface } from "@/components/form-theme-surface"
import type { AnswerValue } from "@/hooks/use-public-form-answers"
import { useFormT } from "@/lib/form-i18n"
import { DEFAULT_FORM_THEME } from "@/lib/form-theme"
import { useAppLanguage, useAppT } from "@/lib/app-i18n"

/*
 * The landing page's form, drawn the way a respondent sees it, on the default
 * theme and a real form surface, in either layout. Classic is the real
 * ClassicFormFields. Focus is built from the Focus layout's own parts (its
 * nested card, header row, progress bar, question field and button) rather
 * than by mounting FocusFormRenderer, because the renderer listens for letter
 * keys and Enter on the whole window, which on this page would answer the
 * form whenever a visitor typed anywhere else. Nothing here is sent anywhere:
 * a file is only named, and Submit starts again.
 */
export type Kind = Question["type"]
export type Layout = "classic" | "focus"

/*
 * The form's sample questions, one per type, in the app's language: a visitor
 * reading the page in Arabic sees an Arabic form, right to left, with the
 * respondent's own buttons and hints in Arabic too.
 */
export function usePreviewForm() {
  const t = useAppT()
  const options = (group: "reported" | "who" | "office") =>
    (["a", "b", "c"] as const).map((k) => t(`landing.form.${group}.${k}`))
  const main: Record<Kind, Question> = {
    short_text: {
      id: "preview-role",
      type: "short_text",
      label: t("landing.form.short_text"),
    },
    long_text: {
      id: "preview-what",
      type: "long_text",
      label: t("landing.form.long_text"),
      required: true,
    },
    multiple_choice: {
      id: "preview-reported",
      type: "multiple_choice",
      label: t("landing.form.multiple_choice"),
      options: options("reported"),
      required: true,
    },
    checkboxes: {
      id: "preview-who",
      type: "checkboxes",
      label: t("landing.form.checkboxes"),
      options: options("who"),
    },
    dropdown: {
      id: "preview-office",
      type: "dropdown",
      label: t("landing.form.dropdown"),
      options: options("office"),
    },
    number: {
      id: "preview-times",
      type: "number",
      label: t("landing.form.number"),
    },
    email: {
      id: "preview-email",
      type: "email",
      label: t("landing.form.email"),
    },
    date: { id: "preview-when", type: "date", label: t("landing.form.date") },
    file_upload: {
      id: "preview-evidence",
      type: "file_upload",
      label: t("landing.form.file_upload"),
    },
    rating: {
      id: "preview-safe",
      type: "rating",
      label: t("landing.form.rating"),
      rating: { style: "stars", min: 1, max: 5 },
    },
  }
  const file: Question = {
    id: "preview-file",
    type: "file_upload",
    label: t("landing.form.file"),
  }
  return { title: t("landing.form.title"), main, file }
}

/* The Focus layout's own card, from focus-form-renderer.tsx. */
const CARD =
  "border-[color-mix(in_oklab,var(--form-accent)_20%,transparent)] bg-[color-mix(in_oklab,var(--form-accent)_9%,transparent)] shadow-[0_28px_70px_-32px_color-mix(in_oklab,var(--form-accent)_55%,transparent)]"
const CARD_INNER =
  "border-[color-mix(in_oklab,var(--form-accent)_12%,transparent)] p-7 sm:p-9"

const EMPTY_UPLOADING: Set<string> = new Set()
const EMPTY_ERRORS: Record<string, string> = {}

interface LiveFormProps {
  title: string
  layout: Layout
  questions: Question[]
  edit: boolean
  light: boolean
}

export function LiveForm({
  title,
  layout,
  questions,
  edit,
  light,
}: LiveFormProps) {
  const t = useAppT()
  const language = useAppLanguage()
  const theme: FormTheme = {
    ...DEFAULT_FORM_THEME,
    layout,
    allowDarkMode: true,
    // The form's own language, for its buttons, hints and direction.
    language,
  }
  const [answers, setAnswers] = useState<Record<string, AnswerValue>>({})

  function set(qid: string, value: AnswerValue) {
    setAnswers((a) => ({ ...a, [qid]: value }))
  }
  function toggle(qid: string, option: string) {
    setAnswers((a) => {
      const current = (a[qid] as string[] | undefined) ?? []
      return {
        ...a,
        [qid]: current.includes(option)
          ? current.filter((o) => o !== option)
          : [...current, option],
      }
    })
  }
  // A file is never uploaded here: choosing one only shows its name.
  function pick(qid: string, chosen: File | undefined) {
    if (!chosen) return
    set(qid, {
      attachmentId: "preview",
      filename: chosen.name,
      mimeType: chosen.type,
      size: chosen.size,
    })
  }
  function clearAnswers() {
    setAnswers({})
  }
  function restart(event: FormEvent) {
    event.preventDefault()
    clearAnswers()
  }

  return (
    <FormThemeSurface
      theme={theme}
      mode={light ? "light" : "dark"}
      className="rounded-[1.25rem] p-5 sm:p-7"
    >
      {layout === "classic" ? (
        <ClassicFormFields
          title={title}
          questions={questions}
          answers={answers}
          onAnswerChange={set}
          onToggleCheckbox={toggle}
          onFileSelect={pick}
          uploadingIds={EMPTY_UPLOADING}
          uploadErrors={EMPTY_ERRORS}
          missingRequired={() => false}
          submitting={false}
          submitError={null}
          onSubmit={restart}
        />
      ) : (
        // Keyed by the questions, so a new set starts from the first step.
        <Steps
          title={title}
          key={questions.map((q) => q.id).join()}
          questions={questions}
          answers={answers}
          set={set}
          pick={pick}
          toggle={toggle}
          restart={clearAnswers}
        />
      )}
      {edit && (
        <p className="form-theme-text mt-4 text-sm text-muted-foreground">
          {t("landing.form.editNote")}
        </p>
      )}
    </FormThemeSurface>
  )
}

interface StepsProps {
  title: string
  toggle: (qid: string, option: string) => void
  questions: Question[]
  answers: Record<string, AnswerValue>
  set: (qid: string, value: AnswerValue) => void
  pick: (qid: string, file: File | undefined) => void
  restart: () => void
}

function Steps({
  title,
  questions: steps,
  answers,
  set,
  pick,
  toggle,
  restart,
}: StepsProps) {
  const t = useFormT()
  const reduce = useReducedMotion()
  const [at, setAt] = useState(0)
  // Turning the file question off while it is shown falls back to the last.
  const index = Math.min(at, steps.length - 1)
  const question = steps[index]
  const isLast = index === steps.length - 1

  function submit(event: FormEvent) {
    event.preventDefault()
    if (isLast) {
      restart()
      setAt(0)
    } else {
      setAt(index + 1)
    }
  }

  return (
    <>
      <div className="mb-3 flex items-baseline justify-between gap-4">
        <p className="form-theme-text text-xs font-medium tracking-wide text-muted-foreground uppercase">
          {title}
        </p>
        <p className="font-mono text-xs text-muted-foreground tabular-nums">
          {String(index + 1).padStart(2, "0")}
          <span className="opacity-40"> / </span>
          {String(steps.length).padStart(2, "0")}
        </p>
      </div>
      <div className="mb-7 h-1 w-full overflow-hidden rounded-full bg-[color-mix(in_oklab,var(--form-accent)_14%,transparent)]">
        <div
          className="form-theme-accent-bg h-full rounded-full transition-[width] duration-500 ease-out"
          style={{ width: `${((index + 1) / steps.length) * 100}%` }}
        />
      </div>

      <form onSubmit={submit}>
        <Bezel
          surface="token"
          radius="calc(var(--radius) * 2.4)"
          className={CARD}
          innerClassName={CARD_INNER}
        >
          <AnimatePresence mode="popLayout" initial={false}>
            <motion.div
              key={question.id}
              initial={
                reduce
                  ? { opacity: 0 }
                  : { opacity: 0, transform: "translateY(18px)" }
              }
              animate={{ opacity: 1, transform: "translateY(0px)" }}
              exit={
                reduce
                  ? { opacity: 0 }
                  : { opacity: 0, transform: "translateY(-14px)" }
              }
              transition={{
                duration: reduce ? 0.12 : 0.2,
                ease: [0.23, 1, 0.32, 1],
              }}
            >
              <label
                htmlFor={question.id}
                className="form-theme-focus-question block font-medium"
              >
                {question.label}
                {question.required && (
                  <span className="form-theme-accent-text ms-1">*</span>
                )}
              </label>
              <div className="mt-6">
                <FormQuestionField
                  question={question}
                  value={answers[question.id]}
                  onChange={(value) => set(question.id, value)}
                  onToggleCheckbox={(option) => toggle(question.id, option)}
                  onFileSelect={(chosen) => pick(question.id, chosen)}
                  uploading={false}
                  uploadError={undefined}
                />
              </div>
            </motion.div>
          </AnimatePresence>
        </Bezel>

        <div className="mt-6 flex items-center gap-4">
          <Button
            type="submit"
            className="form-theme-accent-bg form-theme-button form-theme-text active:scale-[0.97]"
          >
            {isLast ? (
              t("submit")
            ) : (
              <>
                {t("next")}
                <HugeiconsIcon
                  icon={ArrowRight02Icon}
                  size={16}
                  strokeWidth={2}
                  className="rtl:rotate-180"
                />
              </>
            )}
          </Button>
          {index > 0 && (
            <button
              type="button"
              onClick={() => setAt(index - 1)}
              className="form-theme-text ms-auto text-sm text-muted-foreground transition-colors duration-150 ease-out hover:text-foreground"
            >
              <span aria-hidden="true" className="inline-block rtl:rotate-180">
                ←
              </span>{" "}
              {t("back")}
            </button>
          )}
        </div>
      </form>
    </>
  )
}
