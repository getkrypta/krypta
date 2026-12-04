/*
 * Loads the second wasm module, krypta-core-forms-wasm: the markdown form
 * reader and the create-form request. Only a form creator's pages need it, so
 * it is a module of its own rather than part of the core every page loads, a
 * respondent's and sign-in's included. It is readied with exactly the core's
 * rules (`moduleReadiness` in runtime.ts): once, shared, retried after a
 * failure, and refused inside a server.
 */
import init, * as bindings from "./generated/krypta_core_forms_wasm.js";
import { moduleReadiness, type WasmSource } from "./runtime";

export type FormsModule = typeof bindings;

// The one place this module's location is named, written out literally so the
// bundler finds and serves it.
const FORMS_WASM_URL = new URL("./generated/krypta_core_forms_wasm_bg.wasm", import.meta.url);

const forms = moduleReadiness(init, FORMS_WASM_URL);

/**
 * Instantiates the forms module once. Concurrent callers share the one
 * instantiation, and a failed one is forgotten so a later call tries again.
 * Independent of `ensureCryptoReady()`: a caller that also uses the core
 * readies both.
 */
export function ensureFormsReady(source?: WasmSource): Promise<void> {
  return forms.ensure(source);
}

/** The instantiated forms module, for its wrappers. Never exported publicly. */
export function requireForms(): FormsModule {
  if (!forms.isReady()) throw new Error("the forms module is not ready");
  return bindings;
}
