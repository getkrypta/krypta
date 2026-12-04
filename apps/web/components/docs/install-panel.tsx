"use client"

import { useState } from "react"
import { HugeiconsIcon } from "@hugeicons/react"
import { Copy01Icon, Tick02Icon } from "@hugeicons/core-free-icons"
import { CLI_INSTALL } from "@/components/docs/docs-article"
import {
  Tabs,
  TabsContent,
  TabsIndicator,
  TabsList,
  TabsTrigger,
} from "@/components/ui/tabs"
import { useAppT } from "@/lib/app-i18n"

/*
 * The install command for each platform, under Animate UI's tabs, with a copy
 * button.
 */

function CopyButton({ text }: { text: string }) {
  const t = useAppT()
  const [copied, setCopied] = useState(false)
  return (
    <button
      type="button"
      onClick={() => {
        void navigator.clipboard
          .writeText(text)
          .then(() => {
            setCopied(true)
            window.setTimeout(() => setCopied(false), 1600)
          })
          .catch(() => {})
      }}
      className="inline-flex shrink-0 items-center gap-1.5 rounded-md px-2 py-1 text-xs text-muted-foreground transition-colors duration-150 hover:bg-muted hover:text-foreground"
    >
      <HugeiconsIcon
        icon={copied ? Tick02Icon : Copy01Icon}
        size={14}
        strokeWidth={2}
        aria-hidden="true"
      />
      {copied ? t("docs.overview.copied") : t("docs.overview.copy")}
    </button>
  )
}

export function InstallPanel() {
  const t = useAppT()
  return (
    <Tabs defaultValue="unix">
      <TabsList>
        <TabsTrigger value="unix">{t("docs.cli.unix")}</TabsTrigger>
        <TabsTrigger value="windows">{t("docs.cli.windows")}</TabsTrigger>
        <TabsIndicator />
      </TabsList>
      {(Object.keys(CLI_INSTALL) as (keyof typeof CLI_INSTALL)[]).map(
        (platform) => (
          <TabsContent key={platform} value={platform}>
            <div className="mt-3 flex items-center gap-3 rounded-lg border border-border bg-muted/40 py-2 ps-4 pe-2">
              <code
                dir="ltr"
                className="min-w-0 flex-1 overflow-x-auto font-mono text-sm whitespace-nowrap"
              >
                {CLI_INSTALL[platform]}
              </code>
              <CopyButton text={CLI_INSTALL[platform]} />
            </div>
          </TabsContent>
        )
      )}
    </Tabs>
  )
}
