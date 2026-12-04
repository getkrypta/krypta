"use client"

import { useRef } from "react"
import { HugeiconsIcon } from "@hugeicons/react"
import {
  AlertCircleIcon,
  Cancel01Icon,
  CircleIcon,
  Copy01Icon,
  Delete02Icon,
  DragDropHorizontalIcon,
  ArrowMoveDownRightIcon,
  Attachment01Icon,
  Calendar03Icon,
  CheckmarkSquare02Icon,
  CircleArrowDown01Icon,
  HashtagIcon,
  Mail01Icon,
  RadioButtonIcon,
  SquareIcon,
  StarIcon,
  TextAlignLeftIcon,
  TextIcon,
} from "@hugeicons/core-free-icons"
import type { Question } from "@krypta/crypto"
import { cn } from "@/lib/utils"
import {
  Alert,
  AlertAction,
  AlertDescription,
  AlertTitle,
} from "@/components/ui/alert"
import { Button } from "@/components/ui/button"
import { Switch } from "@/components/ui/switch"
import { Checkbox } from "@/components/ui/checkbox"
import { AnswerKeyEditor } from "@/components/quiz/answer-key-editor"
import { entryFor, renameOptionInKey, type AnswerKey } from "@/lib/quiz"
import { distinctOptions, hasDuplicateOptions } from "@/lib/question-options"
import {
  conditionOperators,
  conditionValues,
  isRangeOperator,
} from "@/lib/form-visibility"
import { RatingSettingsEditor } from "@/components/rating-settings"
import { RatingField } from "@/components/rating-field"
import { useAppT } from "@/lib/app-i18n"
import { autoDir } from "@/lib/text-direction"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"

export const QUESTION_TYPES: Question["type"][] = [
  "short_text",
  "long_text",
  "multiple_choice",
  "checkboxes",
  "dropdown",
  "number",
  "email",
  "date",
  "file_upload",
  "rating",
]

const TYPE_ICONS: Record<Question["type"], typeof TextIcon> = {
  short_text: TextIcon,
  long_text: TextAlignLeftIcon,
  multiple_choice: RadioButtonIcon,
  checkboxes: CheckmarkSquare02Icon,
  dropdown: CircleArrowDown01Icon,
  number: HashtagIcon,
  email: Mail01Icon,
  date: Calendar03Icon,
  file_upload: Attachment01Icon,
  rating: StarIcon,
}

// The selected question's tools: soft, borderless chips, so they read as
// tools laid on the card rather than as more of the form.
const CHIP_CLASSES =
  "inline-flex h-9 items-center gap-2 rounded-lg border-0 bg-muted px-3 text-sm text-foreground shadow-none transition-[color,background-color,transform] duration-150 ease-out hover:bg-muted/70 focus-visible:ring-3 focus-visible:ring-ring/50 focus-visible:outline-none active:scale-[0.97] motion-reduce:active:scale-100 dark:bg-muted dark:hover:bg-muted/70"

const CHIP_ON_CLASSES =
  "form-theme-accent-text bg-[color-mix(in_oklab,var(--form-accent)_12%,transparent)] hover:bg-[color-mix(in_oklab,var(--form-accent)_18%,transparent)] dark:bg-[color-mix(in_oklab,var(--form-accent)_18%,transparent)]"

// Each operator's label, and the label it carries when the rule is ignored
// because its source is no longer a rating.
const OPERATOR_LABELS = {
  is: ["builder.is", "builder.is"],
  is_not: ["builder.isNot", "builder.isNot"],
  at_most: ["builder.atMost", "builder.atMostIgnored"],
  at_least: ["builder.atLeast", "builder.atLeastIgnored"],
} as const

// The types whose empty answer field is drawn as a dashed placeholder.
const ANSWER_PREVIEW_TYPES: Question["type"][] = [
  "short_text",
  "long_text",
  "number",
  "email",
  "date",
]

const OPTION_BASED_TYPES: Question["type"][] = [
  "multiple_choice",
  "checkboxes",
  "dropdown",
]

export const UNDERLINE_INPUT_CLASSES =
  "w-full border-0 border-b border-transparent bg-transparent px-0 py-1 outline-none transition-colors duration-150 ease-out placeholder:text-muted-foreground/60 focus:border-border"

/**
 * Only questions BEFORE this one, and only ones a condition can match:
 * choices and ratings, as `conditionValues` defines them. Restricting the
 * offer to earlier questions is what makes dependency cycles impossible.
 */
function conditionSources(questions: Question[], index: number): Question[] {
  return questions.slice(0, index).filter((q) => conditionValues(q) !== null)
}

interface FormBuilderQuestionProps {
  question: Question
  index: number
  /** Every question, for the condition sources and the source's values. */
  questions: Question[]
  /**
   * The one question being edited. Only it carries the editing tools (type,
   * required, logic, duplicate, delete); every other card reads as the
   * respondent will see it, with its warnings still showing.
   */
  active: boolean
  onActivate: () => void
  removing: boolean
  dragging: boolean
  highlighted: boolean
  updateQuestion: (id: string, patch: Partial<Question>) => void
  changeQuestionType: (id: string, type: Question["type"]) => void
  removeOption: (questionId: string, index: number) => void
  moveQuestionTo: (id: string, toIndex: number, announce?: boolean) => void
  onHandlePointerDown: (event: React.PointerEvent<HTMLButtonElement>) => void
  onDuplicate: () => void
  onDelete: () => void
  answerKey: AnswerKey | null
  onAnswerKeyChange?: (key: AnswerKey) => void
  quizOn: boolean
  keyEditorOpen: boolean
  onToggleKeyEditor: () => void
}

export function FormBuilderQuestion({
  question: q,
  index: i,
  questions,
  active,
  onActivate,
  removing,
  dragging,
  highlighted,
  updateQuestion,
  changeQuestionType,
  removeOption,
  moveQuestionTo,
  onHandlePointerDown,
  onDuplicate,
  onDelete,
  answerKey,
  onAnswerKeyChange,
  quizOn,
  keyEditorOpen,
  onToggleKeyEditor,
}: FormBuilderQuestionProps) {
  const t = useAppT()
  // A pointer selects the card on click, not on the focus its press causes:
  // selecting collapses the previous card's tools, and doing that between
  // press and release would move what is under the pointer and lose the
  // click. Keyboard focus, and typing, select straight away.
  const pointerPressed = useRef(false)
  const rulePanel = useRef<HTMLDivElement>(null)

  const sources = conditionSources(questions, i)
  const condition = q.condition
  // "Usable source" is the renderer's test too: present, earlier,
  // choice-like and option-bearing. A source that still exists but
  // had its type changed is dangling just as much as a deleted one.
  const dangling =
    condition !== undefined &&
    sources.every((s) => s.id !== condition.questionId)
  const source =
    condition !== undefined && !dangling
      ? sources.find((s) => s.id === condition.questionId)
      : undefined
  // Fail open, exactly as the renderer does: a dangling reference shows the
  // question rather than hiding it forever. Warn, never auto-delete: the
  // author may be mid-edit. The warning has to survive the source's
  // deletion, so it renders whenever a condition exists, on every card,
  // selected or not; only the editor selects need an eligible source.
  //
  // A range operator left on a choice source (its source was retyped from
  // a rating) is ignored, exactly as the renderer fails open on it. A value
  // outside the source's values can never be picked, so that one never
  // matches.
  const ignoredRange =
    condition !== undefined &&
    source !== undefined &&
    isRangeOperator(condition.operator) &&
    source.type !== "rating"
  const missingValue =
    condition !== undefined &&
    source !== undefined &&
    !(conditionValues(source) ?? []).includes(condition.value)
  const staleValue = missingValue && !ignoredRange
  const ignored = dangling || ignoredRange

  function select() {
    if (!active) onActivate()
  }

  return (
    <div
      data-active={active || undefined}
      onPointerDownCapture={() => {
        pointerPressed.current = true
        // Focus lands during the press itself, so clearing on the next task
        // is enough to tell a pointer's focus from the keyboard's.
        window.setTimeout(() => {
          pointerPressed.current = false
        }, 0)
      }}
      onFocusCapture={() => {
        if (!pointerPressed.current) select()
      }}
      onClickCapture={select}
      onInputCapture={select}
      className={cn(
        // Unselected cards sit on the page as the form's own cards do;
        // the selected one is outlined in the form's accent.
        "group relative rounded-2xl border-2 bg-card transition-[border-color] duration-150 ease-out",
        active
          ? "border-[var(--form-accent)]"
          : "border-transparent [@media(hover:hover)_and_(pointer:fine)]:hover:border-border",
        removing ? "animate-question-out" : "animate-question-in",
        dragging && "question-card-dragging",
        highlighted && "ring-2 ring-destructive/60"
      )}
    >
      <button
        type="button"
        aria-label={t("builder.reorder", { number: i + 1 })}
        onKeyDown={(event) => {
          if (event.key === "ArrowUp") {
            event.preventDefault()
            moveQuestionTo(q.id, i - 1, true)
          } else if (event.key === "ArrowDown") {
            event.preventDefault()
            moveQuestionTo(q.id, i + 1, true)
          }
        }}
        onPointerDown={onHandlePointerDown}
        // Top centre, where a grip that moves the card up and down is
        // expected, so the content below it gets the card's full width.
        className="absolute top-0.5 left-1/2 z-10 flex -translate-x-1/2 cursor-grab touch-none items-center justify-center rounded-md px-3 py-1 text-muted-foreground transition-colors duration-150 ease-out focus-visible:ring-[3px] focus-visible:ring-ring/50 focus-visible:outline-none active:cursor-grabbing [@media(hover:hover)_and_(pointer:fine)]:hover:text-foreground"
      >
        <HugeiconsIcon icon={DragDropHorizontalIcon} size={16} />
      </button>
      <div className="p-4 pt-7 sm:px-5">
        {active && (
          <div className="mb-4 flex flex-wrap items-center gap-2 border-b border-border/70 pb-4">
            <Select
              value={q.type}
              onValueChange={(type) =>
                type !== null && changeQuestionType(q.id, type)
              }
            >
              <SelectTrigger
                size="sm"
                aria-label={t("builder.questionType")}
                className={cn(
                  CHIP_CLASSES,
                  "w-auto pe-2 data-[size=sm]:h-9 data-[size=sm]:rounded-lg"
                )}
              >
                <SelectValue>
                  {(type: Question["type"]) => (
                    <span className="flex items-center gap-2">
                      <HugeiconsIcon icon={TYPE_ICONS[type]} size={16} />
                      {t(`builder.types.${type}`)}
                    </span>
                  )}
                </SelectValue>
              </SelectTrigger>
              <SelectContent>
                {QUESTION_TYPES.map((value) => (
                  <SelectItem key={value} value={value}>
                    <HugeiconsIcon icon={TYPE_ICONS[value]} size={16} />
                    {t(`builder.types.${value}`)}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
            {sources.length > 0 && (
              <button
                type="button"
                aria-pressed={condition !== undefined}
                onClick={() => {
                  // With a rule already set, the chip leads to it rather
                  // than adding a second: the rule panel is where it is
                  // edited and removed.
                  if (condition !== undefined) {
                    rulePanel.current?.querySelector("button")?.focus()
                    return
                  }
                  updateQuestion(q.id, {
                    condition: {
                      questionId: sources[0].id,
                      operator: "is",
                      value: conditionValues(sources[0])?.[0] ?? "",
                    },
                  })
                }}
                className={cn(
                  CHIP_CLASSES,
                  condition !== undefined && CHIP_ON_CLASSES
                )}
              >
                <HugeiconsIcon
                  icon={ArrowMoveDownRightIcon}
                  size={16}
                  className="rtl:-scale-x-100"
                />
                {t("builder.logic")}
              </button>
            )}
            <label
              className={cn(
                CHIP_CLASSES,
                "cursor-pointer",
                q.required && CHIP_ON_CLASSES
              )}
            >
              <Switch
                size="sm"
                // Drawn in the form's accent, as the Logic chip beside it is,
                // with a darker empty track so it reads on the grey chip.
                className="data-checked:bg-[var(--form-accent)] data-unchecked:bg-foreground/20 dark:data-unchecked:bg-foreground/25"
                checked={q.required ?? false}
                onCheckedChange={(checked) =>
                  updateQuestion(q.id, { required: checked })
                }
              />
              {t("builder.required")}
            </label>
            <div className="ms-auto flex items-center gap-2">
              <button
                type="button"
                onClick={onDuplicate}
                aria-label={t("builder.duplicate")}
                className={cn(CHIP_CLASSES, "px-2.5")}
              >
                <HugeiconsIcon icon={Copy01Icon} size={16} />
              </button>
              <button
                type="button"
                onClick={onDelete}
                aria-label={t("builder.delete")}
                className={cn(CHIP_CLASSES, "px-2.5 hover:text-destructive")}
              >
                <HugeiconsIcon icon={Delete02Icon} size={16} />
              </button>
            </div>
          </div>
        )}

        {!active && source && condition && !ignored && !staleValue && (
          <p className="form-theme-accent-text mb-2 inline-flex max-w-full items-center gap-1.5 rounded-full bg-[color-mix(in_oklab,var(--form-accent)_10%,transparent)] px-2.5 py-0.5 text-xs">
            <HugeiconsIcon
              icon={ArrowMoveDownRightIcon}
              size={13}
              className="shrink-0 rtl:-scale-x-100"
            />
            <span dir="auto" className="truncate">
              {t("builder.conditionSummary", {
                question:
                  source.label.replace(/\s+/g, " ").trim() ||
                  t("quiz.untitled"),
                operator: t(OPERATOR_LABELS[condition.operator][0]),
                value: condition.value,
              })}
            </span>
          </p>
        )}

        <div className="flex items-start gap-1">
          {/*
           * A textarea so a long question can be broken over lines;
           * every place that shows it as a heading keeps the breaks
           * with whitespace-pre-line.
           */}
          <textarea
            rows={1}
            dir={autoDir(q.label)}
            placeholder={t("builder.questionPlaceholder")}
            aria-label={t("builder.questionLabel")}
            value={q.label}
            onChange={(e) => updateQuestion(q.id, { label: e.target.value })}
            className={cn(
              UNDERLINE_INPUT_CLASSES,
              "form-theme-question field-sizing-content flex-1 resize-none"
            )}
          />
          {q.required && !active && (
            <span
              title={t("builder.required")}
              className="form-theme-accent-text pt-1"
            >
              *
            </span>
          )}
        </div>

        {ANSWER_PREVIEW_TYPES.includes(q.type) && (
          // The field a respondent will type into, drawn as it looks on the
          // form, not as a control: nothing is typed here.
          <div
            aria-hidden="true"
            className={cn(
              "form-theme-input form-theme-text mt-3 rounded-lg border border-input text-muted-foreground select-none",
              q.type === "long_text" ? "min-h-24 w-full" : "w-full max-w-md"
            )}
          >
            {t(
              `builder.previews.${q.type as "short_text" | "long_text" | "number" | "email" | "date"}`
            )}
          </div>
        )}

        {q.type === "file_upload" && (
          <div
            aria-hidden="true"
            className="form-theme-text mt-3 flex items-center gap-2 rounded-lg border border-dashed border-input px-3.5 py-3 text-muted-foreground select-none"
          >
            <HugeiconsIcon icon={Attachment01Icon} size={16} />
            {t("builder.attachment")}
          </div>
        )}

        {q.type === "rating" &&
          (active ? (
            <RatingSettingsEditor
              question={q}
              onChange={(rating) => updateQuestion(q.id, { rating })}
            />
          ) : (
            <div className="mt-3">
              <RatingField question={q} value={undefined} preview />
            </div>
          ))}

        {OPTION_BASED_TYPES.includes(q.type) && (
          <div className="mt-2 flex flex-col gap-1">
            {(q.options ?? []).map((opt, optionIndex) => (
              <div
                key={optionIndex}
                className="group/option flex items-center gap-2"
              >
                <HugeiconsIcon
                  icon={q.type === "multiple_choice" ? CircleIcon : SquareIcon}
                  size={16}
                  className="shrink-0 text-muted-foreground/50"
                />
                <input
                  dir={autoDir(opt)}
                  placeholder={t("builder.option", {
                    number: optionIndex + 1,
                  })}
                  aria-label={t("builder.option", { number: optionIndex + 1 })}
                  value={opt}
                  onChange={(e) => {
                    const options = [...(q.options ?? [])]
                    options[optionIndex] = e.target.value
                    updateQuestion(q.id, { options })
                    // The key stores option text, so it follows the
                    // rename rather than silently losing its answer.
                    if (answerKey && onAnswerKeyChange) {
                      onAnswerKeyChange(
                        renameOptionInKey(answerKey, q.id, opt, e.target.value)
                      )
                    }
                  }}
                  className={cn(
                    UNDERLINE_INPUT_CLASSES,
                    "form-theme-text flex-1"
                  )}
                />
                {active && (
                  <Button
                    variant="ghost"
                    size="icon-xs"
                    onClick={() => removeOption(q.id, optionIndex)}
                    aria-label={t("builder.removeOption", {
                      number: optionIndex + 1,
                    })}
                    className="text-muted-foreground opacity-0 group-hover/option:opacity-100 hover:text-destructive focus-visible:opacity-100"
                  >
                    <HugeiconsIcon icon={Cancel01Icon} size={14} />
                  </Button>
                )}
              </div>
            ))}
            {/*
             * Answers, conditions and the answer key all name an
             * option by its text, so two with the same text are one
             * choice. The form shows them once; this says why.
             */}
            {hasDuplicateOptions(q.options) && (
              <p className="text-xs text-destructive">
                {t("builder.duplicateOptions")}
              </p>
            )}
            {active && (
              <button
                type="button"
                onClick={() =>
                  updateQuestion(q.id, { options: [...(q.options ?? []), ""] })
                }
                className="form-theme-accent-text mt-1 self-start text-sm transition-transform duration-150 ease-out active:scale-[0.97]"
              >
                {t("builder.addOption")}
              </button>
            )}
            {/*
             * Other is not an option in the list, it is a property of
             * the question: it has no label to edit, cannot be
             * reordered among the others, and a respondent's answer to
             * it is their own text rather than this value. Dropdown is
             * excluded because a native select has nowhere to type.
             */}
            {active &&
              (q.type === "multiple_choice" || q.type === "checkboxes") && (
                <label className="mt-2 flex items-center gap-2 self-start text-sm text-muted-foreground">
                  <Checkbox
                    checked={q.allowOther === true}
                    onCheckedChange={(checked) =>
                      updateQuestion(q.id, {
                        allowOther: checked === true ? true : undefined,
                      })
                    }
                  />
                  {t("builder.other")}
                </label>
              )}
          </div>
        )}

        {active && condition !== undefined && sources.length > 0 && (
          <ConditionEditor
            panelRef={rulePanel}
            question={q}
            questions={questions}
            sources={sources}
            dangling={dangling}
            missingValue={missingValue}
            ignoredRange={ignoredRange}
            source={source}
            updateQuestion={updateQuestion}
          />
        )}

        {condition !== undefined && (ignored || staleValue) && (
          <Alert variant="destructive" className="mt-3">
            <HugeiconsIcon icon={AlertCircleIcon} />
            <AlertTitle>
              {ignored ? t("builder.ignoredTitle") : t("builder.neverTitle")}
            </AlertTitle>
            {/* The descriptions are asserted verbatim by
                form-builder.test.tsx and full-flow.spec.ts.
                Changing the wording means changing those too. */}
            <AlertDescription>
              {dangling
                ? t("builder.danglingBody")
                : ignoredRange
                  ? t("builder.rangeBody")
                  : t("builder.staleBody")}
              {dangling && sources.length === 0
                ? ` ${t("builder.noEarlier")}`
                : null}
            </AlertDescription>
            {/* With no source to point at, the editor row is not rendered,
                so the alert carries the only way to clear the condition.
                sources.length === 0 implies dangling, so this alert is
                always the one on screen in that case, on any card. */}
            {sources.length === 0 && (
              <AlertAction>
                <Button
                  variant="ghost"
                  size="xs"
                  onClick={() => updateQuestion(q.id, { condition: undefined })}
                  aria-label={t("builder.removeCondition")}
                  className="text-destructive/70 hover:bg-destructive/10 hover:text-destructive dark:hover:bg-destructive/20"
                >
                  <HugeiconsIcon
                    icon={Cancel01Icon}
                    size={13}
                    data-icon="inline-start"
                  />
                  {t("common.remove")}
                </Button>
              </AlertAction>
            )}
          </Alert>
        )}

        {quizOn && answerKey && (
          <>
            <button
              type="button"
              aria-label={t("builder.answerKeyAria", {
                number: i + 1,
                points: entryFor(answerKey, q.id)?.points ?? 0,
              })}
              aria-expanded={keyEditorOpen}
              onClick={onToggleKeyEditor}
              className="form-theme-accent-text mt-4 block text-sm transition-transform duration-150 ease-out active:scale-[0.97]"
            >
              {t("builder.answerKey", {
                points: entryFor(answerKey, q.id)?.points ?? 0,
              })}
            </button>
            {keyEditorOpen && (
              <AnswerKeyEditor
                question={q}
                entry={entryFor(answerKey, q.id)}
                onChange={(entry) =>
                  onAnswerKeyChange?.({
                    ...answerKey,
                    questions: { ...answerKey.questions, [q.id]: entry },
                  })
                }
              />
            )}
          </>
        )}
      </div>
    </div>
  )
}

function ConditionEditor({
  question: q,
  questions,
  sources,
  dangling,
  missingValue,
  ignoredRange,
  source,
  updateQuestion,
  panelRef,
}: {
  panelRef: React.Ref<HTMLDivElement>
  question: Question
  questions: Question[]
  sources: Question[]
  dangling: boolean
  missingValue: boolean
  ignoredRange: boolean
  source: Question | undefined
  updateQuestion: (id: string, patch: Partial<Question>) => void
}) {
  const t = useAppT()
  const condition = q.condition
  if (condition === undefined) return null

  const sourceItems = [
    ...(dangling
      ? [{ value: condition.questionId, label: t("builder.unavailable") }]
      : []),
    ...sources.map((s) => ({
      value: s.id,
      // A question can span lines; a menu row shows it on one.
      label: s.label.replace(/\s+/g, " ").trim() || t("quiz.untitled"),
    })),
  ]
  // A stranded range rule is listed as it is, so the row matches the
  // alert below and picking "is" is a real change rather than a click on
  // what already looks selected.
  const operatorItems = conditionOperators(source, condition.operator).map(
    (operator) => ({
      value: operator,
      label: t(
        OPERATOR_LABELS[operator][
          ignoredRange && operator === condition.operator ? 1 : 0
        ]
      ),
    })
  )
  const valueItems = [
    ...(missingValue
      ? [
          {
            value: condition.value,
            label: t("builder.removedValue", { value: condition.value }),
          },
        ]
      : []),
    ...distinctOptions(conditionValues(source) ?? []).map((option) => ({
      value: option,
      label: option,
    })),
  ]

  return (
    // An evenly bordered panel tinted with the form's accent, under the
    // answer, so a conditional question says so while it is being edited.
    <div
      ref={panelRef}
      className="mt-4 flex flex-wrap items-center gap-2 rounded-xl border border-[color-mix(in_oklab,var(--form-accent)_30%,transparent)] bg-[color-mix(in_oklab,var(--form-accent)_8%,transparent)] px-3.5 py-3 text-sm"
    >
      <span className="form-theme-accent-text flex items-center gap-1.5 font-medium">
        <HugeiconsIcon
          icon={ArrowMoveDownRightIcon}
          size={16}
          className="rtl:-scale-x-100"
        />
        {t("builder.showIf")}
      </span>
      <Select
        items={sourceItems}
        value={condition.questionId}
        onValueChange={(questionId) => {
          if (questionId === null) return
          const next = questions.find((o) => o.id === questionId)
          updateQuestion(q.id, {
            condition: {
              questionId,
              // Range rules exist only for ratings, so moving to a choice
              // source starts over at is.
              operator:
                isRangeOperator(condition.operator) && next?.type !== "rating"
                  ? "is"
                  : condition.operator,
              value: conditionValues(next)?.[0] ?? "",
            },
          })
        }}
      >
        <ConditionTrigger label={t("builder.conditionQuestion")} />
        <ConditionItems items={sourceItems} />
      </Select>
      <Select
        items={operatorItems}
        value={condition.operator}
        onValueChange={(operator) =>
          operator !== null &&
          updateQuestion(q.id, { condition: { ...condition, operator } })
        }
      >
        <ConditionTrigger label={t("builder.conditionOperator")} />
        <ConditionItems items={operatorItems} />
      </Select>
      <Select
        items={valueItems}
        value={condition.value}
        onValueChange={(value) =>
          value !== null &&
          updateQuestion(q.id, { condition: { ...condition, value } })
        }
      >
        <ConditionTrigger label={t("builder.conditionValue")} />
        <ConditionItems items={valueItems} />
      </Select>
      <button
        type="button"
        onClick={() => updateQuestion(q.id, { condition: undefined })}
        aria-label={t("builder.removeCondition")}
        // The same white pill as the menus beside it, so it reads as one
        // more control in the rule rather than a stray mark.
        className="ms-auto grid size-8 place-items-center rounded-lg border border-input bg-card text-muted-foreground transition-[color,border-color,transform] duration-150 ease-out hover:border-destructive/40 hover:text-destructive focus-visible:ring-3 focus-visible:ring-ring/50 focus-visible:outline-none active:scale-[0.97] motion-reduce:active:scale-100"
      >
        <HugeiconsIcon icon={Cancel01Icon} size={14} />
      </button>
    </div>
  )
}

function ConditionTrigger({ label }: { label: string }) {
  return (
    <SelectTrigger
      size="sm"
      aria-label={label}
      className="max-w-full bg-card data-[size=sm]:h-8 dark:bg-card"
    >
      <SelectValue />
    </SelectTrigger>
  )
}

function ConditionItems({
  items,
}: {
  items: { value: string; label: string }[]
}) {
  return (
    <SelectContent>
      {items.map((item) => (
        <SelectItem key={item.value} value={item.value}>
          <span dir="auto">{item.label}</span>
        </SelectItem>
      ))}
    </SelectContent>
  )
}
