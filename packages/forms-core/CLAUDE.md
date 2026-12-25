# packages/forms-core

Rust crate `krypta-forms-core`: the client side of the forms product, built on
`krypta-core` (`packages/core`). It holds the keys that bind a form to its
schema, link, members and their accounts (`keys.rs`), opening a member's grant
(`grants.rs`), quiz answer keys (`answer_key.rs`), the markdown form format and
its reader (`form_format.rs`, `markdown/`), and the request that creates a form
(`new_form.rs`). The CLI links it natively; the web app reaches it through both
WebAssembly modules (`packages/crypto/CLAUDE.md`), the markdown reader and form
creation only through the forms module.

Working in this directory follows `packages/core/CLAUDE.md`: the one Cargo
workspace rooted in `apps/cli`, `cargo fmt` after every edit, the rules a
client core crate keeps (no network, clock or logging, no caller-supplied
randomness, unit errors, `SecretKey` handling, frozen domain strings copied
character for character), and the vectors. Only what is particular to this
crate is here.

## What this crate may and may not contain

- **No crypto crate.** Every hash, seal and wrap goes through krypta-core, which
  pins those crates exactly and is the one place rule 2 of the root
  `CLAUDE.md` is enforced. The form keys are built on krypta-core's public
  derivations (`derive_subkey`, `keyed_tag`, `domain_digest`, `tags_match`,
  `derive_text_salt`, `derive_verifier`, `derive_unlock_key`),
  so this crate never holds the raw bytes of a key. If a new form feature
  seems to need them, the derivation belongs in krypta-core instead.
- The markdown reader takes what it cannot compute from its caller through
  `ParseContext`: the font catalogue, a source of question ids, and the
  conversion of a local close date to UTC (returning `None` for a time the
  clock skips). What each client passes is described with its caller:
  `apps/web/lib/form-markdown.ts` and `apps/cli/CLAUDE.md`.
- A sealed grant without a pin is refused, never trusted on first use: there
  is no second accepted format here either.

## Which module ports which file

| `packages/forms-core/src` | Ports |
|---|---|
| `keys.rs` | The form functions of `keys.ts`: the public-key commitment and fingerprint, the quiz key, member approval tags and key pins, with their frozen domain strings |
| `invite.rs` | `invite.ts`: the secret of an invitation link, the token the API knows it by, and the tag in which the recipient vouches for their own sharing key, with their frozen domain strings. Bound in the core module, because the recipient's page loads only that one |
| `access.rs` | `form-access.ts`: `deriveFormAccessVerifier`, the check value a form's access password is verified by, with its two frozen domain strings. Bound in the core module (`krypta-core-wasm`), not the forms one, because a respondent's page derives it |
| `grants.rs` | `openMemberGrant` as `apps/web/lib/form-grants.ts` wrote it in TypeScript, and the owner's grant (`seal_owner_grant`), whose reference is `owner-grant.ts`. The browser opens grants through `openMemberGrantKeys` in `packages/crypto/src/grants.ts` |
| `markdown/mod.rs` | `parseFormMarkdown` as `apps/web/lib/form-markdown.ts` wrote it in TypeScript. That parser was replaced by a call into this module; `tests/markdown/fixtures.json` is the record of how it read every test input |
| `markdown/settings.rs` | The settings block reader in `apps/web/lib/form-markdown-settings.ts`, replaced the same way |
| `markdown/conditions.rs` | `resolveConditions` and `parseShowIf` from the same parser, with the rules of `apps/web/lib/form-visibility.ts` they relied on |
| `markdown/rating.rs` | `readRating` from the same parser, with `ratingRange` and `ratingValues` in `apps/web/lib/question-rating.ts` |
| `markdown/quiz.rs` | `readQuiz` from the same parser |
| `markdown/js.rs` | Rust only: the JavaScript string and number semantics the parser relied on: `trim`, regex `\d` and `.` without flags, `Number`, UTF-16 `length`, and numbers written as `JSON.stringify` writes them |
| `form_format.rs` | Rust only: embeds `packages/forms-core/form-format.json`, the format's keys, type names, operators, codes and defaults, which the web app reads too |
| `answer_key.rs` | `reconcileAnswerKey` in `apps/web/lib/quiz.ts`, which the dashboard's editor still calls in TypeScript |
| `new_form.rs` | `createForm` in `apps/web/lib/create-form.ts` without the request: the `POST /forms` body and the new form data key. The web app calls it through `newFormRequest`, and `create-form.test.ts` pins it |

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

## A place where a literal port would have been wrong

Covered by a test under `tests/` and by vector entries, and a trap for a
future edit that "tidies" the Rust into its idiomatic form:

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
