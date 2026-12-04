import type { Metadata } from "next"
import { headers } from "next/headers"
import Link from "next/link"
import { HugeiconsIcon } from "@hugeicons/react"
import {
  Cancel01Icon,
  ServerStack01Icon,
  SquareLock02Icon,
  Tick02Icon,
} from "@hugeicons/core-free-icons"
import { FaqAccordion } from "@/components/faq-accordion"
import { KryptaLogo } from "@/components/krypta-logo"
import { ThemeToggle } from "@/components/theme-toggle"
import { Features, MoreFeatures } from "@/components/landing/features"
import { HeroPanel } from "@/components/landing/hero-panel"
import { RevealText } from "@/components/landing/reveal-text"
import { RoomHeader } from "@/components/landing/room-header"
import { Stages } from "@/components/landing/stages"
import { RoomNoise, RoomVeil } from "@/components/landing/theme"
import { WriteStore } from "@/components/landing/write-store"
import { getAppLanguage } from "@/lib/app-locale-server"
import { appTranslator, translateKey } from "@/lib/app-translator"
import { legalIdentity } from "@/lib/legal"
import { REPOSITORY_URL } from "@/lib/repository"

/*
 * The landing page, "the dark room": a dark ground (or a paper one, in light
 * mode) with the product lit in the middle of it. Every claim on it is
 * checked against shipped behaviour, every seal on it is the product's own,
 * made in the visitor's browser and sent nowhere, and every word of it is in
 * messages/*.json under `landing`, in English and Arabic.
 *
 * The page's colours are the `.dr` tokens in globals.css, in both themes.
 */

const BUTTON =
  "inline-flex h-12 items-center justify-center rounded-full bg-[var(--dr-btn)] px-6 font-medium text-[var(--dr-btn-ink)] transition-[translate,background-color] duration-150 ease-out hover:-translate-y-px hover:opacity-90 active:translate-y-px focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-[var(--dr-accent)]"
const LINK =
  "text-[var(--dr-dim)] transition-colors duration-150 hover:text-[var(--dr-ink)] focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-[var(--dr-accent)]"
const WRAP = "mx-auto w-full max-w-[1240px] px-5 sm:px-8 lg:px-10"
const SECTION_TITLE =
  "font-heading text-[clamp(1.875rem,2.8vw,2.5rem)] leading-[1.05] font-semibold tracking-[-0.035em]"
/* The two panel grounds the boundary and the pricing cards share: the quiet
   one, and the lit one for the promise and for Pro. */
const QUIET_PANEL = "bg-[var(--dr-lift)]"
const LIT_PANEL =
  "bg-[color-mix(in_oklab,var(--dr-accent)_11%,var(--dr-lift))] shadow-[0_0_0_1px_color-mix(in_oklab,var(--dr-accent)_28%,transparent),0_30px_80px_-40px_color-mix(in_oklab,var(--dr-accent)_60%,transparent)]"

const SUPPORT_URL = "https://buymeacoffee.com/krypta"

/*
 * These two lists are load-bearing security claims, not marketing copy. The
 * password and the recovery code belong in the second list: the browser
 * derives a key from each and sends only a one-way verifier
 * (packages/crypto/src/account-key.ts), so neither reaches us.
 *
 * The limits that claim does not cover, and that nothing here may contradict:
 * an attacker holding the database can still guess a weak password offline,
 * and an operator serving modified code could take keys from the page.
 * That second one is true of every browser-delivered encryption scheme.
 */
const STORED = ["cipher", "ids", "keys", "account"] as const
const NEVER = ["content", "secrets", "key", "files"] as const

/*
 * Plan limits mirror migration 0022 exactly: free is 10 open forms, 200 MB
 * and 250 responses a month; pro is 5 GB with ceilings high enough to be
 * fair-use bounds rather than product limits, so they are described as such.
 */
const PLANS = [
  {
    key: "free",
    price: "0",
    items: ["forms", "files", "responses"],
  },
  { key: "pro", price: "12", items: ["unlimited", "files"] },
] as const

/*
 * Answers verified against the code, not written to sound reassuring. The
 * quantum answer describes packages/core/src/seal.rs and nothing more, and
 * claims no absolute: "quantum-proof" would be false, not least because the
 * KEM's crates are not independently audited.
 */
const FAQS = ["forgot", "handover", "quantum", "email", "edit"] as const

export async function generateMetadata(): Promise<Metadata> {
  const t = appTranslator(await getAppLanguage())
  return {
    // The one route meant for search results. Canonical so the www, trailing
    // slash and query-string variants all resolve to it.
    alternates: { canonical: "/" },
    description: t("meta.description"),
  }
}

/**
 * Structured data for the one page that ranks. Plain facts only: nothing here
 * may promise more than the copy on the page does.
 */
const STRUCTURED_DATA = {
  "@context": "https://schema.org",
  "@type": "SoftwareApplication",
  name: "krypta",
  applicationCategory: "BusinessApplication",
  operatingSystem: "Web",
  description:
    "Encrypted forms. Every response is sealed in the visitor's browser, so we store ciphertext and only you hold the key.",
  // Both plans, because the pricing section shows both.
  offers: [
    { "@type": "Offer", name: "Free", price: "0", priceCurrency: "USD" },
    { "@type": "Offer", name: "Pro", price: "12", priceCurrency: "USD" },
  ],
}

export default async function LandingPage() {
  const language = await getAppLanguage()
  const t = appTranslator(language)
  const tk = (key: string) => translateKey(t, key)
  // Inline JSON-LD is a script as far as the CSP is concerned, so it carries
  // the same per-request nonce proxy.ts minted for everything else.
  const nonce = (await headers()).get("x-nonce") ?? undefined
  // Read per request, like the nonce: the operator's details are runtime
  // configuration, so a prerendered footer would carry the build machine's.
  const legal = legalIdentity()

  const footer: { title: string; links: [string, string][] }[] = [
    {
      title: t("landing.footer.product"),
      links: [
        [t("landing.nav.how"), "#how-it-works"],
        [t("landing.nav.pricing"), "#pricing"],
        [t("landing.nav.docs"), "/docs"],
      ],
    },
    {
      title: t("landing.footer.trust"),
      links: [
        [t("landing.footer.security"), "/security"],
        // Only linked when this instance has named an operator, because that
        // is the only case where the pages exist. See lib/legal.ts.
        ...(legal === null
          ? []
          : ([
              [t("landing.footer.privacy"), "/privacy"],
              [t("landing.footer.terms"), "/terms"],
            ] as [string, string][])),
        [t("landing.footer.github"), REPOSITORY_URL],
      ],
    },
    {
      title: t("landing.footer.project"),
      links: [
        [t("landing.nav.login"), "/login"],
        [t("landing.footer.support"), SUPPORT_URL],
      ],
    },
  ]

  return (
    <div
      className="dr min-h-svh overflow-x-clip bg-[var(--dr-bg)] text-[17px] leading-relaxed text-[var(--dr-ink)]"
      data-smooth-scroll
    >
      <script
        type="application/ld+json"
        nonce={nonce}
        dangerouslySetInnerHTML={{ __html: JSON.stringify(STRUCTURED_DATA) }}
      />
      <RoomNoise />

      <RoomHeader buttonClass={BUTTON} linkClass={LINK} />

      <main>
        {/* The room: one soft light drifting behind the lit product. */}
        <section className="relative isolate pt-10 text-center lg:pt-20">
          <div className="pointer-events-none absolute inset-x-0 -top-24 bottom-1/3 -z-10 opacity-80">
            <RoomVeil />
          </div>
          <div className={WRAP}>
            <h1 className="mx-auto max-w-[14ch] font-heading text-[clamp(2.875rem,6.6vw,6.25rem)] leading-[0.95] font-semibold tracking-[-0.035em] text-balance">
              <RevealText text={t("landing.hero.title")} />
            </h1>
            <p className="mx-auto mt-6 max-w-[40ch] text-[19px] text-[var(--dr-dim)]">
              {t("landing.hero.body")}
            </p>
            <div className="mt-14">
              <HeroPanel />
            </div>
          </div>
        </section>

        <section className="pt-20 lg:pt-28">
          <WriteStore />
        </section>

        {/* What our servers hold, and what never reaches them: a quiet
            panel for the first, and the lit one for the promise. */}
        <section className={`${WRAP} pt-28 lg:pt-40`}>
          <h2 className={`max-w-[18ch] ${SECTION_TITLE}`}>
            {t("landing.boundary.title")}
          </h2>
          <p className="mt-3.5 max-w-[46ch] text-[var(--dr-dim)]">
            {t("landing.boundary.lead")}
          </p>
          <div className="mt-10 grid gap-4 md:grid-cols-2">
            {(
              [
                [
                  "stored",
                  STORED,
                  "storedItems",
                  ServerStack01Icon,
                  Tick02Icon,
                ],
                ["never", NEVER, "neverItems", SquareLock02Icon, Cancel01Icon],
              ] as const
            ).map(([heading, items, group, badge, mark]) => {
              const never = heading === "never"
              return (
                <div
                  key={heading}
                  className={`rounded-[1.5rem] p-7 sm:p-9 ${
                    never ? LIT_PANEL : QUIET_PANEL
                  }`}
                >
                  <div className="flex items-center gap-3">
                    <span
                      className={`flex size-10 items-center justify-center rounded-full ${
                        never
                          ? "bg-[var(--dr-accent)] text-[var(--dr-on-accent)]"
                          : "bg-[var(--dr-deep)] text-[var(--dr-dim)]"
                      }`}
                    >
                      <HugeiconsIcon
                        icon={badge}
                        size={20}
                        strokeWidth={1.8}
                        aria-hidden="true"
                      />
                    </span>
                    <p className="font-heading text-xl font-semibold tracking-[-0.01em]">
                      {t(`landing.boundary.${heading}`)}
                    </p>
                  </div>
                  <ul className="mt-7 flex flex-col gap-2.5">
                    {items.map((item) => (
                      <li
                        key={item}
                        className={`flex items-center gap-3.5 rounded-xl px-4 py-3.5 ${
                          never
                            ? "bg-[color-mix(in_oklab,var(--dr-accent)_9%,transparent)]"
                            : "bg-[var(--dr-deep)]"
                        }`}
                      >
                        <HugeiconsIcon
                          icon={mark}
                          size={18}
                          strokeWidth={2}
                          aria-hidden="true"
                          className={`shrink-0 ${never ? "text-[var(--dr-accent)]" : "text-[var(--dr-dim)]"}`}
                        />
                        {tk(`landing.boundary.${group}.${item}`)}
                      </li>
                    ))}
                  </ul>
                </div>
              )
            })}
          </div>
        </section>

        <section
          id="how-it-works"
          className={`${WRAP} scroll-mt-8 py-28 lg:py-44`}
        >
          <h2 className="sr-only">{t("landing.stages.heading")}</h2>
          <Stages />
        </section>

        <section className={`${WRAP} py-28 lg:py-44`}>
          <Features />
          <MoreFeatures />
        </section>

        <section
          id="pricing"
          className={`${WRAP} grid scroll-mt-24 items-center gap-12 pb-28 lg:grid-cols-12 lg:pb-44`}
        >
          <div className="lg:col-span-4">
            <h2 className={SECTION_TITLE}>{t("landing.pricing.title")}</h2>
            <p className="mt-3.5 max-w-[34ch] text-[var(--dr-dim)]">
              {t("landing.pricing.note")}
            </p>
          </div>
          {/* Two cards in the boundary's language: Free quiet, Pro lit. */}
          <div className="grid gap-4 sm:grid-cols-2 lg:col-span-8">
            {PLANS.map((plan) => {
              const pro = plan.key === "pro"
              return (
                <div
                  key={plan.key}
                  className={`flex flex-col rounded-[1.5rem] p-7 sm:p-8 ${
                    pro ? LIT_PANEL : QUIET_PANEL
                  }`}
                >
                  <p
                    className={`font-medium ${pro ? "text-[var(--dr-accent)]" : ""}`}
                  >
                    {t(`landing.pricing.${plan.key}`)}
                  </p>
                  {/* The figure is left to right in both languages, like every
                      number on the page; the line around it follows the page,
                      so the period sits after the figure in either. */}
                  <p className="mt-4 flex items-end gap-2.5">
                    <span
                      dir="ltr"
                      className="flex items-start font-heading text-[clamp(3.75rem,7vw,5.5rem)] leading-[0.85] font-semibold tracking-[-0.05em]"
                    >
                      <span className="me-0.5 mt-[0.1em] text-[0.45em] leading-none">
                        {t("landing.pricing.currency")}
                      </span>
                      {plan.price}
                    </span>
                    <span className="flex flex-col pb-1 text-[15px] leading-tight text-[var(--dr-dim)]">
                      {t(`landing.pricing.${plan.key}Cadence`)}
                      {/* The yearly price is a way to pay, not a feature, so it
                          sits with the price rather than in the list. */}
                      {pro && (
                        <span className="mt-1 text-[13px]">
                          {t("landing.pricing.proYearly")}
                        </span>
                      )}
                    </span>
                  </p>
                  <ul className="mt-7 flex flex-col gap-3 border-t border-[var(--dr-rule)] pt-6">
                    {plan.items.map((item) => (
                      <li key={item} className="flex items-start gap-3">
                        <HugeiconsIcon
                          icon={Tick02Icon}
                          size={18}
                          strokeWidth={2}
                          aria-hidden="true"
                          className="mt-[0.2em] shrink-0 text-[var(--dr-accent)]"
                        />
                        {tk(`landing.pricing.${plan.key}Items.${item}`)}
                      </li>
                    ))}
                  </ul>
                </div>
              )
            })}
          </div>
        </section>

        <section
          className={`${WRAP} grid gap-10 pb-24 lg:grid-cols-12 lg:gap-12 lg:pb-32`}
        >
          <div className="lg:col-span-4">
            <h2 className={SECTION_TITLE}>{t("landing.faq.title")}</h2>
            <p className="mt-3.5 max-w-[30ch] text-[var(--dr-dim)]">
              {t.rich("landing.faq.lead", {
                link: (chunks) => (
                  <Link
                    href="/security"
                    className="text-[var(--dr-ink)] underline decoration-[var(--dr-rule)] underline-offset-4 transition-[text-decoration-color] duration-150 hover:decoration-current"
                  >
                    {chunks}
                  </Link>
                ),
              })}
            </p>
          </div>
          {/* The accordion opens one answer at a time, with its own motion
              (CSS, and a Safari fallback in the component). */}
          <FaqAccordion className="border-t border-[var(--dr-rule)] lg:col-span-8">
            {FAQS.map((faq) => (
              <details
                key={faq}
                name="krypta-faq"
                className="faq-item group border-b border-[var(--dr-rule)]"
              >
                <summary className="flex cursor-pointer list-none items-center justify-between gap-6 py-5 text-[18px] font-medium transition-colors duration-150 hover:text-[var(--dr-accent)] [&::-webkit-details-marker]:hidden">
                  {tk(`landing.faq.${faq}.q`)}
                  <span
                    aria-hidden="true"
                    className="flex size-7 shrink-0 items-center justify-center rounded-full bg-[var(--dr-lift)] text-base leading-none text-[var(--dr-accent)] transition-transform duration-500 ease-out group-open:rotate-45"
                  >
                    +
                  </span>
                </summary>
                <p className="faq-answer max-w-[58ch] pb-6 text-[var(--dr-dim)]">
                  {tk(`landing.faq.${faq}.a`)}
                </p>
              </details>
            ))}
          </FaqAccordion>
        </section>

        {/* The close: one lit panel, the last thing the page asks. */}
        <section className={WRAP}>
          <div className="relative isolate overflow-hidden rounded-[1.75rem] bg-[var(--dr-lift)] px-7 py-14 sm:px-12 lg:px-16 lg:py-20">
            <KryptaLogo
              aria-hidden="true"
              className="pointer-events-none absolute -end-10 -bottom-16 -z-10 h-72 w-auto text-[var(--dr-accent)] opacity-[0.07] lg:h-96"
            />
            <h2 className="max-w-[16ch] font-heading text-[clamp(2.25rem,4.4vw,4rem)] leading-[1] font-semibold tracking-[-0.035em] text-balance">
              {t("landing.cta.title")}
            </h2>
            <p className="mt-5 max-w-[42ch] text-[var(--dr-dim)]">
              {t("landing.cta.body")}
            </p>
            <div className="mt-9 flex flex-wrap items-center gap-x-7 gap-y-4">
              <Link href="/signup" className={BUTTON}>
                {t("landing.hero.create")}
              </Link>
              <Link href="/security" className={LINK}>
                {t("landing.cta.how")}
              </Link>
            </div>
          </div>
        </section>
      </main>

      <footer className={`${WRAP} pt-20 pb-10 text-[15px]`}>
        <div className="grid gap-12 md:grid-cols-12">
          <div className="md:col-span-5">
            <Link
              href="/"
              className="flex items-center gap-2 font-heading text-xl font-medium tracking-[-0.02em]"
            >
              <KryptaLogo className="h-6 w-auto text-[var(--dr-accent)]" />
              krypta
            </Link>
            <p className="mt-4 max-w-[34ch] text-[var(--dr-dim)]">
              {t("landing.footer.tagline")}
            </p>
          </div>
          <div className="grid grid-cols-3 gap-6 md:col-span-7">
            {footer.map((column) => (
              <div key={column.title}>
                <p className="font-medium">{column.title}</p>
                <ul className="mt-4 flex flex-col gap-2.5">
                  {column.links.map(([label, href]) => (
                    <li key={href}>
                      {href.startsWith("http") ? (
                        <a
                          href={href}
                          target="_blank"
                          rel="noopener noreferrer"
                          className={LINK}
                        >
                          {label}
                        </a>
                      ) : (
                        <Link href={href} className={LINK}>
                          {label}
                        </Link>
                      )}
                    </li>
                  ))}
                </ul>
              </div>
            ))}
          </div>
        </div>
        <div className="mt-16 flex flex-wrap items-center justify-between gap-4 border-t border-[var(--dr-rule)] pt-6 text-[var(--dr-dim)]">
          <span>{t("landing.footer.license")}</span>
          <div className="sm:hidden">
            <ThemeToggle />
          </div>
        </div>
      </footer>
    </div>
  )
}
