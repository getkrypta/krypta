/*
 * Loads the Rust client core, compiled to WebAssembly, and holds the one
 * instance every wrapper function calls into.
 *
 * The core decapsulates with the user's own private key and makes no
 * constant-time claim, so it must only ever run in the user's own browser tab
 * (see "Sealing to a public key" in the root CLAUDE.md). The test runners and
 * local scripts are the one other place it may load; anywhere else, including
 * a Next.js server, readiness refuses rather than instantiating.
 */
import init, * as bindings from "./generated/krypta_core_wasm.js";

export type CryptoCore = typeof bindings;

/** A URL to fetch the module from, or its bytes. */
export type WasmSource = URL | string | BufferSource;

const SERVER_REFUSAL = "the crypto core only runs in a browser or a test runtime";

// The one place the module's location is named. A browser fetches it from
// beside this file and a test runtime reads it from disk.
const WASM_URL = new URL("./generated/krypta_core_wasm_bg.wasm", import.meta.url);

type Environment = "browser" | "local" | "server";

function environment(): Environment {
  const browser = typeof window !== "undefined" || typeof document !== "undefined";
  const hasProcess = typeof process !== "undefined";
  // Next.js sets NEXT_RUNTIME in its server runtimes, Node's included, and it
  // is checked before any sign of a browser, so a server that polyfills a
  // global window is still refused. In a client bundle Next defines it as "",
  // so the browser is unaffected. Written as the literal
  // `process.env.NEXT_RUNTIME`, with no optional chaining, because that exact
  // expression is what Next's compile-time define replaces with "nodejs" or
  // "edge" in a server bundle, so the refusal holds even where `process.env`
  // is not populated at runtime.
  if (hasProcess && process.env.NEXT_RUNTIME) return "server";
  if (hasProcess && (process.versions?.node || process.versions?.bun)) return "local";
  if (browser) return "browser";
  return "server";
}

async function defaultSource(where: Environment, url: URL): Promise<WasmSource> {
  if (where === "browser") return url;
  // Hidden from bundlers: the browser build must not try to resolve node:fs.
  const { readFile } = await import(/* webpackIgnore: true */ /* turbopackIgnore: true */ "node:fs/promises");
  return readFile(url);
}

/**
 * Readiness for one wasm-bindgen module: instantiates it once, shares the one
 * instantiation among concurrent callers, and forgets a failed one so a later
 * call tries again. Refuses wherever `environment()` says "server". Both the
 * core and the forms module (`forms-runtime.ts`) are loaded through this, so
 * the rules cannot drift between them. `source` is only consulted by the
 * call that starts the instantiation.
 */
export function moduleReadiness(
  init: (options: { module_or_path: WasmSource }) => Promise<unknown>,
  url: URL,
): { ensure: (source?: WasmSource) => Promise<void>; isReady: () => boolean } {
  let ready = false;
  let loading: Promise<void> | null = null;
  async function instantiate(source?: WasmSource): Promise<void> {
    const where = environment();
    if (where === "server") throw new Error(SERVER_REFUSAL);
    await init({ module_or_path: source ?? (await defaultSource(where, url)) });
    ready = true;
  }
  return {
    ensure(source) {
      loading ??= instantiate(source).catch((error: unknown) => {
        loading = null;
        throw error;
      });
      return loading;
    },
    isReady: () => ready,
  };
}

const core = moduleReadiness(init, WASM_URL);

/**
 * Instantiates the core once. Concurrent callers share the one instantiation,
 * and a failed one is forgotten so a later call tries again. `source` is
 * only consulted by the call that starts the instantiation.
 */
export function ensureCryptoReady(source?: WasmSource): Promise<void> {
  return core.ensure(source);
}

/** The instantiated core, for the wrapper modules. Never exported publicly. */
export function requireCore(): CryptoCore {
  if (!core.isReady()) throw new Error("crypto is not ready");
  return bindings;
}
