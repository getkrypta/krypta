"use client"

import Link from "next/link"
import { usePathname } from "next/navigation"
import { HugeiconsIcon, type IconSvgElement } from "@hugeicons/react"
import {
  ArrowLeft01Icon,
  BookOpen01Icon,
  BookOpen02Icon,
  Download04Icon,
  Settings02Icon,
  CommandLineIcon,
  FileImportIcon,
  GithubIcon,
  ServerStack01Icon,
} from "@hugeicons/core-free-icons"
import { KryptaLogo } from "@/components/krypta-logo"
import {
  Sidebar,
  SidebarContent,
  SidebarFooter,
  SidebarGroup,
  SidebarGroupContent,
  SidebarGroupLabel,
  SidebarHeader,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
} from "@/components/ui/sidebar"
import { useAppLanguage, useAppT } from "@/lib/app-i18n"
import { REPOSITORY_URL } from "@/lib/repository"

/* Every docs page, in the order the sidebar lists them. */
const GUIDES = [
  { href: "/docs/markdown", key: "markdown", icon: FileImportIcon },
  { href: "/docs/cli", key: "cli", icon: CommandLineIcon },
] as const satisfies readonly {
  href: string
  key: string
  icon: IconSvgElement
}[]

/* The self-hosting guide, one page per stage. */
const SELF_HOSTING = [
  { href: "/docs/self-hosting", key: "before", icon: ServerStack01Icon },
  { href: "/docs/self-hosting/install", key: "install", icon: Download04Icon },
  { href: "/docs/self-hosting/operate", key: "operate", icon: Settings02Icon },
  {
    href: "/docs/self-hosting/reference",
    key: "reference",
    icon: BookOpen02Icon,
  },
] as const

/*
 * The docs navigation: Animate UI's sidebar, on the reading side (the right
 * in Arabic), a drawer on a phone. The current page is marked active, and the
 * primitive's highlight glides between the items as the pointer moves.
 */
export function DocsSidebar() {
  const t = useAppT()
  const language = useAppLanguage()
  const pathname = usePathname()

  return (
    <Sidebar side={language === "ar" ? "right" : "left"}>
      <SidebarHeader className="px-4 pt-5 pb-2">
        <Link
          href="/docs"
          className="flex items-center gap-2 font-heading text-lg font-semibold tracking-[-0.02em]"
        >
          <KryptaLogo className="h-6 w-auto text-sidebar-primary" />
          krypta
          <span className="font-sans text-sm font-normal text-muted-foreground">
            {t("docs.title")}
          </span>
        </Link>
      </SidebarHeader>
      <SidebarContent>
        <SidebarGroup>
          <SidebarGroupLabel>{t("docs.nav.start")}</SidebarGroupLabel>
          <SidebarGroupContent>
            <SidebarMenu>
              <SidebarMenuItem>
                <SidebarMenuButton
                  isActive={pathname === "/docs"}
                  render={<Link href="/docs" />}
                >
                  <HugeiconsIcon icon={BookOpen01Icon} aria-hidden="true" />
                  {t("docs.nav.overview")}
                </SidebarMenuButton>
              </SidebarMenuItem>
            </SidebarMenu>
          </SidebarGroupContent>
        </SidebarGroup>
        <SidebarGroup>
          <SidebarGroupLabel>{t("docs.nav.guides")}</SidebarGroupLabel>
          <SidebarGroupContent>
            <SidebarMenu>
              {GUIDES.map((guide) => (
                <SidebarMenuItem key={guide.href}>
                  <SidebarMenuButton
                    isActive={pathname === guide.href}
                    render={<Link href={guide.href} />}
                  >
                    <HugeiconsIcon icon={guide.icon} aria-hidden="true" />
                    {t(`docs.guides.${guide.key}.title`)}
                  </SidebarMenuButton>
                </SidebarMenuItem>
              ))}
            </SidebarMenu>
          </SidebarGroupContent>
        </SidebarGroup>
        <SidebarGroup>
          <SidebarGroupLabel>{t("docs.nav.selfHosting")}</SidebarGroupLabel>
          <SidebarGroupContent>
            <SidebarMenu>
              {SELF_HOSTING.map((page) => (
                <SidebarMenuItem key={page.href}>
                  <SidebarMenuButton
                    isActive={pathname === page.href}
                    render={<Link href={page.href} />}
                  >
                    <HugeiconsIcon icon={page.icon} aria-hidden="true" />
                    {t(`docs.nav.${page.key}`)}
                  </SidebarMenuButton>
                </SidebarMenuItem>
              ))}
            </SidebarMenu>
          </SidebarGroupContent>
        </SidebarGroup>
      </SidebarContent>
      <SidebarFooter className="pb-4">
        <SidebarMenu>
          <SidebarMenuItem>
            <SidebarMenuButton
              render={
                <a
                  href={REPOSITORY_URL}
                  target="_blank"
                  rel="noopener noreferrer"
                />
              }
            >
              <HugeiconsIcon icon={GithubIcon} aria-hidden="true" />
              GitHub
            </SidebarMenuButton>
          </SidebarMenuItem>
          <SidebarMenuItem>
            <SidebarMenuButton render={<Link href="/" />}>
              <HugeiconsIcon
                icon={ArrowLeft01Icon}
                aria-hidden="true"
                className="rtl:-scale-x-100"
              />
              {t("docs.nav.back")}
            </SidebarMenuButton>
          </SidebarMenuItem>
        </SidebarMenu>
      </SidebarFooter>
    </Sidebar>
  )
}
