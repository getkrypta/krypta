"use client"

import { useEffect, useRef, useState } from "react"
import Link from "next/link"
import { KryptaLogo } from "@/components/krypta-logo"
import { ThemeToggle } from "@/components/theme-toggle"
import { LanguageMenu } from "@/components/language-switcher"
import { useAppT } from "@/lib/app-i18n"

/*
 * The dark room's header: full width at the top of the page, and once the
 * reader scrolls, a compact floating bar that stays in view. It is fixed
 * from the start, with a spacer holding its full height, so shrinking never
 * moves the page under it. Whether the page has scrolled is read from a
 * marker at its very top with an IntersectionObserver rather than from
 * scroll events. The change is a CSS transition on the one bar, on the
 * page's --ease-out curve, and instant under reduced motion.
 */
export function RoomHeader({
  buttonClass,
  linkClass,
}: {
  buttonClass: string
  linkClass: string
}) {
  const t = useAppT()
  const marker = useRef<HTMLDivElement>(null)
  const [compact, setCompact] = useState(false)
  // The section links show only on a wide screen.
  const navLinkClass = `hidden md:inline ${linkClass}`

  useEffect(() => {
    const el = marker.current
    if (!el) return
    const observer = new IntersectionObserver(([entry]) =>
      setCompact(!entry.isIntersecting)
    )
    observer.observe(el)
    return () => observer.disconnect()
  }, [])

  return (
    <>
      <div
        ref={marker}
        aria-hidden="true"
        className="pointer-events-none absolute inset-x-0 top-0 h-6"
      />
      {/* The full header's height, so the page starts below it. */}
      <div aria-hidden="true" className="h-24" />
      <header className="fixed inset-x-0 top-0 z-50 px-3 sm:px-5">
        <div
          className={`mx-auto flex items-center justify-between gap-5 transition-[max-width,margin-top,padding,background-color,box-shadow,border-radius] duration-300 ease-out motion-reduce:transition-none ${
            compact
              ? "mt-3 max-w-[920px] rounded-full bg-[color-mix(in_oklab,var(--dr-bg)_82%,transparent)] py-2 ps-3 pe-1.5 shadow-[0_10px_30px_-12px_rgb(0_0_0/0.35),0_0_0_1px_var(--dr-rule)] backdrop-blur-md sm:ps-5 sm:pe-2"
              : "mt-0 max-w-[1200px] rounded-none bg-transparent px-2 py-6 sm:px-3 lg:px-5"
          }`}
        >
          <Link
            href="/"
            className="flex items-center gap-2 font-heading text-xl font-medium tracking-[-0.02em]"
          >
            <KryptaLogo className="h-6 w-auto text-[var(--dr-accent)]" />
            krypta
          </Link>
          <nav className="flex items-center gap-2.5 text-[14px] sm:gap-7 sm:text-[15px]">
            <a href="#how-it-works" className={navLinkClass}>
              {t("landing.nav.how")}
            </a>
            <a href="#pricing" className={navLinkClass}>
              {t("landing.nav.pricing")}
            </a>
            <Link href="/docs" className={navLinkClass}>
              {t("landing.nav.docs")}
            </Link>
            <Link href="/security" className={navLinkClass}>
              {t("landing.nav.security")}
            </Link>
            <div className="flex items-center gap-2">
              <LanguageMenu />
              <div className="hidden sm:block">
                <ThemeToggle />
              </div>
            </div>
            <Link href="/login" className={`whitespace-nowrap ${linkClass}`}>
              {t("landing.nav.login")}
            </Link>
            <Link
              href="/signup"
              className={`${buttonClass} h-10 px-3.5 text-[14px] whitespace-nowrap sm:px-[1.125rem] sm:text-[15px]`}
            >
              {t("landing.hero.create")}
            </Link>
          </nav>
        </div>
      </header>
    </>
  )
}
