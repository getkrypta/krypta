const UUID = "[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}"
const BARE_ID = new RegExp(`^${UUID}$`, "i")
const FORM_PATH = new RegExp(`/(?:f|dashboard)/(${UUID})(?:/|$)`, "i")

/**
 * A pasted link without its fragment. What follows the # in a form link is
 * the key that opens the form, and an administrator must never hold it, so it
 * is cut before anything else looks at the text.
 */
export function withoutFragment(input: string): string {
  return input.split("#", 1)[0]
}

/**
 * The form id in a pasted link, or in a bare id, and nothing else from it.
 *
 * Any host is accepted: an id that is not on this instance is answered by the
 * server's 404, and a report may quote an address the instance no longer uses.
 */
export function formIdFromLink(input: string): string | null {
  const text = withoutFragment(input).split("?", 1)[0].trim()
  if (BARE_ID.test(text)) return text.toLowerCase()
  return FORM_PATH.exec(text)?.[1].toLowerCase() ?? null
}
