# packages/core

Rust crate `krypta-core`: the client cryptography, byte for byte compatible
with the TypeScript reference in `packages/crypto/reference`, and the markdown
form format, its reader and the request that creates a form. It has two
consumers: `apps/cli` links it natively, and the web app runs it as
WebAssembly through two modules, `krypta-core-wasm` (`packages/crypto/wasm`)
and `krypta-core-forms-wasm` (`packages/crypto/wasm-forms`), whose building
and checks are described in `packages/crypto/CLAUDE.md`. Guidance here
covers **working in this directory**. The design it implements (the account
key hierarchy, sealing, padding, pins and approval tags, rule 2 and what its
crates say about audits) lives in the root `CLAUDE.md` and applies here
unchanged.

## Run `cargo fmt` after every Rust edit

`ci:static` runs `cargo fmt --all -- --check` over the core and the CLI
together, and clippy with warnings denied. Run both from `apps/cli` (see the
next section) before committing.

## The Cargo arrangement: one workspace, rooted in `apps/cli`

`apps/cli/Cargo.toml` is the workspace root, and this crate is an out-of-tree
member of it: its manifest says `workspace = "../../apps/cli"`.
`packages/crypto/wasm` and `packages/crypto/wasm-forms` are the other two
members. All four share one lockfile, `apps/cli/Cargo.lock`, so every crate
under the core is resolved once and audited once. There is no `Cargo.lock`
here and there should not be.
**Run every cargo command for the core from `apps/cli`**, naming the package
where it matters:

```bash
cd apps/cli
cargo test -p krypta-core                 # the core's unit tests and vector tests
cargo test --workspace                    # every member, as ci:static runs it
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
```

`apps/api` is deliberately outside this workspace, with its own lockfile. The
API stores and moves ciphertext and must never be able to open a key or a
grant, which is exactly what this crate does, so the two do not share a
dependency graph at all. The `api: cannot link the client core` check in
`scripts/ci.sh` enforces the boundary on the API's resolved tree; the root
`CLAUDE.md` describes it under "Sealing to a public key". Do not add the API
to this workspace, and do not add this crate to the API's manifest for a
"shared type".

Profiles are read only from the workspace root, so the Argon2 optimisation
these tests rely on is set in `apps/cli/Cargo.toml` and described in
`apps/cli/CLAUDE.md`. The `wasm` profile the browser build uses is set there
too, and described in `packages/crypto/CLAUDE.md`.

## What this crate may and may not contain

- No network, filesystem or async code, no clock or time zone data, and
  nothing is logged. The CLI does the talking; this crate only computes. The
  markdown reader takes what it cannot compute from its caller through
  `ParseContext`: the font catalogue, a source of question ids, and the
  conversion of a local close date to UTC (returning `None` for a time the
  clock skips). What each client passes is described with its caller:
  `apps/web/lib/form-markdown.ts` and `apps/cli/CLAUDE.md`.
- No caller passes a seed or a nonce. Randomness comes from the operating
  system inside the crate, so a caller cannot reuse a nonce by accident. In
  the browser that source is `crypto.getRandomValues`, through the `getrandom`
  browser backends, and only the two browser modules (`krypta-core-wasm` and
  `krypta-core-forms-wasm`) enable those: this crate names no browser feature,
  so the CLI never compiles one in.
- Every error is a unit variant of `Error` with a short generic sentence. An
  error never carries key or plaintext bytes.
- `SecretKey` has no `Clone`, `Display` or `PartialEq`, its `Debug` prints
  no bytes, and it is wiped on drop. Keep it that way.
- Frozen domain strings are copied character for character from
  `packages/crypto/reference`. Never retype one from memory: a one-character
  difference derives different keys and locks every account out of this
  client while every test of this crate alone still passes. Only the vectors
  catch it.
- No second accepted format: `unpad` stays strict, the seal tag stays `K2`,
  and a sealed grant without a pin is refused, exactly as the TypeScript
  refused it before the web app called this crate.
- The crypto crates are pinned exactly in `Cargo.toml`. Changing one is a
  design change recorded in rule 2 of the root `CLAUDE.md`, along with what
  the new version's own documentation says about audits.

## The vectors

`packages/crypto/vectors/v1.json` is the contract between this crate and the
TypeScript reference. Here, `tests/vectors_*.rs` (inside `core: tests`)
reproduce its deterministic entries and open its randomised ones, and
`examples/emit_vectors.rs` writes what this crate produces from the vectors'
inputs, for the reference to open. Every check on the file, the browser
build's included, how to regenerate it, and the rule that a format change
lands in the reference, this crate and the vectors in one commit, are in
`packages/crypto/CLAUDE.md`.

## Which module ports which file

For the cryptography, each row names the reference file in
`packages/crypto/reference` that the module ports; the wrapper file of the
same name in `packages/crypto/src` calls the module through the WebAssembly
build. The rows from `markdown/mod.rs` to `new_form.rs` are the markdown
reader and form creation, which port web app code instead; the browser reaches them through the forms
module (`@krypta/crypto/forms`).

| `packages/core/src` | Ports |
|---|---|
| `account_key.rs` | `account-key.ts` |
| `base32.rs` | `base32.ts` |
| `recovery.rs` | `recovery.ts` |
| `passkey.rs` | `passkey.ts` |
| `pad.rs` | `pad.ts` (no wrapper: the core pads inside the string helpers) |
| `wrap.rs` | `wrap.ts` |
| `symmetric.rs` | `encryptWithKey`, `decryptWithKey` and their byte forms in `seal.ts` |
| `seal.rs` | `sealBox`, `unsealBox` and their byte forms in `seal.ts` |
| `keys.rs` | `keys.ts` |
| `sharing.rs` | `sharing.ts` |
| `grants.rs` | `openMemberGrant` as `apps/web/lib/form-grants.ts` wrote it in TypeScript. The reference has no counterpart; the browser calls this through `openMemberGrantKeys` in `packages/crypto/src/grants.ts` |
| `markdown/mod.rs` | `parseFormMarkdown` as `apps/web/lib/form-markdown.ts` wrote it in TypeScript. That parser was replaced by a call into this module; `tests/markdown/fixtures.json` is the record of how it read every test input |
| `markdown/settings.rs` | The settings block reader in `apps/web/lib/form-markdown-settings.ts`, replaced the same way |
| `markdown/conditions.rs` | `resolveConditions` and `parseShowIf` from the same parser, with the rules of `apps/web/lib/form-visibility.ts` they relied on |
| `markdown/rating.rs` | `readRating` from the same parser, with `ratingRange` and `ratingValues` in `apps/web/lib/question-rating.ts` |
| `markdown/quiz.rs` | `readQuiz` from the same parser |
| `markdown/js.rs` | Rust only: the JavaScript string and number semantics the parser relied on: `trim`, regex `\d` and `.` without flags, `Number`, UTF-16 `length`, and numbers written as `JSON.stringify` writes them |
| `form_format.rs` | Rust only: embeds `packages/core/form-format.json`, the format's keys, type names, operators, codes and defaults, which the web app reads too |
| `answer_key.rs` | `reconcileAnswerKey` in `apps/web/lib/quiz.ts`, which the dashboard's editor still calls in TypeScript |
| `new_form.rs` | `createForm` in `apps/web/lib/create-form.ts` without the request: the `POST /forms` body and the new form data key. The web app calls it through `newFormRequest`, and `create-form.test.ts` pins it |
| `encoding.rs`, `secret.rs`, `error.rs` | Rust only: base64url without padding and JavaScript's whitespace set, `SecretKey`, `Error` |

## The markdown reader

`parse_form_markdown` reads a krypta markdown form file into the JSON the web
app's New form page holds (`{ ok, form }` or `{ ok, problems }`), and
`new_form_request` turns that form into the encrypted create request. The
format itself, and what a future edit would break in it, is described with the
web app's import in `apps/web/CLAUDE.md`; the format must not change in one
client alone, since both run this code.

**The fixtures are the frozen record of the TypeScript parser.**
`tests/markdown/fixtures.json` holds every distinct call the web parser suite
(`apps/web/lib/form-markdown.test.ts`) makes to the reader, with the ids, font
catalogue and close-date conversions each run used, and the result.
`tests/markdown_fixtures.rs` replays each one and
supplies the ids and conversions from the recording, never from the machine,
so the test does not depend on the local zone. They were recorded from the
TypeScript parser before it was replaced. The recorder,
`apps/web/scripts/record-markdown-fixtures.ts`, now records this crate reading
its own behaviour back, so **a regeneration cannot catch a regression here by
itself**: it only writes down a change. Regenerate only when the format
deliberately changes, in the same commit as the Rust change, and review the
diff:

```bash
cd apps/web
bun run markdown:fixtures      # sets TZ=America/New_York itself
```

The zone is pinned to one with daylight-saving changes so the skipped-hour
refusal is exercised. Expect object keys to reorder on a regeneration:
`serde_json` here sorts keys (its `preserve_order` feature is deliberately
off), where the TypeScript kept insertion order.

**Some validation rules exist twice.** The parser carries its own Rust
versions of rules the dashboard's editor still calls in TypeScript: visibility
conditions (`form-visibility.ts`), rating ranges (`question-rating.ts`),
option duplicates (`hasDuplicateOptions` in `question-options.ts`), and the
theme, settings, language, description and close-date checks
(`normalizeFormTheme`, `normalizeFormSettings`, `normalizeFormLanguage`,
`normalizeFormDescription`, `form-close-date.ts`). The parser's side is pinned
by the fixtures and the web parser suite, the editor's by its own tests, and
the values both share (keys, limits, presets, defaults) by `form-format.json`.
Changing such a rule means changing both copies in one commit. The plan is to
move the editor onto the core when a form-editing client (desktop or phone)
starts, which removes the TypeScript copy. `reconcileAnswerKey` is the
exception in the other direction: form creation runs the Rust `answer_key.rs`,
and only the editor still calls the TypeScript one.

**A `show-if` operator's spaces are read differently from the TypeScript.**
The TypeScript built each operator's pattern with
`words.replace(" ", "\\s+")`, which replaces only the first space;
`operator_value` in `markdown/conditions.rs` treats every space as a run of
whitespace. The two agree for every operator in `form-format.json`, since
none has more than one space. An operator of three words would need a
deliberate choice between the two readings.

## Places where a literal port would have been wrong

Each of these is covered by a test under `tests/` (the byte-order-mark address
and the not-ready grant by vector entries as well), and each is a trap for a
future edit that "tidies" the Rust into its idiomatic form:

- **Whitespace is JavaScript's, not Rust's.** `canonical_email` must equal
  `email.trim().toLowerCase()`, and `str::trim` differs from JavaScript's
  `trim()`: Rust strips U+0085, JavaScript does not, and JavaScript strips
  U+FEFF, Rust does not. A difference changes the derived salt, and so every
  key derived from it. `is_js_whitespace` in `encoding.rs` is the JavaScript
  set, and `normalize_base32` (and so the recovery code) uses the same
  predicate.
- **The salt must be exactly 16 bytes.** `derive_unlock_key` refuses any
  other length, as libsodium's `crypto_pwhash` does. The `argon2` crate would
  accept eight or more and silently derive a key the TypeScript never could.
- **A sharing private key is optional when opening a grant.**
  `open_member_grant` takes `Option<&SecretKey>`. With none, an owner's
  `master_wrap_v1` grant still opens, and a sealed grant is `NotReady` rather
  than an error, which is how an account with no sharing key yet still lists
  the forms it owns. A sealed grant opens only when the fingerprint of the
  form private key inside it matches the member's pin; a missing pin is a
  refusal (`KeyMismatch`), never a fallback. Both keys come out of the one
  combined box in `encrypted_form_private_key` (`split_form_keys`), so the pin
  covers the data key too; a box holding one key is `KeyMismatch` as well,
  and the data-key column is never read.
