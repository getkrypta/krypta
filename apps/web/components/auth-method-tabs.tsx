"use client"

import {
  Tabs,
  TabsIndicator,
  TabsList,
  TabsTrigger,
} from "@/components/ui/tabs"
import { useAppT } from "@/lib/app-i18n"

export type AuthMethod = "private" | "email"

interface AuthMethodTabsProps {
  value: AuthMethod
  onChange: (method: AuthMethod) => void
  /** In the order they are shown, the default first. */
  options: readonly { method: AuthMethod; label: string }[]
  disabled?: boolean
}

/** Picks between a private account and one with an email address. */
export function AuthMethodTabs({
  value,
  onChange,
  options,
  disabled = false,
}: AuthMethodTabsProps) {
  const t = useAppT()
  return (
    <Tabs
      value={value}
      onValueChange={(next: AuthMethod) => onChange(next)}
    >
      <TabsList aria-label={t("auth.methods.label")}>
        {options.map(({ method, label }) => (
          <TabsTrigger
            key={method}
            value={method}
            disabled={disabled}
            className="flex-1"
          >
            {label}
          </TabsTrigger>
        ))}
        <TabsIndicator />
      </TabsList>
    </Tabs>
  )
}
