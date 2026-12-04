"use client"

import { useCallback, useEffect, useRef, useState } from "react"
import {
  animate,
  motion,
  useMotionValue,
  useReducedMotion,
  useTransform,
} from "motion/react"

/* The page's --ease-out token, for Motion. */
export const EASE_OUT = [0.23, 1, 0.32, 1] as const

/* The characters real ciphertext is written in: base64url, as every sealed
   answer on this page is. */
const CIPHER =
  "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"

/* The pace, the same for any text: a tick, the ciphertext alone for a
   moment, then the text revealed over a fixed time, several characters a
   tick when it is long. */
const TICK_MS = 30
const LEAD_TICKS = 2
const REVEAL_TICKS = 18

/* A random run of ciphertext, `length` characters long. */
function noise(length: number, random: () => number): string {
  let out = ""
  for (let i = 0; i < length; i++) {
    out += CIPHER[Math.floor(random() * CIPHER.length)]
  }
  return out
}

/* A random source seeded from the text, so the first frame the server sends
   and the first one the browser renders are the same string. */
function seeded(text: string): () => number {
  let state = 2166136261
  for (const char of text) {
    state = Math.imul(state ^ (char.codePointAt(0) ?? 0), 16777619)
  }
  return () => {
    state ^= state << 13
    state ^= state >>> 17
    state ^= state << 5
    return (state >>> 0) / 4294967296
  }
}

/*
 * Text that arrives as ciphertext and decrypts: a run of base64url, as long
 * as the text, which the real text replaces from its start one character at
 * a time while the rest keeps changing. In Arabic the joined text grows from
 * the right and the ciphertext sits to its left, as a left to right run.
 *
 * The ciphertext is drawn at its own width, not squeezed into the width of
 * the letter it will become, so the line can wrap differently while it
 * decrypts, and in Arabic, whose words wrap whole while the ciphertext breaks
 * anywhere, it can lose a line and gain it back. So the box holds its tallest
 * height while the text decrypts and eases down once, to the finished text's
 * height, when it is done. The height is written as an explicit value from
 * the first measurement, so the box cannot collapse before the animation
 * starts. Nothing is clipped while it settles, so marks below the line stay
 * visible.
 *
 * The real text is always there for assistive technology, and under reduced
 * motion it shows at once.
 */
export function RevealText({ text }: { text: string }) {
  const reduce = useReducedMotion()
  const length = Array.from(text).length
  // How many characters are revealed, and the ciphertext standing in for the
  // rest. The first frame is fully encrypted, from a seed both renders share.
  const [shown, setShown] = useState(0)
  const [cipher, setCipher] = useState(() => noise(length, seeded(text)))
  const root = useRef<HTMLSpanElement>(null)

  useEffect(() => {
    const el = root.current
    if (!el) return
    const total = Array.from(text).length
    const perTick = Math.max(1, Math.ceil(total / REVEAL_TICKS))
    let timer = 0
    let tick = 0
    const run = () => {
      tick += 1
      const revealed = Math.max(
        0,
        Math.min(total, (tick - LEAD_TICKS) * perTick)
      )
      setShown(revealed)
      setCipher(noise(total - revealed, Math.random))
      if (revealed < total) timer = window.setTimeout(run, TICK_MS)
    }
    // Under reduced motion the text shows at once; otherwise it starts once
    // on screen, so a stage further down decrypts when it is reached.
    const observer = new IntersectionObserver(([entry]) => {
      if (!entry.isIntersecting) return
      observer.disconnect()
      if (reduce) setShown(total)
      else run()
    })
    observer.observe(el)
    return () => {
      observer.disconnect()
      window.clearTimeout(timer)
    }
  }, [text, reduce])

  const done = shown >= length
  // -1 until the first measurement: the layout's own height until then.
  const height = useMotionValue(-1)
  const style = useTransform(height, (v) => (v < 0 ? "auto" : v))
  const inner = useRef<HTMLSpanElement | null>(null)
  const settled = useRef(false)
  const settle = useCallback(
    (next: number) => {
      const current = height.get()
      if (current < 0 || reduce) height.jump(next)
      // While decrypting, only ever grow: the drop waits for the end.
      else if (settled.current || next > current)
        animate(height, next, { duration: 0.5, ease: EASE_OUT })
    },
    [height, reduce]
  )
  const measure = useCallback(
    (el: HTMLSpanElement | null) => {
      inner.current = el
      if (!el) return
      const observer = new ResizeObserver(() => settle(el.offsetHeight))
      observer.observe(el)
      return () => observer.disconnect()
    },
    [settle]
  )
  // Done: ease to the finished text's height, which the observer may have
  // already reported while the drop was being held back.
  useEffect(() => {
    settled.current = done
    if (done && inner.current) settle(inner.current.offsetHeight)
  }, [done, settle])

  return (
    <motion.span ref={root} className="block" style={{ height: style }}>
      <span ref={measure} className="block">
        <span className="sr-only">{text}</span>
        <span aria-hidden="true">
          {Array.from(text).slice(0, shown).join("")}
          {!done && (
            <span dir="ltr" className="break-all text-[var(--dr-accent)]">
              {cipher}
            </span>
          )}
        </span>
      </span>
    </motion.span>
  )
}
