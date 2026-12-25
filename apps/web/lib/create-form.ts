import type { FormSettings, FormTheme, Question } from "@krypta/crypto"
import { ensureFormsReady, newFormRequest } from "@krypta/crypto/forms"
import { apiFetch } from "./api"
import type { AnswerKey } from "./quiz"

/**
 * Creates a form with brand-new keys. The one place a form is born, shared by
 * New form and Duplicate so the key handling exists once.
 */
export interface CreateFormInput {
  accountKey: string
  title: string
  description?: string
  questions: Question[]
  theme: FormTheme
  settings: FormSettings
  answerKey: AnswerKey | null
  allowResponseEditing: boolean
  acceptingResponses: boolean
  closesAt: string | null
  maxResponses: number | null
  notifyOnResponse: boolean
}

/**
 * Every string with each unpaired surrogate replaced by U+FFFD. JSON.stringify
 * writes a lone surrogate as an escape such as `\ud83d`, which the core's JSON
 * reader refuses, so a form holding one (an existing form being duplicated
 * can) would fail to create. U+FFFD is what the TypeScript that built this
 * request before stored in its place, since TextEncoder replaces it the same
 * way. `toWellFormed` is missing from older browsers the app still supports.
 */
function wellFormed(_key: string, value: unknown): unknown {
  if (typeof value !== "string") return value
  if (typeof value.toWellFormed === "function") return value.toWellFormed()
  return value.replace(/[\uD800-\uDBFF][\uDC00-\uDFFF]|[\uD800-\uDFFF]/g, (unit) =>
    unit.length === 2 ? unit : "\uFFFD"
  )
}

/**
 * The keys and the request body are built in the Rust core, the same code the
 * command-line client runs, through the crypto package's forms module, the
 * only one this needs: it generates the form data key and the form key pair,
 * commits the schema to that public key (so a key swapped in the database is
 * refused), wraps both keys under a key made from
 * the account key and the form id, and seals any answer key
 * under the quiz key rather than the form data key, which is the one in the
 * link. The form goes to the core as JSON, so its numbers keep their exact
 * values, and the body comes back as the JSON that is posted.
 */
export async function createForm(
  input: CreateFormInput
): Promise<{ id: string; formDataKey: string }> {
  await ensureFormsReady()

  const { accountKey, ...formStart } = input
  const { bodyJson, formDataKey } = newFormRequest(
    JSON.stringify(formStart, wellFormed),
    accountKey,
    crypto.randomUUID()
  )

  const { id } = await apiFetch<{ id: string }>("/forms", {
    method: "POST",
    body: bodyJson,
  })

  return { id, formDataKey }
}
