"use client"

import { HugeiconsIcon } from "@hugeicons/react"
import { UnavailableIcon } from "@hugeicons/core-free-icons"
import { useAppT } from "@/lib/app-i18n"

/** Tells members why nobody can open their form, and what they can still do. */
export function FormBlockedNotice({
  contactEmail,
}: {
  contactEmail: string | null
}) {
  const t = useAppT()
  return (
    <div className="mx-auto mt-4 w-full max-w-7xl shrink-0 px-4">
      <div
        role="status"
        className="flex items-start gap-3 rounded-xl border border-destructive/30 bg-destructive/5 p-4"
      >
        <HugeiconsIcon
          icon={UnavailableIcon}
          size={18}
          aria-hidden="true"
          className="mt-0.5 shrink-0 text-destructive"
        />
        <div className="min-w-0 text-sm">
          <p className="font-medium">{t("formPage.blockedTitle")}</p>
          <p className="mt-1 text-pretty text-muted-foreground">
            {t("formPage.blockedBody")}{" "}
            {contactEmail === null
              ? t("formPage.blockedContactOperator")
              : t.rich("formPage.blockedContact", {
                  email: contactEmail,
                  link: (chunks) => (
                    <a
                      href={`mailto:${contactEmail}`}
                      dir="ltr"
                      className="break-all text-foreground underline underline-offset-4"
                    >
                      {chunks}
                    </a>
                  ),
                })}
          </p>
        </div>
      </div>
    </div>
  )
}
