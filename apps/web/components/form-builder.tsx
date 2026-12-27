"use client"

import { useLayoutEffect, useRef, useState } from "react"
import { HugeiconsIcon } from "@hugeicons/react"
import {
  ArrowDown01Icon,
  ArrowUp01Icon,
  Cancel01Icon,
  Moon02Icon,
  PlusSignIcon,
  Sun02Icon,
} from "@hugeicons/core-free-icons"
import type { FormTheme, Question } from "@krypta/crypto"
import { cn } from "@/lib/utils"
import {
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger,
} from "@/components/ui/collapsible"
import { Button } from "@/components/ui/button"
import { FormPreview } from "@/components/form-preview"
import { revealColorChange } from "@/components/theme-toggle"
import { usePrefersDark } from "@/hooks/use-prefers-dark"
import { FormHeaderCard } from "@/components/form-header-card"
import { FormThemeSurface } from "@/components/form-theme-surface"
import {
  AppearancePanel,
  type HeaderImageControls,
} from "@/components/appearance/appearance-panel"
import type { FormRenderMode } from "@/lib/form-theme"
import { useFormQuestions } from "@/hooks/use-form-questions"
import type { AnswerKey } from "@/lib/quiz"
import {
  FormBuilderQuestion,
  UNDERLINE_INPUT_CLASSES,
} from "@/components/form-builder-question"
import { useAppT } from "@/lib/app-i18n"
import { autoDir } from "@/lib/text-direction"

export { QUESTION_TYPES } from "@/components/form-builder-question"

interface FormBuilderProps {
  eyebrowLabel: string
  title: string
  onTitleChange: (title: string) => void
  description?: string
  onDescriptionChange: (description: string) => void
  questions: Question[]
  onQuestionsChange: (questions: Question[]) => void
  theme: FormTheme
  onThemeChange: (theme: FormTheme) => void
  /** Absent while the form has no id yet, so there is nowhere to store bytes. */
  headerImage?: HeaderImageControls | null
  /** The preview dialog is opened from the app header, so the page owns it. */
  previewOpen?: boolean
  onPreviewOpenChange?: (open: boolean) => void
  /** The form's answer key, null when it has never been a quiz. */
  answerKey?: AnswerKey | null
  /** Absent hides every quiz control. */
  onAnswerKeyChange?: (key: AnswerKey) => void
}

export function FormBuilder({
  eyebrowLabel,
  title,
  onTitleChange,
  description,
  onDescriptionChange,
  questions,
  onQuestionsChange,
  theme,
  onThemeChange,
  headerImage = null,
  previewOpen = false,
  onPreviewOpenChange = () => {},
  answerKey = null,
  onAnswerKeyChange,
}: FormBuilderProps) {
  const t = useAppT()

  const [appearanceOpen, setAppearanceOpen] = useState(false)
  // null follows the device, as the public form does until someone picks.
  const [editorMode, setEditorMode] = useState<FormRenderMode | null>(null)
  const prefersDark = usePrefersDark()
  const editorRenderMode: FormRenderMode = theme.allowDarkMode
    ? (editorMode ?? (prefersDark ? "dark" : "light"))
    : "light"

  const quizOn = answerKey?.enabled === true && onAnswerKeyChange !== undefined
  const [openKeyIds, setOpenKeyIds] = useState<ReadonlySet<string>>(new Set())

  function toggleKeyEditor(questionId: string) {
    setOpenKeyIds((current) => {
      const next = new Set(current)
      if (next.has(questionId)) next.delete(questionId)
      else next.add(questionId)
      return next
    })
  }

  const {
    addQuestion,
    duplicateQuestionById,
    updateQuestion,
    changeQuestionType,
    toggleSectionBreak,
    removeOption,
    removeQuestion,
    moveQuestionTo,
    removingIds,
    removingSectionIds,
    highlightedId,
    reorderMessage,
    registerCard,
    draggingId,
    handlePointerDown,
  } = useFormQuestions(questions, onQuestionsChange)

  // The one question whose tools are showing. A stale id (its question was
  // deleted, or the list was replaced) falls back to the first question, so
  // there is always somewhere to start editing.
  const [activeId, setActiveId] = useState<string | null>(null)
  const activeQuestionId = questions.some((q) => q.id === activeId)
    ? activeId
    : (questions[0]?.id ?? null)

  // Selecting a card collapses the tools on the one before it, and when that
  // one sits above, everything below would jump up by their height. The
  // selected card is held where it was on screen instead.
  const cardNodes = useRef(new Map<string, HTMLElement>())
  const anchor = useRef<{ id: string; top: number } | null>(null)

  function activate(id: string) {
    if (id === activeQuestionId) return
    const node = cardNodes.current.get(id)
    anchor.current = node ? { id, top: node.getBoundingClientRect().top } : null
    setActiveId(id)
  }

  useLayoutEffect(() => {
    const held = anchor.current
    anchor.current = null
    if (!held || held.id !== activeQuestionId) return
    const node = cardNodes.current.get(held.id)
    if (!node) return
    const shift = node.getBoundingClientRect().top - held.top
    if (Math.abs(shift) >= 1) scrollContainerOf(node).scrollBy(0, shift)
  }, [activeQuestionId])

  const formEditor = (
    <>
      <div className="mb-3 flex items-center justify-between gap-3">
        <p className="text-sm text-muted-foreground">{eyebrowLabel}</p>
        {theme.allowDarkMode && (
          // Labelled buttons rather than the icon switch, which is the app's
          // own theme control in the header: two identical switches on one
          // screen would leave it unclear which one changes what. The circular
          // reveal is kept, so the preview changes as smoothly as the app does.
          <div
            className="flex items-center gap-1"
            role="group"
            aria-label={t("builder.colorMode")}
          >
            {(["light", "dark"] as const).map((mode) => (
              <Button
                key={mode}
                type="button"
                size="sm"
                variant="outline"
                aria-pressed={editorRenderMode === mode}
                onClick={(event) => {
                  const rect = event.currentTarget.getBoundingClientRect()
                  revealColorChange(
                    rect.left + rect.width / 2,
                    rect.top + rect.height / 2,
                    () => setEditorMode(mode)
                  )
                }}
                className="form-theme-outline-button transition-transform duration-150 ease-out active:scale-[0.97]"
              >
                <HugeiconsIcon
                  icon={mode === "light" ? Sun02Icon : Moon02Icon}
                  size={14}
                  data-icon="inline-start"
                />
                {mode === "light" ? t("builder.light") : t("builder.dark")}
              </Button>
            ))}
          </div>
        )}
      </div>
      <div className="flex flex-col gap-4">
        <FormHeaderCard
          title={title}
          description={description}
          headerImageUrl={headerImage?.previewUrl ?? null}
          onTitleChange={onTitleChange}
          onDescriptionChange={onDescriptionChange}
        />

        {questions.map((q, i) => (
          <div
            key={q.id}
            ref={(node) => {
              registerCard(q.id, node)
              if (node) cardNodes.current.set(q.id, node)
              else cardNodes.current.delete(q.id)
            }}
          >
            {i > 0 && (theme.layout ?? "classic") !== "focus" && (
              <div className="py-2">
                {q.pageBreakBefore ? (
                  <div
                    className={cn(
                      // An evenly bordered panel tinted with the form's
                      // accent, so a section reads as a divider in the form
                      // rather than as one more question.
                      "rounded-xl border border-[color-mix(in_oklab,var(--form-accent)_35%,transparent)] bg-[color-mix(in_oklab,var(--form-accent)_7%,var(--card))]",
                      removingSectionIds.has(q.id)
                        ? "animate-question-out"
                        : "animate-question-in"
                    )}
                  >
                    <div className="flex items-start gap-3 p-4">
                      <div className="min-w-0 flex-1">
                        <p className="form-theme-accent-text text-xs font-medium">
                          {t("builder.section", {
                            number:
                              questions
                                .slice(0, i + 1)
                                .filter((qq) => qq.pageBreakBefore).length + 1,
                          })}
                        </p>
                        <input
                          dir={autoDir(q.sectionTitle)}
                          type="text"
                          value={q.sectionTitle ?? ""}
                          onChange={(e) =>
                            updateQuestion(q.id, {
                              sectionTitle: e.target.value,
                            })
                          }
                          placeholder={t("builder.sectionPlaceholder")}
                          className={cn(
                            UNDERLINE_INPUT_CLASSES,
                            "form-theme-question"
                          )}
                        />
                      </div>
                      <Button
                        variant="ghost"
                        size="icon-sm"
                        onClick={() => toggleSectionBreak(q.id)}
                        aria-label={t("builder.removeSection")}
                        className="text-muted-foreground"
                      >
                        <HugeiconsIcon icon={Cancel01Icon} size={14} />
                      </Button>
                    </div>
                  </div>
                ) : (
                  <div className="flex justify-center">
                    <Button
                      variant="ghost"
                      size="xs"
                      onClick={() => toggleSectionBreak(q.id)}
                      className="font-normal text-muted-foreground"
                    >
                      {t("builder.addSection")}
                    </Button>
                  </div>
                )}
              </div>
            )}
            <FormBuilderQuestion
              question={q}
              index={i}
              questions={questions}
              active={q.id === activeQuestionId}
              onActivate={() => activate(q.id)}
              removing={removingIds.has(q.id)}
              dragging={draggingId === q.id}
              highlighted={highlightedId === q.id}
              updateQuestion={updateQuestion}
              changeQuestionType={changeQuestionType}
              removeOption={removeOption}
              moveQuestionTo={moveQuestionTo}
              onHandlePointerDown={(event) => handlePointerDown(q.id, event)}
              onDuplicate={() => activate(duplicateQuestionById(q.id))}
              onDelete={() => {
                // The selection moves to a neighbour rather than vanishing,
                // so the tools stay where the creator was working.
                const neighbour = questions[i + 1] ?? questions[i - 1]
                if (neighbour) setActiveId(neighbour.id)
                removeQuestion(q.id)
              }}
              answerKey={answerKey}
              onAnswerKeyChange={onAnswerKeyChange}
              quizOn={quizOn}
              keyEditorOpen={openKeyIds.has(q.id)}
              onToggleKeyEditor={() => toggleKeyEditor(q.id)}
            />
          </div>
        ))}

        <button
          type="button"
          onClick={() => activate(addQuestion())}
          className="flex items-center justify-center gap-1.5 rounded-xl border border-dashed border-border bg-card/70 py-2.5 text-sm text-muted-foreground transition-colors duration-150 ease-out hover:bg-card hover:text-foreground active:scale-[0.99]"
        >
          <HugeiconsIcon icon={PlusSignIcon} size={16} />
          {t("builder.addQuestion")}
        </button>
      </div>
    </>
  )

  return (
    <>
      <p aria-live="polite" className="sr-only">
        {reorderMessage}
      </p>
      <FormThemeSurface
        // The builder is app chrome: it follows the app's language, whatever
        // the form's own. Respondents see the form's language in the preview.
        applyLanguage={false}
        theme={theme}
        mode={editorRenderMode}
        className="flex flex-1 flex-col lg:min-h-0"
      >
        {/*
         * From lg the two columns scroll on their own: the form in the
         * middle, and Appearance as a panel flush with the right edge (left
         * in Arabic) that runs the full height, rather than a card floating
         * beside the form. Below lg the tab panel scrolls the whole stack.
         */}
        <main
          data-testid="form-builder-workspace"
          className="grid w-full flex-1 grid-cols-1 lg:min-h-0 lg:grid-cols-[minmax(0,1fr)_20rem]"
        >
          <section className="min-w-0 px-4 py-8 lg:min-h-0 lg:overflow-y-auto lg:overscroll-none">
            <div className="mx-auto max-w-3xl">{formEditor}</div>
          </section>
          <aside className="order-first px-4 pt-4 lg:order-none lg:min-h-0 lg:overflow-y-auto lg:overscroll-none lg:border-s lg:border-border lg:bg-card lg:p-0">
            <div className="rounded-xl border border-border bg-card p-4 lg:rounded-none lg:border-0 lg:bg-transparent lg:p-5">
              <div className="lg:hidden">
                <Collapsible
                  open={appearanceOpen}
                  onOpenChange={setAppearanceOpen}
                >
                  <CollapsibleTrigger
                    aria-expanded={appearanceOpen}
                    className="flex w-full items-center justify-between text-sm font-medium"
                  >
                    {t("builder.appearance")}
                    <HugeiconsIcon
                      icon={appearanceOpen ? ArrowUp01Icon : ArrowDown01Icon}
                      size={16}
                    />
                  </CollapsibleTrigger>
                  <CollapsibleContent className="pt-4">
                    <AppearancePanel
                      value={theme}
                      onChange={onThemeChange}
                      headerImage={headerImage}
                    />
                  </CollapsibleContent>
                </Collapsible>
              </div>
              <div className="hidden lg:block">
                <AppearancePanel
                  value={theme}
                  onChange={onThemeChange}
                  idPrefix="desktop-"
                  headerImage={headerImage}
                />
              </div>
            </div>
          </aside>
        </main>
      </FormThemeSurface>

      <FormPreview
        open={previewOpen}
        onOpenChange={onPreviewOpenChange}
        title={title}
        description={description}
        questions={questions}
        theme={theme}
        headerImageUrl={headerImage?.previewUrl ?? null}
      />
    </>
  )
}

/** The nearest ancestor that scrolls, or the page itself. */
function scrollContainerOf(node: HTMLElement): Element | Window {
  for (let el = node.parentElement; el; el = el.parentElement) {
    const { overflowY } = getComputedStyle(el)
    if (
      (overflowY === "auto" || overflowY === "scroll") &&
      el.scrollHeight > el.clientHeight
    ) {
      return el
    }
  }
  return window
}
