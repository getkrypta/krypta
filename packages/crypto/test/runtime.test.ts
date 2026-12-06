import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, describe, expect, it, vi } from "vitest";
import * as reference from "../reference";

// Counts instantiations of one wasm-bindgen module only, recognised by the
// import namespace its glue passes. Anything else in the process that
// compiles wasm (such as libsodium in the reference, which may still be
// loading on a slow runner) must not count against it.
function instantiationsOf(spy: { mock: { calls: unknown[][] } }, namespace: string): number {
  return spy.mock.calls.filter(
    ([, imports]) => typeof imports === "object" && imports !== null && namespace in imports,
  ).length;
}

// Each test imports the runtime afresh, so readiness from one test (or from
// another file) never leaks into the next.
async function freshWrapper() {
  vi.resetModules();
  return import("../src/wrapper");
}

const packageDir = resolve(dirname(fileURLToPath(import.meta.url)), "..");

const SERVER_REFUSAL = "the crypto core only runs in a browser or a test runtime";

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe("readiness", () => {
  it("a function called before readiness throws", async () => {
    const w = await freshWrapper();
    const key = reference.generateSymmetricKey();
    expect(() => w.encryptWithKey("x", key)).toThrow("crypto is not ready");
  });

  it("concurrent readiness instantiates once", async () => {
    const w = await freshWrapper();
    const instantiate = vi.spyOn(WebAssembly, "instantiate");
    await Promise.all([w.ensureCryptoReady(), w.ensureCryptoReady()]);
    await w.ensureCryptoReady();
    expect(instantiationsOf(instantiate, "./krypta_core_wasm_bg.js")).toBe(1);
    expect(w.ensureCryptoReady()).toBe(w.ensureCryptoReady());
    const key = w.generateSymmetricKey();
    expect(w.decryptWithKey(w.encryptWithKey("x", key), key)).toBe("x");
  });

  it("a failed instantiation is retried by a later call", async () => {
    const w = await freshWrapper();
    await expect(w.ensureCryptoReady(new Uint8Array([0, 1, 2, 3]))).rejects.toThrow();
    await w.ensureCryptoReady();
    expect(w.generateSymmetricKey()).toHaveLength(43);
  });

  it("the async derivations await readiness themselves", async () => {
    const w = await freshWrapper();
    const salt = reference.deriveVaultSalt("someone@example.com");
    expect(await w.deriveUnlockKey("a password", salt)).toBe(
      await reference.deriveUnlockKey("a password", salt),
    );
  }, 60_000);
});

describe("the server path refuses", () => {
  it("refuses with no browser and no test runtime", async () => {
    const w = await freshWrapper();
    vi.stubGlobal("process", { env: {}, versions: {} });
    await expect(w.ensureCryptoReady()).rejects.toThrow(SERVER_REFUSAL);
  });

  it("refuses inside a Next.js server runtime", async () => {
    const w = await freshWrapper();
    vi.stubGlobal("process", {
      env: { NEXT_RUNTIME: "nodejs" },
      versions: { node: process.versions.node },
    });
    await expect(w.ensureCryptoReady()).rejects.toThrow(SERVER_REFUSAL);
  });

  it("refuses inside a Next.js server runtime that polyfills window", async () => {
    const w = await freshWrapper();
    vi.stubGlobal("window", {});
    vi.stubGlobal("document", {});
    vi.stubGlobal("process", {
      env: { NEXT_RUNTIME: "nodejs" },
      versions: { node: process.versions.node },
    });
    await expect(w.ensureCryptoReady()).rejects.toThrow(SERVER_REFUSAL);
  });

  it("names NEXT_RUNTIME literally, so Next can fold it at build time", () => {
    const source = readFileSync(join(packageDir, "src/runtime.ts"), "utf8");
    expect(source).toContain("process.env.NEXT_RUNTIME");
    expect(source).not.toMatch(/process\??\.env\?\.NEXT_RUNTIME|process\?\.env\.NEXT_RUNTIME/);
  });

  it("refuses even when given the bytes", async () => {
    const w = await freshWrapper();
    vi.stubGlobal("process", { env: {}, versions: {} });
    await expect(w.ensureCryptoReady(new Uint8Array([0, 97, 115, 109]))).rejects.toThrow(
      SERVER_REFUSAL,
    );
  });
});

describe("the exported names match the reference", () => {
  it("adds exactly readiness and the member grant API", async () => {
    const w = await freshWrapper();
    const expected = [
      ...Object.keys(reference),
      "ensureCryptoReady",
      "openMemberGrantKeys",
      "GrantError",
    ].sort();
    expect(Object.keys(w).sort()).toEqual(expected);
  });

  it("keeps sync functions sync and async ones async", async () => {
    const w = await freshWrapper();
    const asyncNames = Object.entries(reference)
      .filter(([, value]) => value.constructor.name === "AsyncFunction")
      .map(([name]) => name)
      .sort();
    expect(asyncNames).toEqual([
      "deriveFormAccessVerifier",
      "deriveRecoveryUnlockKey",
      "deriveUnlockKey",
    ]);
    for (const [name, value] of Object.entries(reference)) {
      const wrapped = (w as Record<string, unknown>)[name] as (...args: unknown[]) => unknown;
      expect(wrapped.constructor.name, name).toBe(value.constructor.name);
      expect(wrapped.length, name).toBe(value.length);
    }
  });
});
