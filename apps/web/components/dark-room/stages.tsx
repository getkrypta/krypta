"use client"

import { useCallback, useEffect, useRef, useState, type ReactNode } from "react"
import {
  AnimatePresence,
  motion,
  useMotionValueEvent,
  useReducedMotion,
  useScroll,
  useTransform,
} from "motion/react"
import { RevealText } from "@/components/dark-room/reveal-text"
import { useAppLanguage, useAppT } from "@/lib/app-i18n"
import {
  SAMPLE_RESPONSE,
  SAMPLE_SCHEMA,
  SHARE_FRAGMENT,
  SHARE_ORIGIN,
  SHARE_REQUEST,
} from "@/components/landing/samples"

/*
 * How it works, walked by the scroll: the section is a screen per stage
 * tall, its content pinned, and the stage follows how far through it the
 * reader has scrolled. The bar under it follows the scroll continuously, and
 * dragging it, the arrow keys, or a stage name scroll to that stage, so the
 * scroll stays the one source of truth. Each change crossfades with a short
 * rise in the direction of travel. While the section is pinned, one scroll
 * gesture moves exactly one stage (see useStageSteps). The stored values are real
 * (samples.ts); the share stage shows the address bar beside the request the
 * server receives, which carries no key.
 */

const LABEL = "mb-2.5 text-sm text-[var(--dr-dim)]"
const WELL = "rounded-xl bg-[var(--dr-deep)] px-4 py-3.5"
const CODE =
  "block rounded-xl bg-[var(--dr-deep)] px-4 py-3.5 font-mono text-[13.5px] leading-relaxed break-all"
/* Ciphertext runs to thousands of characters: three whole lines, then an
   ellipsis, rather than a box that cuts a line in half. The clamp sits on
   an inner span, because a clamped box still paints the next line into its
   own bottom padding. */
const STORED =
  "block rounded-xl bg-[var(--dr-deep)] px-4 py-3.5 font-mono text-[12.5px] leading-[1.7] break-all text-[var(--dr-accent)]"

interface Stage {
  name: string
  title: string
  say: string
  fragment: ReactNode
}

/* The four stages, in the page's language. The stored values stay as they
   are: ciphertext and a link read the same in every language. */
const STAGE_COUNT = 4

function useStages(): Stage[] {
  const t = useAppT()
  const responses = [
    t("landing.samples.a"),
    t("landing.samples.b"),
    t("landing.samples.c"),
  ]
  return [
    {
      name: t("landing.stages.build.name"),
      title: t("landing.stages.build.title"),
      say: t("landing.stages.build.say"),
      fragment: (
        <>
          <p className={LABEL}>{t("landing.stages.build.label")}</p>
          <div className="flex flex-col gap-2.5">
            {(
              [
                ["q1", "t1"],
                ["q2", "t2"],
              ] as const
            ).map(([label, type]) => (
              <p key={label} className={`${WELL} flex justify-between gap-4`}>
                {t(`landing.stages.build.${label}`)}
                <span className="text-sm text-[var(--dr-dim)]">
                  {t(`landing.stages.build.${type}`)}
                </span>
              </p>
            ))}
          </div>
          <p className={`${LABEL} mt-5`}>{t("landing.stages.build.saved")}</p>
          <code aria-hidden="true" dir="ltr" className={STORED}>
            <span className="line-clamp-3">{SAMPLE_SCHEMA}</span>
          </code>
        </>
      ),
    },
    {
      name: t("landing.stages.share.name"),
      title: t("landing.stages.share.title"),
      say: t("landing.stages.share.say"),
      fragment: (
        <>
          <p className={LABEL}>{t("landing.stages.share.bar")}</p>
          <code dir="ltr" className={CODE}>
            <span className="text-[var(--dr-dim)]">{SHARE_ORIGIN}</span>
            <span className="rounded-sm bg-[var(--dr-accent)]/15 text-[var(--dr-accent)]">
              {SHARE_FRAGMENT}
            </span>
          </code>
          <p className={`${LABEL} mt-5`}>
            {t("landing.stages.share.receives")}
          </p>
          <code dir="ltr" className={CODE}>
            {SHARE_REQUEST}
          </code>
        </>
      ),
    },
    {
      name: t("landing.stages.respond.name"),
      title: t("landing.stages.respond.title"),
      say: t("landing.stages.respond.say"),
      fragment: (
        <>
          <p className={LABEL}>{t("landing.stages.respond.writes")}</p>
          <p className={WELL}>{responses[0]}</p>
          <p className={`${LABEL} mt-5`}>
            {t("landing.stages.respond.stored")}
          </p>
          <code aria-hidden="true" dir="ltr" className={STORED}>
            <span className="line-clamp-3">{SAMPLE_RESPONSE}</span>
          </code>
        </>
      ),
    },
    {
      name: t("landing.stages.decrypt.name"),
      title: t("landing.stages.decrypt.title"),
      say: t("landing.stages.decrypt.say"),
      fragment: (
        <>
          <p className={LABEL}>{t("landing.stages.decrypt.opened")}</p>
          <div className="flex flex-col gap-2.5">
            {responses.map((answer) => (
              <p key={answer} className={WELL}>
                <RevealText text={answer} />
              </p>
            ))}
          </div>
        </>
      ),
    },
  ]
}

/* The page's --ease-out token, for Motion. */
const EASE_OUT = [0.23, 1, 0.32, 1] as const
const DURATION = 0.45

export function Stages() {
  const track = useRef<HTMLDivElement>(null)
  const reduce = useReducedMotion()
  const [index, setIndex] = useState(0)
  // +1 when the reader scrolls on, -1 when they scroll back: content enters
  // from the side the reader is travelling towards.
  const [direction, setDirection] = useState(1)
  const stages = useStages()
  const stage = stages[index]
  // In Arabic the line fills from the right and the labels hang from it.
  const rtl = useAppLanguage() === "ar"
  const t = useAppT()

  // How far through the pinned stretch the reader is, 0 to 1, read straight
  // from the scroll: the bar follows it continuously, and the
  // stage changes only when it crosses a quarter.
  const { scrollYProgress } = useScroll({
    target: track,
    offset: ["start start", "end end"],
  })
  const shown = useRef(0)
  useMotionValueEvent(scrollYProgress, "change", (through) => {
    const next = Math.min(STAGE_COUNT - 1, Math.floor(through * STAGE_COUNT))
    if (next === shown.current) return
    setDirection(next > shown.current ? 1 : -1)
    shown.current = next
    setIndex(next)
  })
  // Each stage rests at the middle of its stretch (goTo), so the raw scroll
  // never reaches 0 or 1 at a stage. The bar is drawn in stage positions
  // instead: the first stage at its start, the last at its end, and the
  // ones between at even steps, each under its own label.
  const filled = useTransform(scrollYProgress, (v) => {
    const at = (v * STAGE_COUNT - 0.5) / (STAGE_COUNT - 1)
    const clamped = Math.min(1, Math.max(0, at))
    const rest = `${(1 - clamped) * 100}%`
    return rtl
      ? `inset(0 0 0 ${rest} round 999px)`
      : `inset(0 ${rest} 0 0 round 999px)`
  })

  /* Scrolls to the middle of a stage's stretch, so the stage it lands on is
     the one asked for, whatever rounding the browser applies. */
  function goTo(i: number) {
    const el = track.current
    if (!el) return
    const run = el.offsetHeight - window.innerHeight
    const top = el.getBoundingClientRect().top + window.scrollY
    window.scrollTo({
      top: top + (run * (i + 0.5)) / STAGE_COUNT,
      behavior: reduce ? "auto" : "smooth",
    })
  }

  useStageSteps(track, shown, goTo)

  // The panel's height follows the stage that is arriving, measured and
  // animated as a number: during a swap the leaving and arriving stages share
  // one grid cell, so without this the panel would hold the taller of the two
  // and then snap when the old one left.
  const [panelHeight, setPanelHeight] = useState<number | null>(null)
  const measure = useCallback((el: HTMLDivElement | null) => {
    if (!el) return
    const observer = new ResizeObserver(() => setPanelHeight(el.offsetHeight))
    observer.observe(el)
    return () => observer.disconnect()
  }, [])

  // Under reduced motion the content still crossfades, without travel.
  const rise = reduce ? 0 : 20
  const swap = {
    initial: (d: number) => ({ opacity: 0, y: d * rise }),
    animate: { opacity: 1, y: 0 },
    exit: (d: number) => ({ opacity: 0, y: d * -rise }),
  }
  const transition = { duration: DURATION, ease: EASE_OUT }

  return (
    <div ref={track} style={{ height: `${STAGE_COUNT * 85}svh` }}>
      <div className="sticky top-0 flex min-h-svh flex-col justify-center py-16">
        <div className="grid gap-8 lg:grid-cols-2 lg:gap-[4.5rem]">
          {/* Outgoing and incoming share one grid cell, so they cross over
              each other instead of pushing the layout. */}
          <div aria-live="polite" className="grid">
            <AnimatePresence initial={false} custom={direction}>
              <motion.div
                key={stage.name}
                custom={direction}
                variants={swap}
                initial="initial"
                animate="animate"
                exit="exit"
                transition={transition}
                className="[grid-area:1/1]"
              >
                <h3 className="font-heading text-[clamp(2.25rem,4.6vw,4.75rem)] leading-none font-semibold tracking-[-0.035em] lg:min-h-[2.1em]">
                  {stage.title}
                </h3>
                <p className="mt-5 max-w-[36ch] text-[var(--dr-dim)]">
                  {stage.say}
                </p>
              </motion.div>
            </AnimatePresence>
          </div>
          <motion.div
            initial={false}
            animate={panelHeight === null ? undefined : { height: panelHeight }}
            transition={transition}
            className="grid min-h-[19rem] overflow-hidden rounded-[1.25rem] bg-[var(--dr-lift)]"
          >
            <AnimatePresence initial={false} custom={direction}>
              <motion.div
                key={stage.name}
                custom={direction}
                variants={swap}
                initial="initial"
                animate="animate"
                exit="exit"
                transition={{ ...transition, delay: reduce ? 0 : 0.06 }}
                ref={measure}
                className="self-start p-6 [grid-area:1/1]"
              >
                {stage.fragment}
              </motion.div>
            </AnimatePresence>
          </motion.div>
        </div>

        <div className="mt-12">
          {/* The bar follows the scroll continuously; the range input over
              it stays for the keyboard and for dragging, and moves the
              scroll, which moves the bar. */}
          <div className="relative h-6">
            <input
              type="range"
              min={0}
              max={STAGE_COUNT - 1}
              step={1}
              value={index}
              aria-label={t("landing.stages.slider")}
              aria-valuetext={stage.name}
              onChange={(event) => goTo(Number(event.target.value))}
              className="peer absolute inset-0 z-10 w-full cursor-pointer opacity-0"
            />
            {/* Clipped rather than scaled, so the rounded end keeps its
                shape at every length. */}
            <div className="absolute inset-x-0 top-1/2 h-[3px] -translate-y-1/2 rounded-full bg-[var(--dr-lift2)] outline-offset-[10px] peer-focus-visible:outline-2 peer-focus-visible:outline-[var(--dr-accent)]">
              <motion.div
                className="h-full rounded-full bg-[var(--dr-ink)]"
                style={{ clipPath: filled }}
              />
            </div>
          </div>
          <div className="relative mt-2 h-6 text-[15px]">
            {stages.map((s, i) => {
              const at = i / (STAGE_COUNT - 1)
              // The ends sit flush with the line, the others centred on
              // their stop.
              const shift = i === 0 ? 0 : i === STAGE_COUNT - 1 ? -100 : -50
              return (
                <button
                  key={s.name}
                  type="button"
                  onClick={() => goTo(i)}
                  style={{
                    insetInlineStart: `${at * 100}%`,
                    transform: `translateX(${rtl ? -shift : shift}%)`,
                  }}
                  className={`absolute top-0 whitespace-nowrap transition-colors duration-200 ease-out ${
                    i === index
                      ? "text-[var(--dr-ink)]"
                      : "text-[var(--dr-dim)] hover:text-[var(--dr-ink)]"
                  }`}
                >
                  {s.name}
                </button>
              )
            })}
          </div>
        </div>
      </div>
    </div>
  )
}

/* How long a step's scroll is given before another may start, and a pause
   in wheel events that always ends a gesture. A pause alone is not enough:
   a trackpad keeps sending events through its momentum for a second or
   more, and a second swipe made during that tail must still count, so
   onWheel also starts a gesture when the scroll speeds up again after it
   had been slowing, or reverses. */
const STEP_MS = 650
const QUIET_MS = 120
const SWIPE_PX = 40

/*
 * While the section is pinned, a wheel or swipe moves exactly one stage
 * rather than however far the gesture would have scrolled. Before the first
 * stage and past the last the page scrolls as usual, so the section never
 * traps the reader. Keys, the scrollbar and the slider are left alone.
 */
function useStageSteps(
  track: React.RefObject<HTMLDivElement | null>,
  shown: React.RefObject<number>,
  goTo: (i: number) => void
) {
  const go = useRef(goTo)
  useEffect(() => {
    go.current = goTo
  })

  useEffect(() => {
    let lockedUntil = 0
    let lastWheel = 0
    let lastDirection = 0
    let lastSize = 0
    let peak = 0
    let slowing = false
    // Whether the gesture under way has taken a step. Its momentum is then
    // absorbed even past the last stage, so leaving takes a new swipe rather
    // than the tail of the one that arrived.
    let stepped = false
    let touchY: number | null = null

    // The stage a gesture in this direction moves to, or null when the page
    // should scroll normally.
    function target(direction: number): number | null {
      const el = track.current
      if (!el) return null
      const box = el.getBoundingClientRect()
      const pinned = box.top <= 1 && box.bottom >= window.innerHeight - 1
      if (!pinned) return null
      const next = shown.current + direction
      if (next < 0 || next >= STAGE_COUNT) return null
      return next
    }

    function step(direction: number): boolean {
      const next = target(direction)
      if (next === null) return false
      const now = performance.now()
      if (now >= lockedUntil) {
        lockedUntil = now + STEP_MS
        go.current(next)
      }
      return true
    }

    function onWheel(event: WheelEvent) {
      if (event.ctrlKey || Math.abs(event.deltaY) < Math.abs(event.deltaX)) {
        return
      }
      const now = performance.now()
      const direction = Math.sign(event.deltaY)
      const size = Math.abs(event.deltaY)
      // A swipe only speeds up until it lifts, then its momentum only slows
      // down; speeding up again after slowing is a new swipe.
      const sameGesture =
        now - lastWheel < QUIET_MS &&
        direction === lastDirection &&
        !(slowing && size > lastSize * 1.5 && size > 8)
      if (sameGesture) {
        peak = Math.max(peak, size)
        if (size < peak * 0.7) slowing = true
      } else {
        peak = size
        slowing = false
        stepped = false
      }
      lastWheel = now
      lastDirection = direction
      lastSize = size
      if (sameGesture && stepped) {
        event.preventDefault()
        return
      }
      if (direction === 0 || target(direction) === null) return
      event.preventDefault()
      // Only a fresh gesture steps. One still going (a trackpad's momentum,
      // a spun wheel, or the scroll that carried the reader in) is absorbed,
      // so it can neither take a second step nor skip the first stage.
      if (sameGesture) return
      stepped = step(direction)
    }

    function onTouchStart(event: TouchEvent) {
      touchY = event.touches[0]?.clientY ?? null
    }
    function onTouchMove(event: TouchEvent) {
      if (touchY === null) return
      const dy = touchY - (event.touches[0]?.clientY ?? touchY)
      if (Math.abs(dy) < 4) return
      if (target(Math.sign(dy)) !== null) event.preventDefault()
    }
    function onTouchEnd(event: TouchEvent) {
      if (touchY === null) return
      const dy = touchY - (event.changedTouches[0]?.clientY ?? touchY)
      touchY = null
      if (Math.abs(dy) >= SWIPE_PX) step(Math.sign(dy))
    }

    window.addEventListener("wheel", onWheel, { passive: false })
    window.addEventListener("touchstart", onTouchStart, { passive: true })
    window.addEventListener("touchmove", onTouchMove, { passive: false })
    window.addEventListener("touchend", onTouchEnd, { passive: true })
    return () => {
      window.removeEventListener("wheel", onWheel)
      window.removeEventListener("touchstart", onTouchStart)
      window.removeEventListener("touchmove", onTouchMove)
      window.removeEventListener("touchend", onTouchEnd)
    }
  }, [track, shown])
}
