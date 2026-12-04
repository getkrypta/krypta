import { spawnSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

const packageDir = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const script = join(packageDir, "scripts/build-wasm.ts");
const generated = (name: string) => join(packageDir, "src/generated", name);

describe("build:wasm", () => {
  // `pretest` runs build:wasm before vitest starts, so these only read its
  // output. Rebuilding here would rewrite the wasm while other test files
  // read it in parallel.
  it("generated module exists after build:wasm", () => {
    for (const stem of ["krypta_core_wasm", "krypta_core_forms_wasm"]) {
      for (const name of [`${stem}.js`, `${stem}.d.ts`, `${stem}_bg.wasm`]) {
        expect(existsSync(generated(name)), name).toBe(true);
      }
    }
  });

  it("generated module names no path on the machine that built it", () => {
    const repoRoot = resolve(packageDir, "../..");
    for (const name of ["krypta_core_wasm_bg.wasm", "krypta_core_forms_wasm_bg.wasm"]) {
      const wasm = readFileSync(generated(name)).toString("latin1");
      for (const path of [homedir(), repoRoot]) {
        expect(wasm.includes(path), `${name} contains ${path}`).toBe(false);
      }
    }
  });

  it("generated module is gitignored", () => {
    const ignored = spawnSync("git", ["check-ignore", "src/generated/krypta_core_wasm_bg.wasm"], {
      cwd: packageDir,
    });
    expect(ignored.status).toBe(0);
  });

  it("build refuses a mismatched CLI", () => {
    const before = existsSync(generated("krypta_core_wasm_bg.wasm"));
    const run = spawnSync("bun", [script], {
      cwd: packageDir,
      encoding: "utf8",
      env: { ...process.env, KRYPTA_WASM_BINDGEN: "/bin/echo" },
    });
    expect(run.status).not.toBe(0);
    expect(run.stderr).toContain("wasm-bindgen 0.2.130");
    // The version check runs first, so a good build is left alone.
    expect(existsSync(generated("krypta_core_wasm_bg.wasm"))).toBe(before);
  });
});
