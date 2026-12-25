import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { beforeAll, describe, expect, it } from "vitest";

const generated = join(resolve(dirname(fileURLToPath(import.meta.url)), ".."), "src/generated");
type Forms = typeof import("../src/generated/krypta_core_forms_wasm.js");
type Core = typeof import("../src/generated/krypta_core_wasm.js");
let w: Forms;
let core: Core;

beforeAll(async () => {
  w = await import("../src/generated/krypta_core_forms_wasm.js");
  await w.default({
    module_or_path: readFileSync(join(generated, "krypta_core_forms_wasm_bg.wasm")),
  });
  core = await import("../src/generated/krypta_core_wasm.js");
  await core.default({ module_or_path: readFileSync(join(generated, "krypta_core_wasm_bg.wasm")) });
});

const formId = "8f14e45f-ceea-4e7a-9b1d-2c6f0a3b5d71";

describe("wasm markdown and create-form errors", () => {
  const id = () => "q1";
  const noClock = () => null;

  it("reads a file through the callbacks", () => {
    const result = JSON.parse(w.parseFormMarkdown("# Hi\n\n## Name\n", undefined, id, noClock));
    expect(result.ok).toBe(true);
    expect(result.form.questions[0].id).toBe("q1");
  });

  it("refuses a catalogue that is not a catalogue", () => {
    expect(() => w.parseFormMarkdown("# Hi\n\n## Name\n", "[1]", id, noClock)).toThrow(
      "invalid font catalogue",
    );
  });

  it("fails with a fixed message, not the thrown value, when a callback throws", () => {
    const secret = "text from the file";
    const throwing = () => {
      throw new Error(secret);
    };
    let message = "";
    try {
      w.parseFormMarkdown("# Hi\n\n## Name\n", undefined, throwing, noClock);
    } catch (error) {
      message = (error as Error).message;
    }
    expect(message).toBe("a markdown reader callback failed");
    expect(() =>
      w.parseFormMarkdown("---\ncloses: 2030-01-01\n---\n# Hi\n\n## Name\n", undefined, id, () => 5 as never),
    ).toThrow("a markdown reader callback failed");
  });

  it("refuses a form start that is not the parsed shape, without quoting it", () => {
    const account = core.generateAccountKey();
    expect(() => w.newFormRequest("{not json, secret", account, formId)).toThrow(/^malformed data$/);
    expect(() => w.newFormRequest(JSON.stringify({ title: "Hi" }), account, formId)).toThrow(
      /^malformed data$/,
    );
  });

  it("serves the format file the core holds", () => {
    expect(JSON.parse(w.formFormatJson())).toHaveProperty("settingsKeys");
  });
});

describe("the forms module and the core", () => {
  it("builds a request whose keys the core opens", () => {
    const account = core.generateAccountKey();
    const form = {
      title: "Survey",
      questions: [{ id: "q1", type: "short_text", label: "Name" }],
      theme: {},
      settings: { allowMultipleResponses: true },
      answerKey: null,
      allowResponseEditing: false,
      acceptingResponses: true,
      closesAt: null,
      maxResponses: null,
      notifyOnResponse: true,
    };
    const { bodyJson, formDataKey } = w.newFormRequest(JSON.stringify(form), account, formId);
    const body = JSON.parse(bodyJson);
    expect(body.id).toBe(formId);
    const open = (id: string) =>
      core.openMemberGrant(
        "active",
        "master_wrap_v1",
        body.wrapped_form_data_key,
        body.wrapped_form_private_key,
        null,
        account,
        null,
        id,
      ) as { formDataKey: string };
    expect(open(formId).formDataKey).toBe(formDataKey);
    expect(() => open("0e5b1a52-3f0c-4c9e-8a64-7d1f2b9c4e10")).toThrow("key_mismatch");
    expect(core.decryptWithKey(body.title_ciphertext, formDataKey)).toBe("Survey");
  });
});
