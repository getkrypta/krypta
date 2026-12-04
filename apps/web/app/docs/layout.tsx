import type { ReactNode } from "react"
import Link from "next/link"
import { DocsSidebar } from "@/components/docs/docs-sidebar"
import { LanguageMenu } from "@/components/language-switcher"
import { ThemeToggle } from "@/components/theme-toggle"
import {
  SidebarInset,
  SidebarProvider,
  SidebarTrigger,
} from "@/components/ui/sidebar"

/*
 * Every docs page shares this frame: the guides in a sidebar (a drawer on a
 * phone), and a slim bar with the language and theme. The trigger shows only
 * on a phone, where it opens the drawer; the desktop sidebar stays open,
 * because collapsing it would write a cookie /privacy does not allow (see
 * components/ui/sidebar.tsx).
 */
export default function DocsLayout({ children }: { children: ReactNode }) {
  return (
    <SidebarProvider>
      <DocsSidebar />
      {/* min-w-0: beside the sidebar the page may shrink below its widest
          command, which then scrolls in its own box instead of the page. */}
      <SidebarInset className="min-w-0">
        <header className="sticky top-0 z-20 flex h-14 items-center gap-3 border-b border-border bg-background/80 px-4 backdrop-blur-md sm:px-6">
          <SidebarTrigger className="md:hidden" />
          <Link
            href="/"
            className="font-heading text-lg font-semibold tracking-[-0.02em] md:hidden"
          >
            krypta
          </Link>
          <div className="ms-auto flex items-center gap-2">
            <LanguageMenu />
            <ThemeToggle />
          </div>
        </header>
        {children}
      </SidebarInset>
    </SidebarProvider>
  )
}
