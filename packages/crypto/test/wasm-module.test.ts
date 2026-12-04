import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { beforeAll, describe, expect, it } from "vitest";

const generated = join(resolve(dirname(fileURLToPath(import.meta.url)), ".."), "src/generated");
type Wasm = typeof import("../src/generated/krypta_core_wasm.js");
let w: Wasm;

beforeAll(async () => {
  w = await import("../src/generated/krypta_core_wasm.js");
  await w.default({ module_or_path: readFileSync(join(generated, "krypta_core_wasm_bg.wasm")) });
});

describe("wasm unsealBox errors", () => {
  it("names bad padding as a padded payload, not a sealed one", () => {
    const pair = w.generateSealKeyPair();
    // The form public key is public, so anyone can seal bytes that were never padded.
    const sealed = w.sealBoxBytes(new TextEncoder().encode("not padded"), pair.publicKey);
    const b64 = Buffer.from(sealed).toString("base64url");
    expect(() => w.unsealBox(b64, pair.privateKey)).toThrow("malformed padded payload");
  });

  it("round trips and still names a wrong tag", () => {
    const pair = w.generateSealKeyPair();
    expect(w.unsealBox(w.sealBox("hi", pair.publicKey), pair.privateKey)).toBe("hi");
    const bad = new Uint8Array(1200);
    expect(() => w.unsealBox(Buffer.from(bad).toString("base64url"), pair.privateKey)).toThrow(
      "unsupported seal format",
    );
  });
});
