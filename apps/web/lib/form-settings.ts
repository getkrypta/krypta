import type { FormSettings } from "@krypta/crypto"
import format from "../../../packages/forms-core/form-format.json"

export const DEFAULT_FORM_SETTINGS: FormSettings = format.defaultFormSettings

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value)
}

export function normalizeFormSettings(value: unknown): FormSettings {
  if (!isRecord(value)) return { ...DEFAULT_FORM_SETTINGS }
  return {
    allowMultipleResponses:
      typeof value.allowMultipleResponses === "boolean"
        ? value.allowMultipleResponses
        : DEFAULT_FORM_SETTINGS.allowMultipleResponses,
    confirmationMessage:
      typeof value.confirmationMessage === "string" &&
      value.confirmationMessage.trim() !== ""
        ? value.confirmationMessage
        : undefined,
  }
}

/** The largest response cap the API stores: a Postgres `integer`. */
export const MAX_RESPONSES_LIMIT: number = format.maxResponsesLimit

/** Whether a response cap is one the API accepts: a whole number, 1 or more. */
export function isValidMaxResponses(value: number): boolean {
  return Number.isInteger(value) && value >= 1 && value <= MAX_RESPONSES_LIMIT
}
