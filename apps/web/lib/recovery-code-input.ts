import { normalizeBase32 } from "@krypta/crypto"

const RECOVERY_CODE_CHARS = 32
const RECOVERY_CODE_GROUP = 4

/**
 * What the recovery code field shows for what the user typed.
 *
 * Once the crypto core is ready it normalizes as the user types: uppercases,
 * folds the visually confusable characters (I/L to 1, O to 0), and re-groups
 * into fours, so a lowercase, unhyphenated, or O-for-0 transcription is
 * accepted without the user having to notice.
 *
 * Before then it keeps the text exactly as typed. The normalizer runs in the
 * core, which instantiates asynchronously, and /recover can be the first page
 * in a fresh tab: formatting there would throw and drop the keystroke. The
 * page formats the kept text again the moment the core is ready, and the
 * recovery itself normalizes whatever it is given, so nothing is lost either
 * way.
 */
export function recoveryCodeInputValue(raw: string, ready: boolean): string {
  if (!ready) return raw
  const normalized = normalizeBase32(raw).slice(0, RECOVERY_CODE_CHARS)
  return (
    normalized.match(new RegExp(`.{1,${RECOVERY_CODE_GROUP}}`, "g")) ?? []
  ).join("-")
}
