"use client"

import type { ReactNode } from "react"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { useAppT } from "@/lib/app-i18n"

export type AuthMethod = "private" | "email"

interface AuthMethodTabsProps {
  value: AuthMethod
  onChange: (method: AuthMethod) => void
  /** In the order they are shown, the default first. */
  options: readonly { method: AuthMethod; label: string; content: ReactNode }[]
  disabled?: boolean
  /** Hides the choice and keeps the chosen content mounted, with its state. */
  listHidden?: boolean
}

/**
 * Picks between a private account and one with an email address. Each kind's
 * content is a panel here, not a page of its own, because the move from one to
 * the other can only be animated while the tabs stay mounted.
 */
export function AuthMethodTabs({
  value,
  onChange,
  options,
  disabled = false,
  listHidden = false,
}: AuthMethodTabsProps) {
  const t = useAppT()
  return (
    <Tabs value={value} onValueChange={(next: AuthMethod) => onChange(next)}>
      {!listHidden && (
        <TabsList aria-label={t("auth.methods.label")} className="mb-6">
          {options.map(({ method, label }) => (
            <TabsTrigger
              key={method}
              value={method}
              disabled={disabled}
              // The underline is the tab's own, with no TabsIndicator, so that
              // Animate UI lifts it off and slides it on its spring.
              className="flex-1 after:absolute after:inset-x-0 after:bottom-0 after:h-0.5 after:bg-primary after:opacity-0 data-active:after:opacity-100"
            >
              {label}
            </TabsTrigger>
          ))}
        </TabsList>
      )}
      {options.map(({ method, content }) => (
        <TabsContent
          key={method}
          value={method}
          // The fields inside take focus, so the panel is not a stop itself.
          tabIndex={-1}
          {...(listHidden && { role: "presentation" })}
        >
          {content}
        </TabsContent>
      ))}
    </Tabs>
  )
}
