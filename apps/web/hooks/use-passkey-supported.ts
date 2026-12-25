import { useSyncExternalStore } from "react"

const subscribe = () => () => {}

/**
 * Whether this browser has passkeys at all. False on the server and during
 * hydration, so the first client render agrees with the server's.
 */
export function usePasskeySupported(): boolean {
  return useSyncExternalStore(
    subscribe,
    () => !!window.PublicKeyCredential,
    () => false
  )
}
