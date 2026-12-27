import type { Metadata } from "next"
import {
  CLI_INSTALL,
  DOCS_CODE,
  DOCS_HEADING,
  DocsArticle,
  DocsCode,
} from "@/components/docs/docs-article"
import { getAppLanguage } from "@/lib/app-locale-server"
import { appTranslator } from "@/lib/app-translator"

/*
 * Installing and using the command-line client. The commands are the root
 * README's; change it first, then this. Commands stay English and left to
 * right in both languages.
 */
export async function generateMetadata(): Promise<Metadata> {
  const t = appTranslator(await getAppLanguage())
  return { title: t("docs.cli.title"), description: t("docs.cli.intro") }
}

const COMMANDS = [
  ["krypta signup", "creates a private account with no email, and saves its code to a file"],
  ["krypta login", "asks for your account code, or your email and password, and any 2FA code"],
  ["krypta forms list", "the forms you own or collaborate on"],
  ["krypta import form.md", "creates a form from a markdown form file"],
  ["krypta logout", "ends the session and forgets it"],
  ["krypta update", "installs the newest release, if there is one"],
] as const

export default async function CliPage() {
  const t = appTranslator(await getAppLanguage())
  return (
    <DocsArticle title={t("docs.cli.title")} lead={t("docs.cli.intro")}>
      <div className="mt-10 grid grid-cols-[minmax(0,1fr)] gap-6">
        <div>
          <h2 className="text-sm font-medium text-muted-foreground">
            {t("docs.cli.unix")}
          </h2>
          <DocsCode>{CLI_INSTALL.unix}</DocsCode>
        </div>
        <div>
          <h2 className="text-sm font-medium text-muted-foreground">
            {t("docs.cli.windows")}
          </h2>
          <DocsCode>{CLI_INSTALL.windows}</DocsCode>
        </div>
      </div>
      <p className="mt-5 text-sm leading-relaxed text-muted-foreground">
        {t("docs.cli.verify")}
      </p>
      <h2 className={`mt-12 ${DOCS_HEADING}`}>{t("docs.cli.commands")}</h2>
      <dl
        dir="ltr"
        className={`mt-4 grid gap-x-6 gap-y-2 sm:grid-cols-[auto_1fr] ${DOCS_CODE}`}
      >
        {COMMANDS.map(([command, says]) => (
          <div key={command} className="contents">
            <dt className="text-foreground">{command}</dt>
            <dd className="mb-2 text-muted-foreground sm:mb-0"># {says}</dd>
          </div>
        ))}
      </dl>
    </DocsArticle>
  )
}
