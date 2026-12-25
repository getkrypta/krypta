"use client"

import { useRef, useState } from "react"
import { shortNameLabel } from "@/lib/account-label"
import {
  ensureAccountSharingKey,
  type AccountSharingMaterial,
} from "@/lib/account-sharing-key"
import { useAppT } from "@/lib/app-i18n"
import type { UserBoundAccountKey } from "@/lib/auth-store"
import {
  declineLinkMember,
  giveLinkMemberAccess,
  type LinkMember,
} from "@/lib/provisioning"
import { Button } from "@/components/ui/button"
import { toast } from "@/components/ui/toast"

interface LinkMemberRequestsProps {
  members: LinkMember[]
  owner: UserBoundAccountKey
  /** The decrypted title of a form on this dashboard, when it is there. */
  formTitle: (formId: string) => string | undefined
  onSettled: (memberId: string) => void
}

/**
 * The owner's yes or no to each person who used one of their links. Nothing
 * is handed over until they answer, and someone whose acceptance does not
 * verify can only be removed.
 */
export function LinkMemberRequests({
  members,
  owner,
  formTitle,
  onSettled,
}: LinkMemberRequestsProps) {
  const t = useAppT()
  const [busy, setBusy] = useState<ReadonlySet<string>>(new Set())
  const busyRef = useRef(new Set<string>())

  async function settle(
    member: LinkMember,
    work: () => Promise<void>,
    done: string
  ) {
    if (busyRef.current.has(member.memberId)) return
    busyRef.current.add(member.memberId)
    setBusy(new Set(busyRef.current))
    try {
      await work()
      onSettled(member.memberId)
      toast.add({ title: done, type: "success" })
    } catch {
      toast.add({
        title: t("linkMember.failed"),
        description: t("linkMember.failedBody"),
        type: "error",
      })
    } finally {
      busyRef.current.delete(member.memberId)
      setBusy(new Set(busyRef.current))
    }
  }

  async function giveAccess(member: LinkMember) {
    const sharing: AccountSharingMaterial = await ensureAccountSharingKey(owner)
    await giveLinkMemberAccess(member, owner.accountKey, sharing)
  }

  if (members.length === 0) return null

  return (
    <section aria-labelledby="link-members-heading" className="mb-6">
      <h2
        id="link-members-heading"
        className="mb-2 text-xs font-medium tracking-[0.08em] text-muted-foreground uppercase"
      >
        {t("linkMember.heading")}
      </h2>
      <ul className="divide-y divide-border rounded-lg border border-border bg-muted/30">
        {members.map((member) => {
          const title = formTitle(member.formId)
          const isBusy = busy.has(member.memberId)
          const canConfirm = member.status === "confirm"
          return (
            <li
              key={member.memberId}
              className="flex flex-col gap-3 p-3 sm:flex-row sm:items-center sm:justify-between"
            >
              <div className="min-w-0">
                {title ? (
                  <p
                    dir="auto"
                    className="truncate text-start text-xs text-muted-foreground"
                  >
                    {title}
                  </p>
                ) : null}
                <p className="text-sm font-medium wrap-anywhere">
                  {t.rich(
                    canConfirm
                      ? `linkMember.question.${member.role}`
                      : `linkMember.unapproved.${member.role}`,
                    {
                      name: (chunks) => <bdi>{chunks}</bdi>,
                      account:
                        member.email ??
                        shortNameLabel(member.shortName ?? "", t),
                    }
                  )}
                </p>
                <p className="mt-0.5 text-xs text-muted-foreground">
                  {canConfirm
                    ? t("linkMember.hint")
                    : t("linkMember.unapprovedHint")}
                </p>
              </div>
              <div className="flex shrink-0 items-center gap-2">
                {canConfirm ? (
                  <Button
                    size="sm"
                    disabled={isBusy}
                    onClick={() =>
                      void settle(
                        member,
                        () => giveAccess(member),
                        t("linkMember.given")
                      )
                    }
                  >
                    {t("linkMember.give")}
                  </Button>
                ) : null}
                <Button
                  size="sm"
                  variant={canConfirm ? "outline" : "destructive"}
                  disabled={isBusy}
                  onClick={() =>
                    void settle(
                      member,
                      () => declineLinkMember(member),
                      t("linkMember.declined")
                    )
                  }
                >
                  {canConfirm ? t("linkMember.decline") : t("common.remove")}
                </Button>
              </div>
            </li>
          )
        })}
      </ul>
    </section>
  )
}
