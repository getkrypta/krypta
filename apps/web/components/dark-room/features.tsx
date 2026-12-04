"use client"

import { useEffect, useRef, useState, type ReactNode } from "react"
import { motion } from "motion/react"
import {
  spring,
  useShouldReduceMotion,
  useTempoTransition,
} from "@animate-ui/react/utils/motion"
import { HugeiconsIcon, type IconSvgElement } from "@hugeicons/react"
import {
  Award01Icon,
  CalendarLock01Icon,
  CenterFocusIcon,
  CheckListIcon,
  FileImportIcon,
  GitBranchIcon,
  Layers01Icon,
  ServerStack01Icon,
  Tick02Icon,
  TranslateIcon,
  UserGroupIcon,
  UserMultipleIcon,
} from "@hugeicons/core-free-icons"
import SquishSwitch from "@/components/react-bits/SquishSwitch"
import { useLightRoom } from "@/components/dark-room/theme"
import {
  LiveForm,
  usePreviewForm,
  type Kind,
  type Layout,
} from "@/components/dark-room/live-form"
import { MARKDOWN_SAMPLES } from "@/components/dark-room/markdown-sample"
import { useAppLanguage, useAppT } from "@/lib/app-i18n"

/*
 * A live form that stays in place while the features scroll beside it, and
 * every control changes it: its layout, a markdown file imported into it, the
 * question type, a file upload, edit links. The form is a real one, drawn the
 * way a respondent sees it. The last block lists, without a control each,
 * what else the product does; every line of it is shipped behaviour.
 */

const KINDS: Kind[] = [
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

const MORE = [
  { key: "conditions", icon: GitBranchIcon },
  { key: "quiz", icon: Award01Icon },
  { key: "rtl", icon: TranslateIcon },
  { key: "collab", icon: UserGroupIcon },
  { key: "limits", icon: CalendarLock01Icon },
  { key: "self", icon: ServerStack01Icon },
] as const

// Commands named in the copy are English and left to right in both languages.
const code = (chunks: ReactNode) => (
  <code dir="ltr" className="font-mono text-[0.9em] text-[var(--dr-ink)]">
    {chunks}
  </code>
)

const H3 =
  "flex items-center gap-2.5 font-heading text-[clamp(1.5rem,2.2vw,1.9rem)] leading-tight font-semibold tracking-[-0.02em]"
const SAY = "mt-2.5 mb-5 max-w-[44ch] text-[var(--dr-dim)]"
const BLOCK = "min-h-[44vh] pb-12"

function Icon({ icon, size = 24 }: { icon: IconSvgElement; size?: number }) {
  return (
    <HugeiconsIcon
      icon={icon}
      size={size}
      strokeWidth={1.8}
      aria-hidden="true"
      className="shrink-0 text-[var(--dr-accent)]"
    />
  )
}

function Segmented<T extends string>({
  label,
  options,
  value,
  onChange,
}: {
  label: string
  options: { id: T; label: string; icon?: IconSvgElement }[]
  /** null: none chosen, as after a markdown import. */
  value: T | null
  onChange: (id: T) => void
}) {
  /*
   * One pill per group, moving to the chosen option on Animate UI's selection
   * spring. It is placed from the option's offset inside the group, not from
   * where it sits on screen: on a phone the live form pinned above resizes
   * when the option changes, the whole group moves down the page mid-glide,
   * and a screen-measured pill flew in from outside it. Re-measured when the
   * group resizes, so a wrap onto another row moves it too. Under reduced
   * motion it moves without travelling.
   */
  const glide = useTempoTransition(spring.selection)
  const reduce = useShouldReduceMotion()
  const buttons = useRef(new Map<T, HTMLButtonElement>())
  const group = useRef<HTMLDivElement>(null)
  const [box, setBox] = useState<{
    x: number
    y: number
    width: number
    height: number
  } | null>(null)

  useEffect(() => {
    const place = () => {
      const button = value === null ? undefined : buttons.current.get(value)
      setBox(
        button
          ? {
              x: button.offsetLeft,
              y: button.offsetTop,
              width: button.offsetWidth,
              height: button.offsetHeight,
            }
          : null
      )
    }
    place()
    const el = group.current
    if (!el) return
    const observer = new ResizeObserver(place)
    observer.observe(el)
    return () => observer.disconnect()
  }, [value])

  return (
    <div
      ref={group}
      role="group"
      aria-label={label}
      className="relative isolate inline-flex flex-wrap gap-0.5 rounded-[1.6rem] bg-[var(--dr-lift)] p-1"
    >
      {box && (
        <motion.span
          aria-hidden="true"
          initial={false}
          animate={box}
          transition={reduce ? { duration: 0 } : glide}
          className="absolute top-0 left-0 -z-10 rounded-full bg-[var(--dr-btn)]"
        />
      )}
      {options.map((option) => (
        <button
          key={option.id}
          ref={(node) => {
            if (node) buttons.current.set(option.id, node)
            else buttons.current.delete(option.id)
          }}
          type="button"
          aria-pressed={value === option.id}
          onClick={() => onChange(option.id)}
          className={`relative inline-flex items-center gap-2 rounded-full px-4 py-2.5 text-[15px] font-medium transition-colors duration-200 ease-out ${
            value === option.id
              ? "text-[var(--dr-btn-ink)]"
              : "text-[var(--dr-dim)] hover:text-[var(--dr-ink)]"
          }`}
        >
          {option.icon && (
            <HugeiconsIcon
              icon={option.icon}
              size={16}
              strokeWidth={2}
              aria-hidden="true"
            />
          )}
          {option.label}
        </button>
      ))}
    </div>
  )
}

/* The sample file, coloured the way an editor would: front matter quiet,
   headings in ink, a key dim and its value in the accent. Its text is the
   page's language and its keys English, as the reader requires. */
function MarkdownFile({ source, name }: { source: string; name: string }) {
  const lines = source.trimEnd().split("\n")
  // The front matter runs from the first line to its closing fence.
  const frontMatterEnd = lines.indexOf("---", 1)
  return (
    <pre
      dir="ltr"
      className="overflow-x-auto rounded-xl bg-[var(--dr-deep)] px-4 py-3.5 font-mono text-[13px] leading-[1.7]"
    >
      <span className="mb-1 block text-[12px] text-[var(--dr-dim)]">
        {name}
      </span>
      {lines.map((line, i) => {
        const front = i <= frontMatterEnd
        const key = /^([a-z-]+): (.*)$/.exec(line)
        return (
          <span key={i} className="block min-h-[1.7em]">
            {front ? (
              <span className="text-[var(--dr-dim)]">{line}</span>
            ) : line.startsWith("#") ? (
              <span className="font-semibold text-[var(--dr-ink)]">{line}</span>
            ) : key ? (
              <>
                <span className="text-[var(--dr-dim)]">{key[1]}: </span>
                <span className="text-[var(--dr-accent)]">{key[2]}</span>
              </>
            ) : (
              <span className="text-[var(--dr-ink)]">{line}</span>
            )}
          </span>
        )
      })}
    </pre>
  )
}

export function Features() {
  const t = useAppT()
  const language = useAppLanguage()
  const preview = usePreviewForm()
  const sample = MARKDOWN_SAMPLES[language]
  const light = useLightRoom()
  const switchColours = light
    ? {
        trackColor: "#e3e6de",
        trackOnColor: "#356343",
        thumbColor: "#5c625a",
        thumbOnColor: "#ffffff",
      }
    : {
        trackColor: "#181c18",
        trackOnColor: "#356343",
        thumbColor: "#9ca29a",
        thumbOnColor: "#e9ece6",
      }
  const [layout, setLayout] = useState<Layout>("focus")
  const [kind, setKind] = useState<Kind>("long_text")
  const [imported, setImported] = useState(false)
  const [file, setFile] = useState(false)
  const [edit, setEdit] = useState(false)

  const questions = [
    ...(imported ? sample.questions : [preview.main[kind]]),
    ...(file ? [preview.file] : []),
  ]

  // The sample's front matter sets Focus and edit links, so importing it
  // sets them here as well.
  function importSample() {
    setImported(true)
    setLayout("focus")
    setEdit(true)
  }

  return (
    <div className="grid gap-10 lg:grid-cols-2 lg:gap-[4.5rem]">
      <div className="sticky top-[4.5rem] z-10 self-start bg-[var(--dr-bg)] py-3 lg:top-[12vh] lg:bg-transparent lg:py-0">
        <LiveForm
          title={imported ? sample.title : preview.title}
          layout={layout}
          questions={questions}
          edit={edit}
          light={light}
        />
      </div>

      <div>
        <h2 className="font-heading text-[clamp(2.25rem,3.2vw,2.75rem)] leading-[1.05] font-semibold tracking-[-0.035em]">
          {t("landing.features.title")}
        </h2>
        <p className="mt-3 mb-16 max-w-[40ch] text-[var(--dr-dim)]">
          {t("landing.features.lead")}
        </p>

        <div className="flex flex-col">
          <div className={BLOCK}>
            <h3 className={H3}>
              <Icon icon={CenterFocusIcon} />
              {t("landing.features.layout.title")}
            </h3>
            <p className={SAY}>{t("landing.features.layout.say")}</p>
            <Segmented
              label={t("landing.features.layout.label")}
              options={[
                {
                  id: "classic" as Layout,
                  label: t("landing.features.layout.classic"),
                  icon: Layers01Icon,
                },
                {
                  id: "focus" as Layout,
                  label: t("landing.features.layout.focus"),
                  icon: CenterFocusIcon,
                },
              ]}
              value={layout}
              onChange={setLayout}
            />
          </div>

          <div className={BLOCK}>
            <h3 className={H3}>
              <Icon icon={FileImportIcon} />
              {t("landing.features.markdown.title")}
            </h3>
            <p className={SAY}>
              {t.rich("landing.features.markdown.say", { code })}
            </p>
            <MarkdownFile
              source={sample.source}
              name={t("landing.features.markdown.file")}
            />
            <button
              type="button"
              onClick={importSample}
              className="mt-4 inline-flex h-11 items-center gap-2 rounded-full bg-[var(--dr-btn)] px-5 text-[15px] font-medium text-[var(--dr-btn-ink)] transition-[translate,opacity] duration-150 ease-out hover:opacity-90 active:translate-y-px"
            >
              {imported ? (
                <>
                  <HugeiconsIcon
                    icon={Tick02Icon}
                    size={16}
                    strokeWidth={2.2}
                    aria-hidden="true"
                  />
                  {t("landing.features.markdown.imported")}
                </>
              ) : (
                t("landing.features.markdown.importFile")
              )}
            </button>
          </div>

          <div className={BLOCK}>
            <h3 className={H3}>
              <Icon icon={CheckListIcon} />
              {t("landing.features.types.title")}
            </h3>
            <p className={SAY}>{t("landing.features.types.say")}</p>
            <Segmented
              label={t("landing.features.types.label")}
              options={KINDS.map((id) => ({
                id,
                label: t(`landing.features.types.kinds.${id}`),
              }))}
              value={imported ? null : kind}
              onChange={(next) => {
                setKind(next)
                setImported(false)
              }}
            />
          </div>

          <div className={BLOCK}>
            <h3 className={H3}>
              <Icon icon={UserMultipleIcon} />
              {t("landing.features.people.title")}
            </h3>
            <p className={SAY}>{t("landing.features.people.say")}</p>
            <div className="flex flex-col gap-3.5">
              <SquishSwitch
                checked={file}
                onChange={setFile}
                label={t("landing.features.people.file")}
                {...switchColours}
                rtl={language === "ar"}
              />
              <SquishSwitch
                checked={edit}
                onChange={setEdit}
                label={t("landing.features.people.edit")}
                {...switchColours}
                rtl={language === "ar"}
              />
            </div>
          </div>
        </div>
      </div>
    </div>
  )
}

/*
 * What else the product does, one tile each, every line shipped behaviour.
 * Its own block below the features rather than their last item: nothing here
 * changes the live form, and on a phone that form stays pinned over the
 * features column, where it covered these tiles.
 */
export function MoreFeatures() {
  const t = useAppT()
  return (
    <div className="mt-12 lg:mt-16">
      <h3 className="font-heading text-[clamp(1.75rem,2.6vw,2.25rem)] leading-tight font-semibold tracking-[-0.02em]">
        {t("landing.features.more.title")}
      </h3>
      {/* Two to a row on a phone, three on a wide screen. */}
      <ul className="mt-8 grid grid-cols-2 gap-3 sm:gap-4 lg:grid-cols-3">
        {MORE.map((item) => (
          <li
            key={item.key}
            className="flex flex-col rounded-2xl bg-[var(--dr-lift)] p-4 sm:p-5"
          >
            <Icon icon={item.icon} size={22} />
            <p className="mt-3 text-[15px] leading-snug font-medium sm:text-base">
              {t(`landing.features.more.${item.key}.title`)}
            </p>
            <p className="mt-1 text-[13.5px] leading-snug text-[var(--dr-dim)] sm:text-[15px]">
              {t.rich(`landing.features.more.${item.key}.say`, {
                code,
              })}
            </p>
          </li>
        ))}
      </ul>
    </div>
  )
}
