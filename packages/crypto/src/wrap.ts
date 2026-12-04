import { requireCore } from "./runtime";

export function wrapKey(rawKeyBase64: string, masterKeyBase64: string): string {
  return requireCore().wrapKey(rawKeyBase64, masterKeyBase64);
}

export function unwrapKey(wrappedBase64: string, masterKeyBase64: string): string {
  return requireCore().unwrapKey(wrappedBase64, masterKeyBase64);
}
