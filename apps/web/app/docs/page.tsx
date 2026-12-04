import type { Metadata } from "next"
import Link from "next/link"
import { HugeiconsIcon } from "@hugeicons/react"
import {
  ArrowRight01Icon,
  CommandLineIcon,
  FileImportIcon,
  ServerStack01Icon,
} from "@hugeicons/core-free-icons"
import { DOCS_CODE, DOCS_HEADING } from "@/components/docs/docs-article"
import { InstallPanel } from "@/components/docs/install-panel"
import { getAppLanguage } from "@/lib/app-locale-server"
import { appTranslator } from "@/lib/app-translator"
import { REPOSITORY_URL } from "@/lib/repository"

/*
 * The docs overview: the two things people come for first, installing the
 * command line and starting a server, each ready to copy, then a card per
 * guide. The server commands are the self-hosting guide's own
 * (lib/docs-content), shortened to the start.
 */
export async function generateMetadata(): Promise<Metadata> {
  const t = appTranslator(await getAppLanguage())
  return { title: t("meta.docs"), description: t("docs.lead") }
}

const SERVER = [
  `git clone ${REPOSITORY_URL} /srv/krypta`,
  "cd /srv/krypta/infra/docker",
  "cp .env.example .env   # fill in every REQUIRED line",
  "docker compose up -d --build",
].join("\n")

const GUIDES = [
  { key: "markdown", href: "/docs/markdown", icon: FileImportIcon },
  { key: "cli", href: "/docs/cli", icon: CommandLineIcon },
  { key: "selfHost", href: "/docs/self-hosting", icon: ServerStack01Icon },
] as const

const PANEL = "rounded-2xl border border-border bg-card p-6 sm:p-7"
const PANEL_TITLE = "font-heading text-xl font-semibold tracking-[-0.01em]"
const LINK =
  "mt-5 inline-flex items-center gap-1.5 text-sm font-medium text-foreground transition-opacity duration-150 hover:opacity-70"

export default async function DocsOverview() {
  const t = appTranslator(await getAppLanguage())
  const arrow = (
    <HugeiconsIcon
      icon={ArrowRight01Icon}
      size={16}
      strokeWidth={2}
      aria-hidden="true"
      className="rtl:-scale-x-100"
    />
  )
  return (
    <div className="mx-auto w-full max-w-5xl px-6 py-12 sm:px-10 sm:py-16">
      <h1 className="font-heading text-[clamp(2.25rem,5vw,3.5rem)] leading-[1.02] font-semibold tracking-[-0.03em]">
        {t("docs.title")}
      </h1>
      <p className="mt-5 max-w-[56ch] text-lg leading-relaxed text-muted-foreground">
        {t("docs.lead")}
      </p>

      {/* minmax(0, 1fr): a long command scrolls inside its box rather than
          widening the column, and with it the page, past the screen. */}
      <div className="mt-12 grid grid-cols-[minmax(0,1fr)] gap-4 lg:grid-cols-2 lg:[&>*]:min-w-0">
        <section className={PANEL}>
          <div className="flex items-center gap-3">
            <HugeiconsIcon
              icon={CommandLineIcon}
              size={22}
              strokeWidth={1.8}
              aria-hidden="true"
              className="text-sidebar-primary"
            />
            <h2 className={PANEL_TITLE}>{t("docs.overview.installTitle")}</h2>
          </div>
          <p className="mt-2 mb-5 leading-relaxed text-muted-foreground">
            {t("docs.overview.installBody")}
          </p>
          <InstallPanel />
          <p className="mt-4 text-sm leading-relaxed text-muted-foreground">
            {t("docs.cli.verify")}
          </p>
          <Link href="/docs/cli" className={LINK}>
            {t("docs.overview.cliLink")}
            {arrow}
          </Link>
        </section>

        <section className={PANEL}>
          <div className="flex items-center gap-3">
            <HugeiconsIcon
              icon={ServerStack01Icon}
              size={22}
              strokeWidth={1.8}
              aria-hidden="true"
              className="text-sidebar-primary"
            />
            <h2 className={PANEL_TITLE}>{t("docs.overview.serverTitle")}</h2>
          </div>
          <p className="mt-2 mb-5 leading-relaxed text-muted-foreground">
            {t("docs.overview.serverBody")}
          </p>
          <pre dir="ltr" className={DOCS_CODE}>
            {SERVER}
          </pre>
          <Link href="/docs/self-hosting" className={LINK}>
            {t("docs.overview.serverLink")}
            {arrow}
          </Link>
        </section>
      </div>

      <h2 className={`mt-16 ${DOCS_HEADING}`}>
        {t("docs.overview.guidesTitle")}
      </h2>
      <ul className="mt-6 grid gap-4 sm:grid-cols-3">
        {GUIDES.map((guide) => (
          <li key={guide.key}>
            <Link
              href={guide.href}
              className="group flex h-full flex-col rounded-2xl border border-border p-6 transition-[border-color,background-color] duration-150 ease-out hover:border-foreground/20 hover:bg-muted/40"
            >
              <span className="flex size-10 items-center justify-center rounded-xl bg-muted text-foreground">
                <HugeiconsIcon
                  icon={guide.icon}
                  size={20}
                  strokeWidth={1.8}
                  aria-hidden="true"
                />
              </span>
              <span className="mt-5 font-medium">
                {t(`docs.guides.${guide.key}.title`)}
              </span>
              <span className="mt-1.5 flex-1 text-sm leading-relaxed text-muted-foreground">
                {t(`docs.guides.${guide.key}.body`)}
              </span>
              <span className="mt-5 text-muted-foreground transition-transform duration-150 ease-out group-hover:translate-x-0.5 rtl:group-hover:-translate-x-0.5">
                {arrow}
              </span>
            </Link>
          </li>
        ))}
      </ul>
    </div>
  )
}
