"use client"

import { useCallback, useEffect, useState } from "react"
import { AccountList } from "@/components/admin/account-list"
import {
  listAdminAccounts,
  type AdminAccount,
  type AdminCursor,
} from "@/lib/admin"

export default function AdminAccountsPage() {
  const [accounts, setAccounts] = useState<AdminAccount[]>([])
  const [nextCursor, setNextCursor] = useState<AdminCursor | null>(null)
  const [search, setSearch] = useState("")
  const [reloadIndex, setReloadIndex] = useState(0)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState(false)

  const loadMore = useCallback(
    (cursor: AdminCursor | null) => {
      setLoading(true)
      setError(false)
      void listAdminAccounts({ search, cursor }).then(
        (page) => {
          setAccounts((current) => [...current, ...page.accounts])
          setNextCursor(page.nextCursor)
          setLoading(false)
        },
        () => {
          setError(true)
          setLoading(false)
        }
      )
    },
    [search]
  )

  useEffect(() => {
    let cancelled = false
    void listAdminAccounts({ search }).then(
      (page) => {
        if (cancelled) return
        setAccounts(page.accounts)
        setNextCursor(page.nextCursor)
        setError(false)
        setLoading(false)
      },
      () => {
        if (cancelled) return
        setError(true)
        setLoading(false)
      }
    )
    return () => {
      cancelled = true
    }
  }, [reloadIndex, search])

  function applySearch(value: string): void {
    setLoading(true)
    setSearch(value)
  }

  function refresh(): void {
    setLoading(true)
    setReloadIndex((current) => current + 1)
  }

  return (
    <AccountList
      accounts={accounts}
      nextCursor={nextCursor}
      loading={loading}
      error={error}
      onSearch={applySearch}
      onLoadMore={() => loadMore(nextCursor)}
      onRefresh={refresh}
    />
  )
}
