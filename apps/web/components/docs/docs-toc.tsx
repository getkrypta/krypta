"use client"

import { useEffect, useRef, useState } from "react"
import { motion } from "motion/react"
import {
  spring,
  useShouldReduceMotion,
  useTempoTransition,
} from "@animate-ui/react/utils/motion"

/*
 * "On this page", following the reader: the section being read is marked by
 * one bar on the rail that slides to it on Animate UI's selection spring,
 * sized to the link with a scale rather than a height, and the link's text
 * turns to the ink on the colour token. A section counts as being read once
 * its heading passes just under the sticky header; at the foot of the page,
 * the last one does. Under reduced motion the bar jumps.
 */
const READ_LINE = 120

export function DocsToc({
  label,
  sections,
}: {
  label: string
  sections: { id: string; title: string }[]
}) {
  const [active, setActive] = useState(0)
  const links = useRef<(HTMLAnchorElement | null)[]>([])
  const list = useRef<HTMLUListElement>(null)
  const [bar, setBar] = useState<{ y: number; height: number } | null>(null)
  const glide = useTempoTransition(spring.selection)
  const reduce = useShouldReduceMotion()

  // Which section is being read, on scroll, at most once a frame.
  useEffect(() => {
    let frame = 0
    const read = () => {
      frame = 0
      const atEnd =
        window.innerHeight + window.scrollY >=
        document.documentElement.scrollHeight - 2
      let current = 0
      sections.forEach((section, i) => {
        const el = document.getElementById(section.id)
        if (el && el.getBoundingClientRect().top <= READ_LINE) current = i
      })
      setActive(atEnd ? sections.length - 1 : current)
    }
    const onScroll = () => {
      if (!frame) frame = requestAnimationFrame(read)
    }
    read()
    window.addEventListener("scroll", onScroll, { passive: true })
    window.addEventListener("resize", onScroll)
    return () => {
      window.removeEventListener("scroll", onScroll)
      window.removeEventListener("resize", onScroll)
      cancelAnimationFrame(frame)
    }
  }, [sections])

  // Where the bar sits: the active link's offset and height inside the list,
  // measured again if the list reflows.
  useEffect(() => {
    const place = () => {
      const link = links.current[active]
      if (link) setBar({ y: link.offsetTop, height: link.offsetHeight })
    }
    place()
    const el = list.current
    if (!el) return
    const observer = new ResizeObserver(place)
    observer.observe(el)
    return () => observer.disconnect()
  }, [active])

  return (
    <nav
      aria-label={label}
      className="sticky top-20 hidden h-fit w-52 shrink-0 xl:block"
    >
      <p className="text-sm font-medium">{label}</p>
      <ul
        ref={list}
        className="relative mt-3 flex flex-col border-s border-border text-sm"
      >
        {bar && (
          // A 1px bar scaled to the link's height, from its top edge.
          <motion.span
            aria-hidden="true"
            initial={false}
            animate={{ y: bar.y, scaleY: bar.height }}
            transition={reduce ? { duration: 0 } : glide}
            className="absolute -start-px top-0 h-px w-0.5 origin-top bg-foreground"
          />
        )}
        {sections.map((section, i) => (
          <li key={section.id}>
            <a
              ref={(node) => {
                links.current[i] = node
              }}
              href={`#${section.id}`}
              aria-current={i === active ? "location" : undefined}
              className={`relative z-10 block py-1 ps-4 transition-colors duration-200 ease-[cubic-bezier(0.25,0.1,0.25,1)] ${
                i === active
                  ? "text-foreground"
                  : "text-muted-foreground hover:text-foreground"
              }`}
            >
              {section.title}
            </a>
          </li>
        ))}
      </ul>
    </nav>
  )
}
