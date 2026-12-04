"use client"

import { useRef, useState } from "react"
import { ensureCryptoReady, generateSealKeyPair, sealBox } from "@krypta/crypto"
import HoldButton from "@/components/react-bits/HoldButton"
import { useAppFormat, useAppT } from "@/lib/app-i18n"

/*
 * You write on the dark half; holding the button seals it, for real, in this
 * browser, and the light half shows what our server would keep. Typing again
 * clears the seal. The input stops at 200 characters, far under the 1,019
 * bytes padding holds to one size, so the length shown never moves.
 */
export function WriteStore() {
  const format = useAppFormat()
  const t = useAppT()
  const [answer, setAnswer] = useState(() => t("landing.samples.c"))
  const [sealed, setSealed] = useState<string | null>(null)
  const [round, setRound] = useState(0)
  const key = useRef<string | null>(null)

  async function seal() {
    try {
      await ensureCryptoReady()
      key.current ??= generateSealKeyPair().publicKey
      setSealed(sealBox(answer, key.current))
    } catch {
      // A core that fails to load leaves the field as it was.
    }
  }

  return (
    <div className="grid lg:grid-cols-2">
      <div className="relative flex min-h-[62svh] flex-col bg-[var(--dr-deep)] px-6 py-10 sm:px-12 lg:min-h-[40rem] lg:px-[4.5rem] lg:py-16">
        <label htmlFor="dr-answer" className="text-sm text-[var(--dr-dim)]">
          {t("landing.write.label")}
        </label>
        <textarea
          id="dr-answer"
          dir="auto"
          value={answer}
          maxLength={200}
          onChange={(event) => {
            setAnswer(event.target.value)
            if (sealed !== null) {
              setSealed(null)
              setRound((r) => r + 1)
            }
          }}
          className="mt-4 h-48 w-full max-w-[34ch] resize-none rounded-sm bg-transparent font-heading text-[clamp(1.375rem,2vw,1.75rem)] leading-snug font-medium tracking-[-0.01em] text-[var(--dr-ink)] outline-none focus-visible:outline-2 focus-visible:outline-offset-8 focus-visible:outline-[var(--dr-accent)]"
        />
        <h2 className="mt-auto pt-10 font-heading text-[clamp(2.5rem,5vw,5rem)] leading-none font-semibold tracking-[-0.035em] text-[var(--dr-ink)]">
          {t("landing.write.you")}
        </h2>
      </div>
      <div className="relative flex min-h-[62svh] flex-col bg-[var(--dr-lift2)] px-6 py-10 sm:px-12 lg:min-h-[40rem] lg:px-[4.5rem] lg:py-16">
        <p className="text-sm text-[var(--dr-dim)]">
          {t("landing.write.keep")}
        </p>
        <p
          aria-live="polite"
          dir={sealed ? "ltr" : undefined}
          className={
            sealed
              ? "mt-4 h-52 max-w-[31rem] overflow-hidden font-mono text-[13px] leading-[1.7] break-all text-[var(--dr-accent)]"
              : "mt-4 text-lg text-[var(--dr-dim)]"
          }
        >
          {sealed ?? t("landing.write.nothing")}
        </p>
        {sealed && (
          <p className="mt-5 flex gap-7 text-[15px] text-[var(--dr-dim)]">
            <span>
              {t("landing.write.length")}{" "}
              <b className="font-medium text-[var(--dr-ink)] tabular-nums">
                {format.number(sealed.length)}
              </b>
            </span>
            <span>
              {t("landing.write.readable")}{" "}
              <b className="font-medium text-[var(--dr-ink)]">
                {t("landing.write.none")}
              </b>
            </span>
          </p>
        )}
        <div className="mt-7">
          <HoldButton
            key={round}
            backgroundColor="var(--dr-btn)"
            textColor="var(--dr-btn-ink)"
            fillColor="var(--dr-accent)"
            fillTextColor="var(--dr-on-accent)"
            doneLabel={t("landing.write.sealed")}
            hint={t("landing.write.holdHint")}
            holdTime={1100}
            onHold={() => void seal()}
          >
            {t("landing.write.hold")}
          </HoldButton>
        </div>
        <h2 className="mt-auto pt-10 font-heading text-[clamp(2.5rem,5vw,5rem)] leading-none font-semibold tracking-[-0.035em] text-[var(--dr-accent)]">
          {t("landing.write.we")}
        </h2>
      </div>
    </div>
  )
}
