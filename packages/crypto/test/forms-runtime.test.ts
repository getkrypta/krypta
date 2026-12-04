import { afterEach, describe, expect, it, vi } from "vitest";

// Counts instantiations of one wasm-bindgen module only, recognised by the
// import namespace its glue passes. Anything else in the process that
// compiles wasm (such as libsodium in the reference, which may still be
// loading on a slow runner) must not count against it.
function instantiationsOf(spy: { mock: { calls: unknown[][] } }, namespace: string): number {
  return spy.mock.calls.filter(
    ([, imports]) => typeof imports === "object" && imports !== null && namespace in imports,
  ).length;
}

// Each test imports the forms entry point afresh, so readiness never leaks.
async function freshForms() {
  vi.resetModules();
  return import("../src/forms");
}

const SERVER_REFUSAL = "the crypto core only runs in a browser or a test runtime";
const noClock = () => null;

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe("forms readiness", () => {
  it("a function called before readiness throws", async () => {
    const f = await freshForms();
    expect(() => f.parseFormMarkdown("# Hi\n\n## Name\n", { fonts: null, newId: () => "q1", localToUtc: noClock })).toThrow(
      "the forms module is not ready",
    );
    expect(() => f.formFormatJson()).toThrow("the forms module is not ready");
  });

  it("concurrent readiness instantiates once, and a failure is retried", async () => {
    const f = await freshForms();
    await expect(f.ensureFormsReady(new Uint8Array([0, 1, 2, 3]))).rejects.toThrow();
    const instantiate = vi.spyOn(WebAssembly, "instantiate");
    await Promise.all([f.ensureFormsReady(), f.ensureFormsReady()]);
    await f.ensureFormsReady();
    expect(instantiationsOf(instantiate, "./krypta_core_forms_wasm_bg.js")).toBe(1);
    expect(f.ensureFormsReady()).toBe(f.ensureFormsReady());
    const result = f.parseFormMarkdown("# Hi\n\n## Name\n", {
      fonts: null,
      newId: () => "q1",
      localToUtc: noClock,
    }) as { ok: boolean };
    expect(result.ok).toBe(true);
  });

  it("is independent of the core's readiness", async () => {
    vi.resetModules();
    const core = await import("../src/wrapper");
    const f = await import("../src/forms");
    await f.ensureFormsReady();
    expect(() => core.generateSymmetricKey()).toThrow("crypto is not ready");
  });

  it("refuses inside a Next.js server runtime", async () => {
    const f = await freshForms();
    vi.stubGlobal("process", {
      env: { NEXT_RUNTIME: "nodejs" },
      versions: { node: process.versions.node },
    });
    await expect(f.ensureFormsReady()).rejects.toThrow(SERVER_REFUSAL);
  });

  it("refuses with no browser and no test runtime", async () => {
    const f = await freshForms();
    vi.stubGlobal("process", { env: {}, versions: {} });
    await expect(f.ensureFormsReady()).rejects.toThrow(SERVER_REFUSAL);
  });
});
