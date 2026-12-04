import type { Metadata } from "next"
import { DocsDocument } from "@/components/docs/docs-document"
import { SELF_HOSTING } from "@/lib/docs-content"
import { getAppLanguage } from "@/lib/app-locale-server"
import { appTranslator } from "@/lib/app-translator"

type Page = keyof typeof SELF_HOSTING

/* One page of the self-hosting guide, in the reader's language. */
export async function selfHostingMetadata(page: Page): Promise<Metadata> {
  const doc = SELF_HOSTING[page][await getAppLanguage()]
  return { title: doc.title, description: doc.description }
}

export async function SelfHostingPage({ page }: { page: Page }) {
  const language = await getAppLanguage()
  return (
    <DocsDocument
      doc={SELF_HOSTING[page][language]}
      onThisPage={appTranslator(language)("docs.onThisPage")}
    />
  )
}
