import type { Metadata } from "next"
import Link from "next/link"
import type { ReactNode } from "react"
import { ProseLead, ProsePage } from "@/components/prose-page"
import { getAppLanguage } from "@/lib/app-locale-server"
import { appTranslator } from "@/lib/app-translator"

/*
 * The docs index: the guides there are, and the two things someone arriving
 * from the landing page most often wants spelled out, running krypta on a
 * server of their own and installing the command-line client.
 *
 * The self-hosting steps are the deployment guide's own (infra/docker/
 * README.md, "Configure and start" and "Verify"), shortened to the commands,
 * and the page links to that guide for the rest. The CLI commands are the
 * root README's. Change either there first, then here: this page may say
 * less than they do, never something else. Commands stay English and left to
 * right in both languages.
 */
export async function generateMetadata(): Promise<Metadata> {
  const t = appTranslator(await getAppLanguage())
  return { title: t("meta.docs"), description: t("docs.lead") }
}

const REPOSITORY = "https://github.com/snsnf/krypta"
const DEPLOYMENT_GUIDE = `${REPOSITORY}/blob/main/infra/docker/README.md`

const STEPS = [
  {
    key: "configure",
    code: [
      `git clone ${REPOSITORY} /srv/krypta`,
      "cd /srv/krypta/infra/docker",
      "cp .env.example .env",
      "chmod 600 .env",
    ],
  },
  { key: "start", code: ["docker compose up -d --build"] },
  {
    key: "published",
    code: ["docker compose pull", "docker compose up -d"],
  },
  {
    key: "verify",
    code: ["curl https://<DOMAIN>/api/v1/health   # ok"],
  },
] as const

const INSTALL = {
  unix: "curl -fsSL https://getkrypta.com/install | bash",
  windows: 'powershell -c "irm https://getkrypta.com/install.ps1 | iex"',
}

const COMMANDS = [
  ["krypta login", "asks for your address, password and any 2FA code"],
  ["krypta forms list", "the forms you own or collaborate on"],
  ["krypta import form.md", "creates a form from a markdown form file"],
  ["krypta logout", "ends the session and forgets it"],
  ["krypta update", "installs the newest release, if there is one"],
] as const

const CODE =
  "overflow-x-auto rounded-lg border border-border bg-muted/40 p-4 font-mono text-sm leading-relaxed"

function Code({ children }: { children: ReactNode }) {
  return (
    <pre dir="ltr" className={`mt-4 ${CODE}`}>
      {children}
    </pre>
  )
}

export default async function DocsPage() {
  const t = appTranslator(await getAppLanguage())

  const guides = [
    { key: "markdown", href: "/docs/markdown" },
    { key: "selfHost", href: "#self-host" },
    { key: "cli", href: "#cli" },
  ] as const

  return (
    <ProsePage title={t("docs.title")}>
      <ProseLead>{t("docs.lead")}</ProseLead>

      <ul className="mt-10 grid gap-3 sm:grid-cols-3">
        {guides.map((guide) => (
          <li key={guide.key}>
            <Link
              href={guide.href}
              className="group flex h-full flex-col rounded-xl border border-border p-5 transition-[border-color,background-color] duration-150 ease-out hover:border-foreground/20 hover:bg-muted/40"
            >
              <span className="font-medium">
                {t(`docs.guides.${guide.key}.title`)}
              </span>
              <span className="mt-1.5 text-sm leading-relaxed text-muted-foreground">
                {t(`docs.guides.${guide.key}.body`)}
              </span>
              <span
                aria-hidden="true"
                className="mt-4 text-muted-foreground transition-transform duration-150 ease-out group-hover:translate-x-0.5 rtl:-scale-x-100 rtl:group-hover:-translate-x-0.5"
              >
                →
              </span>
            </Link>
          </li>
        ))}
      </ul>

      <section id="self-host" className="mt-20 scroll-mt-8">
        <h2 className="font-heading text-2xl font-semibold tracking-[-0.02em]">
          {t("docs.selfHost.title")}
        </h2>
        <p className="mt-4 leading-relaxed text-muted-foreground">
          {t("docs.selfHost.intro")}
        </p>
        <ol className="mt-10 flex flex-col">
          {STEPS.map((step, i) => (
            <li
              key={step.key}
              className="relative grid grid-cols-[2rem_1fr] gap-x-4 pb-10 last:pb-0"
            >
              {/* The rail joining the steps stops at the last one. */}
              {i < STEPS.length - 1 && (
                <span
                  aria-hidden="true"
                  className="absolute start-4 top-9 bottom-1 w-px -translate-x-1/2 bg-border rtl:translate-x-1/2"
                />
              )}
              <span
                aria-hidden="true"
                className="flex size-8 items-center justify-center rounded-full border border-border font-mono text-sm text-muted-foreground"
              >
                {i + 1}
              </span>
              <div className="min-w-0 pt-1">
                <h3 className="font-medium">
                  {t(`docs.selfHost.steps.${step.key}.title`)}
                </h3>
                <p className="mt-1.5 leading-relaxed text-muted-foreground">
                  {t(`docs.selfHost.steps.${step.key}.body`)}
                </p>
                <Code>{step.code.join("\n")}</Code>
              </div>
            </li>
          ))}
        </ol>
        <p className="mt-10 leading-relaxed text-muted-foreground">
          {t("docs.selfHost.more")}{" "}
          <a
            href={DEPLOYMENT_GUIDE}
            target="_blank"
            rel="noopener noreferrer"
            className="font-medium text-foreground underline underline-offset-4 transition-opacity duration-150 ease-out hover:opacity-70"
          >
            {t("docs.selfHost.moreLink")}
          </a>
        </p>
      </section>

      <section id="cli" className="mt-20 scroll-mt-8">
        <h2 className="font-heading text-2xl font-semibold tracking-[-0.02em]">
          {t("docs.cli.title")}
        </h2>
        <p className="mt-4 leading-relaxed text-muted-foreground">
          {t("docs.cli.intro")}
        </p>
        <div className="mt-8 grid grid-cols-[minmax(0,1fr)] gap-6">
          <div>
            <h3 className="text-sm font-medium text-muted-foreground">
              {t("docs.cli.unix")}
            </h3>
            <Code>{INSTALL.unix}</Code>
          </div>
          <div>
            <h3 className="text-sm font-medium text-muted-foreground">
              {t("docs.cli.windows")}
            </h3>
            <Code>{INSTALL.windows}</Code>
          </div>
        </div>
        <p className="mt-5 text-sm leading-relaxed text-muted-foreground">
          {t("docs.cli.verify")}
        </p>
        <h3 className="mt-10 font-medium">{t("docs.cli.commands")}</h3>
        <dl
          dir="ltr"
          className={`mt-4 grid gap-x-6 gap-y-2 sm:grid-cols-[auto_1fr] ${CODE}`}
        >
          {COMMANDS.map(([command, says]) => (
            <div key={command} className="contents">
              <dt className="text-foreground">{command}</dt>
              <dd className="mb-2 text-muted-foreground sm:mb-0"># {says}</dd>
            </div>
          ))}
        </dl>
      </section>
    </ProsePage>
  )
}
