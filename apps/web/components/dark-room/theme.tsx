"use client"

import { useSyncExternalStore } from "react"
import { useTheme } from "next-themes"
import DarkVeil from "@/components/react-bits/DarkVeil"
import Noise from "@/components/react-bits/Noise"

/*
 * The few things on the dark room page that take a colour rather than a CSS
 * variable (a WebGL shader, a spring-animated switch, a spotlight's palette)
 * read the theme here. The server renders the dark values, and hydration has
 * to render the same ones: next-themes already knows the theme on the
 * client's first render, and React does not repair an attribute that
 * differs during hydration, so answering early left the server's dark
 * styles in place under a light page. The real theme follows right after.
 */
const noSubscription = () => () => {}

export function useLightRoom(): boolean {
  const hydrated = useSyncExternalStore(
    noSubscription,
    () => true,
    () => false
  )
  const light = useTheme().resolvedTheme === "light"
  return hydrated && light
}

/** The light drifting behind the hero: green on black, or soft on paper. */
export function RoomVeil() {
  const light = useLightRoom()
  return (
    <DarkVeil
      color={light ? "#85ca98" : "#356343"}
      lightMode={light}
      speed={0.35}
      brightness={light ? 0.7 : 0.9}
    />
  )
}

/** A faint film grain over the page, fainter still on the light ground. */
export function RoomNoise() {
  return <Noise opacity={useLightRoom() ? 0.03 : 0.05} fixed zIndex={60} />
}
