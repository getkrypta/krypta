import type { ReactNode } from "react"
import { HugeiconsIcon } from "@hugeicons/react"
import { AlertCircleIcon } from "@hugeicons/core-free-icons"

interface NoticePanelProps {
  title: string
  children?: ReactNode
}

/** Something to read before going on, in an evenly bordered tinted panel. */
export function NoticePanel({ title, children }: NoticePanelProps) {
  return (
    <div className="flex gap-3 rounded-lg border border-amber-500/30 bg-amber-500/[0.07] p-4 text-sm">
      <HugeiconsIcon
        icon={AlertCircleIcon}
        size={18}
        aria-hidden
        className="mt-px shrink-0 text-amber-600 dark:text-amber-400"
      />
      <div className="min-w-0">
        <p className="font-medium">{title}</p>
        {children && (
          <div className="mt-1 text-muted-foreground">{children}</div>
        )}
      </div>
    </div>
  )
}
