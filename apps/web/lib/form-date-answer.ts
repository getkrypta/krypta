/*
 * A date question's answer is the string `YYYY-MM-DD`, the format the native
 * date input produced before the form had its own calendar. Drafts, the
 * response view, the CSV export and search all read that string, so it must
 * not change shape.
 *
 * Both directions go through the local year, month and day. `toISOString()`
 * and `new Date("YYYY-MM-DD")` both work in UTC, which moves the day by one
 * for anyone far enough from Greenwich.
 */

const DATE_ANSWER = /^(\d{4})-(\d{2})-(\d{2})$/

/** The stored answer as a local date, or undefined when it is not one. */
export function parseDateAnswer(value: string | undefined): Date | undefined {
  const match = value ? DATE_ANSWER.exec(value) : null
  if (!match) return undefined
  const [year, month, day] = [Number(match[1]), Number(match[2]), Number(match[3])]
  const date = new Date(year, month - 1, day)
  // new Date rolls 2026-02-31 over into March; that is not the answer given.
  if (
    date.getFullYear() !== year ||
    date.getMonth() !== month - 1 ||
    date.getDate() !== day
  )
    return undefined
  return date
}

/** A picked local date as the stored answer. */
export function formatDateAnswer(date: Date): string {
  const year = String(date.getFullYear()).padStart(4, "0")
  const month = String(date.getMonth() + 1).padStart(2, "0")
  const day = String(date.getDate()).padStart(2, "0")
  return `${year}-${month}-${day}`
}

/**
 * The answer as the respondent reads it: Western digits and the Gregorian
 * calendar in every language, as the rest of the product shows dates, so the
 * date on screen is the date in the response.
 */
export function displayDateAnswer(date: Date, language: string): string {
  return new Intl.DateTimeFormat(`${language}-u-nu-latn-ca-gregory`, {
    dateStyle: "long",
  }).format(date)
}
