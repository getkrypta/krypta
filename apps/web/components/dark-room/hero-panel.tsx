"use client"

import { useEffect, useRef, useState } from "react"
import { ensureCryptoReady, generateSealKeyPair, sealBox } from "@krypta/crypto"
import SpotlightCard from "@/components/react-bits/SpotlightCard"
import { useLightRoom } from "@/components/dark-room/theme"
import { useAppT } from "@/lib/app-i18n"

/*
 * The lit thing on the first screen: an answer types itself on one side and
 * its real seal appears on the other, answer after answer. The seal is the
 * product's own (a fresh X-Wing keypair, the padded KEM-DEM seal a response
 * row holds), made here and sent nowhere. Under reduced motion the first
 * answer sits typed and sealed.
 */
const TYPE_MS = 42
const HOLD_MS = 2600

export function HeroPanel() {
  const t = useAppT()
  const light = useLightRoom()
  // Joined into one string so the effect below restarts only when the
  // language does, not on every render.
  const samples = [
    t("landing.samples.a"),
    t("landing.samples.b"),
    t("landing.samples.d"),
    t("landing.samples.c"),
  ].join("\n")
  const [typed, setTyped] = useState("")
  const [sealed, setSealed] = useState("")
  const key = useRef<string | null>(null)

  useEffect(() => {
    let cancelled = false
    let timer = 0
    const reduced = window.matchMedia(
      "(prefers-reduced-motion: reduce)"
    ).matches
    const sealOf = async (text: string) => {
      await ensureCryptoReady()
      key.current ??= generateSealKeyPair().publicKey
      return sealBox(text, key.current)
    }
    const play = (index: number) => {
      const list = samples.split("\n")
      const text = list[index % list.length]
      if (reduced) {
        setTyped(text)
        void sealOf(text)
          .then((s) => !cancelled && setSealed(s))
          .catch(() => {})
        return
      }
      setSealed("")
      let n = 0
      const step = () => {
        if (cancelled) return
        n += 1
        setTyped(text.slice(0, n))
        if (n < text.length) {
          timer = window.setTimeout(step, TYPE_MS)
          return
        }
        void sealOf(text)
          .then((s) => {
            if (cancelled) return
            setSealed(s)
            timer = window.setTimeout(() => play(index + 1), HOLD_MS)
          })
          .catch(() => {})
      }
      step()
    }
    play(0)
    return () => {
      cancelled = true
      window.clearTimeout(timer)
    }
  }, [samples])

  return (
    <SpotlightCard
      theme={light ? "light" : "dark"}
      spotlightColor={
        light ? "rgba(53, 99, 67, 0.12)" : "rgba(133, 202, 152, 0.18)"
      }
      className="mx-auto w-full max-w-3xl rounded-[1.375rem] bg-[var(--dr-lift)] p-6 text-start sm:p-7"
    >
      <div className="grid gap-5 sm:grid-cols-2">
        <div>
          <p className="mb-2.5 text-sm text-[var(--dr-dim)]">
            {t("landing.hero.writes")}
          </p>
          <p
            dir="auto"
            className="h-36 rounded-2xl bg-[var(--dr-deep)] p-4 text-lg leading-snug text-[var(--dr-ink)]"
          >
            {typed}
            <span
              aria-hidden="true"
              className="ms-0.5 inline-block h-[1.1em] w-0.5 translate-y-1 animate-caret-blink bg-[var(--dr-accent)]"
            />
          </p>
        </div>
        <div>
          <p className="mb-2.5 text-sm text-[var(--dr-dim)]">
            {t("landing.hero.stores")}
          </p>
          <p
            aria-hidden="true"
            dir="ltr"
            className="h-36 overflow-hidden rounded-2xl bg-[var(--dr-deep)] p-4 font-mono text-[12.5px] leading-[1.7] break-all text-[var(--dr-accent)]"
          >
            <span
              className="transition-opacity duration-500"
              style={{ opacity: sealed ? 1 : 0 }}
            >
              {sealed}
            </span>
          </p>
        </div>
      </div>
    </SpotlightCard>
  )
}
