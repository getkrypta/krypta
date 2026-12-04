import { requireCore } from "./runtime";

export function encodeBase32(bytes: Uint8Array): string {
  return requireCore().encodeBase32(bytes);
}

/** Uppercases, drops grouping characters, and folds I/L to 1 and O to 0. */
export function normalizeBase32(text: string): string {
  return requireCore().normalizeBase32(text);
}
