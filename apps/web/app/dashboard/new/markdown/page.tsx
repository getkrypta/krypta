import type { Metadata } from "next"
import type { ReactNode } from "react"
import Link from "next/link"
import { AppHeader } from "@/components/app-header"
import type { AppLanguage } from "@/lib/app-locale"
import { getAppLanguage } from "@/lib/app-locale-server"
import { appTranslator, type AppTranslator } from "@/lib/app-translator"
import { FORM_DESCRIPTION_MAX_LENGTH } from "@/lib/form-description"
import { QUESTION_KEYS, SETTINGS_KEYS } from "@/lib/form-markdown"
import { FORM_THEME_PRESETS, FORM_TYPOGRAPHY_SIZES } from "@/lib/form-theme"
import { SCALE_ENDS, STAR_COUNTS } from "@/lib/question-rating"
import { MAX_QUIZ_POINTS } from "@/lib/quiz"

/*
 * The format guide for importing a form from markdown, linked from the import
 * dialog. Signed-in app space, but it shows nothing of the account and needs
 * no unlock: it is text about a file format.
 *
 * The two key tables are rendered from the reader's own key arrays, and the
 * values that come from a constant (presets, sizes, star counts, the points
 * cap) are filled in from that constant, so the guide cannot list a key or a
 * value the reader does not accept. The wording is in the messages files
 * under formImport.guidePage and formImport.keys, in both languages. Keys and
 * code samples stay English and left to right in both, because the reader
 * only accepts English keys.
 */
export async function generateMetadata(): Promise<Metadata> {
  const t = appTranslator(await getAppLanguage())
  return {
    title: t("meta.markdownGuide"),
    robots: { index: false, follow: false },
  }
}

export default async function MarkdownGuidePage() {
  const language = await getAppLanguage()
  return (
    <div className="flex min-h-svh flex-col">
      <AppHeader />
      <main className="flex-1">
        <MarkdownGuide language={language} />
      </main>
    </div>
  )
}

/** The design doc's minimal file, with its text in the page's language. */
const MINIMAL_FILE: Record<AppLanguage, string> = {
  en: [
    "# Event feedback",
    "",
    "## Your name *",
    "",
    "## Would you return?",
    "- Yes",
    "- Maybe",
    "- No",
  ].join("\n"),
  ar: [
    "# ملاحظات الفعالية",
    "",
    "## اسمك *",
    "",
    "## هل ستعود؟",
    "- نعم",
    "- ربما",
    "- لا",
  ].join("\n"),
}

const STRUCTURE = [
  "settings",
  "title",
  "description",
  "question",
  "more",
  "options",
  "keys",
  "pages",
  "blank",
  "escapes",
] as const

const RULES = ["english", "once", "strict"] as const

/** Values a key's description quotes from a constant rather than restating. */
const KEY_VALUES: Record<string, Record<string, string>> = {
  theme: { presets: Object.keys(FORM_THEME_PRESETS).join(", ") },
  "header-size": { sizes: FORM_TYPOGRAPHY_SIZES.header.join(", ") },
  "question-size": { sizes: FORM_TYPOGRAPHY_SIZES.question.join(", ") },
  "text-size": { sizes: FORM_TYPOGRAPHY_SIZES.text.join(", ") },
  max: { stars: STAR_COUNTS.join(", "), scale: SCALE_ENDS.join(", ") },
  points: { max: String(MAX_QUIZ_POINTS) },
}

// Code is English and left to right in both languages: inside Arabic prose,
// `- [x] ` or `## ` would otherwise be reordered and its brackets mirrored.
const code = (chunks: ReactNode) => <code dir="ltr">{chunks}</code>

/** A message with `<code>` marks, by a key built at run time. */
function rich(
  t: AppTranslator,
  key: string,
  values: Record<string, string> = {}
): ReactNode {
  return (
    t.rich as unknown as (
      key: string,
      values: Record<string, unknown>
    ) => ReactNode
  )(key, { ...values, code })
}

const CODE_BLOCK =
  "mt-4 overflow-x-auto rounded-lg border border-border bg-muted/40 p-4 font-mono text-sm leading-relaxed"

const BODY = "mt-3 leading-relaxed text-muted-foreground"

const LINK =
  "font-medium underline underline-offset-4 transition-opacity duration-150 ease-out hover:opacity-70"

export function MarkdownGuide({ language }: { language: AppLanguage }) {
  const t = appTranslator(language)
  return (
    <article className="mx-auto w-full max-w-3xl px-4 py-8 [&_code]:font-mono [&_code]:text-[0.9em] [&_code]:whitespace-pre-wrap [&_code]:text-foreground">
      <h1 className="font-heading text-2xl font-medium tracking-[-0.01em]">
        {t("formImport.guidePage.title")}
      </h1>
      <p className={BODY}>{t("formImport.guidePage.intro")}</p>

      <Section title={t("formImport.guidePage.minimalTitle")}>
        <p className={BODY}>{t("formImport.guidePage.minimalBody")}</p>
        <pre dir="ltr" className={CODE_BLOCK}>
          {MINIMAL_FILE[language]}
        </pre>
      </Section>

      <Section title={t("formImport.guidePage.structureTitle")}>
        <ol className="mt-4 flex list-decimal flex-col gap-3 ps-5 leading-relaxed text-muted-foreground">
          {STRUCTURE.map((item) => (
            <li key={item}>
              {rich(t, `formImport.guidePage.structure.${item}`, {
                max: String(FORM_DESCRIPTION_MAX_LENGTH),
              })}
            </li>
          ))}
        </ol>
      </Section>

      <Section title={t("formImport.guidePage.settingsTitle")}>
        <p className={BODY}>{t("formImport.guidePage.settingsBody")}</p>
        <KeyTable t={t} keys={SETTINGS_KEYS} />
      </Section>

      <Section title={t("formImport.guidePage.questionKeysTitle")}>
        <p className={BODY}>{t("formImport.guidePage.questionKeysBody")}</p>
        <KeyTable t={t} keys={QUESTION_KEYS} />
      </Section>

      <Section title={t("formImport.guidePage.rulesTitle")}>
        <ul className="mt-4 flex list-disc flex-col gap-3 ps-5 leading-relaxed text-muted-foreground">
          {RULES.map((item) => (
            <li key={item}>{rich(t, `formImport.guidePage.rules.${item}`)}</li>
          ))}
        </ul>
      </Section>

      <Section title={t("formImport.guidePage.exampleTitle")}>
        <p className={BODY}>{t("formImport.guidePage.exampleBody")}</p>
        <div className="mt-4 flex flex-wrap gap-x-6 gap-y-2">
          <a href="/form-example.md" download className={LINK}>
            {t("formImport.guidePage.exampleLink")}
          </a>
          <Link href="/dashboard/new" className={LINK}>
            {t("formImport.guidePage.back")}
          </Link>
        </div>
      </Section>
    </article>
  )
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="mt-10">
      <h2 className="font-heading text-lg font-medium tracking-[-0.01em]">
        {title}
      </h2>
      {children}
    </section>
  )
}

function KeyTable({ t, keys }: { t: AppTranslator; keys: readonly string[] }) {
  return (
    <div className="mt-4 overflow-x-auto rounded-lg border border-border">
      <table className="w-full text-start text-sm">
        <thead className="bg-muted/40 text-muted-foreground">
          <tr>
            <th scope="col" className="px-3 py-2 text-start font-medium">
              {t("formImport.guidePage.keyColumn")}
            </th>
            <th scope="col" className="px-3 py-2 text-start font-medium">
              {t("formImport.guidePage.meaningColumn")}
            </th>
          </tr>
        </thead>
        <tbody className="divide-y divide-border">
          {keys.map((key) => (
            <tr key={key} className="align-top">
              <th
                scope="row"
                className="px-3 py-2 text-start font-normal whitespace-nowrap"
              >
                <code dir="ltr">{key}</code>
              </th>
              <td className="px-3 py-2 leading-relaxed text-muted-foreground">
                {rich(t, `formImport.keys.${key}`, KEY_VALUES[key])}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}
