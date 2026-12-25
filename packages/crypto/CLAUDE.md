# packages/crypto

TypeScript package `@krypta/crypto`: the crypto API the web app imports, with
every function a call into the Rust client core (`packages/core`) compiled to
WebAssembly. Guidance here covers **working in this directory**. The design it
implements (the account key hierarchy, sealing, padding, rule 2 and what the
crates say about audits) lives in the root `CLAUDE.md`; the core's own rules,
and the Cargo workspace the two bindings crates belong to, are in
`packages/core/CLAUDE.md`.

## What lives where

- `src/` is the wrapper. Each export keeps the name, signature and error
  message the reference has, and its body is one call into the generated
  module through `requireCore()`. `wrapper.ts` gathers the exports and
  `index.ts` adds `types.ts`. `grants.ts` is the one addition the reference
  lacks: `openMemberGrantKeys`, which `openMemberGrant` in
  `apps/web/lib/form-grants.ts` calls, and its `GrantError`.
- `src/pow.ts` (`solvePow`) is synchronous and searches one chunk per call, so
  its caller decides when to report or stop. A web worker cannot call it yet:
  readiness counts only a page, with a `window` or `document`, as a browser,
  and refuses a worker as it would a server. It takes
  and returns plain numbers, refusing a range they cannot hold exactly; the
  binding's own integers are `BigInt`. Measured on 2026-12-25 on an Apple M5,
  one try took about 14 ms under V8 and 13 ms under JavaScriptCore. No phone
  has been measured.
- `src/forms.ts` is a second entry point, `@krypta/crypto/forms` (the
  `exports` map in `package.json`), over the second wasm module
  (`wasm-forms/`), so nothing importing `@krypta/crypto` pulls that module
  in. It exports `ensureFormsReady` (`forms-runtime.ts`,
  the same readiness rules as the core's), `parseFormMarkdown` and
  `formFormatJson` (`markdown.ts`: the core's markdown form reader, given the
  font catalogue, a question id callback and a local-to-UTC callback) and
  `newFormRequest` (`new-form.ts`: the encrypted `POST /forms` body and the
  new form data key).
- `src/generated/` is the `wasm-bindgen` output. It is gitignored, and no
  `.wasm` file, nor any base64 or other encoding of one, is ever committed.
- `wasm/` is the crate `krypta-core-wasm`: one exported binding per entry
  point, each a call into `krypta-core`, with keys crossing as base64 strings
  and bytes as `Uint8Array`. It holds no cryptography and makes no decisions:
  logic belongs in the core, with a vector. Its one composition is the text
  unseal, built from the core's byte unseal and unpad so that a padding
  failure is named separately. It and `wasm-forms/` are the only crates that
  switch on the `getrandom` browser backends, which read
  `crypto.getRandomValues`.
- `wasm-forms/` is the crate `krypta-core-forms-wasm`: `parseFormMarkdown`,
  `newFormRequest` and `formFormatJson`, with structured values (the font
  catalogue, a parsed form, a create-form request) crossing as JSON strings.
  It is a module of its own so that the parser stays out of the module every
  page loads, a respondent's and sign-in's included. Its glue is bundled
  only into `/dashboard` (duplicating a form, through
  `apps/web/lib/duplicate-form.ts`) and `/dashboard/new` (creating and
  importing), which a check after every build holds (see the bundle checks
  below), and the `.wasm` is fetched only when `ensureFormsReady()` is
  first called there. Like `wasm/`, it
  makes no decisions of its own. A callback that throws or returns the wrong
  type fails the binding with a fixed message, and no message quotes the
  file.
- `reference/` is the TypeScript implementation the browser ran before the
  core, over libsodium-wrappers-sumo and `@noble/post-quantum`, both now dev
  dependencies with exact pins. It is test-only: nothing in `src/` or the web
  app imports it, and the bundle check below proves neither library reaches a
  browser. It exists as an implementation independent of the core, written
  over different libraries, so that agreement between the two means
  something, and it is what writes the vectors. Its unit tests sit beside it
  in `reference/` and in `test/`.
  `reference/owner-grant.ts` is not exported from its index, because the
  wrapper offers no counterpart: owner grants are sealed inside
  `newFormRequest` and opened by `openMemberGrantKeys`.
- `scripts/build-wasm.ts` builds the wasm; `scripts/gen-vectors.ts` writes
  `vectors/v1.json` from the reference.

## Building the wasm

The toolchain, once per machine:

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version =0.2.130 --locked
```

`bun run build:wasm` checks that the target is installed and that the CLI
reports exactly `wasm-bindgen 0.2.130`, then runs one `cargo build --locked
--profile wasm --target wasm32-unknown-unknown -p krypta-core-wasm -p
krypta-core-forms-wasm` from `apps/cli` and `wasm-bindgen --target web` on
each module into `src/generated/`. `--locked` builds exactly the crate set
`ci:audit` audited. The build remaps the cargo home to `/cargo`, the
repository root to `/src` and the toolchain's sysroot (from `rustc --print
sysroot`, where the standard library's sources live once `rust-src` is
installed) to `/rustc` (`--remap-path-prefix`, derived at run time and added
to any flags already set), because panic locations embed source paths and
would otherwise serve the builder's home directory to every visitor;
`test/wasm-build.test.ts` fails if either module names the home directory or
the checkout. Every check runs before
anything is written, so a failed build leaves an earlier good one in place,
and each missing-tool failure prints the command that installs it.

The `wasm` profile is in `apps/cli/Cargo.toml`, because profiles are read only
from the workspace root: it inherits `release` and adds LTO, `opt-level = 3`
and one codegen unit. It is tuned for speed because Argon2id dominates
sign-in: under V8, `opt-level = "s"` ran it at 1.16 times the reference's
time and `opt-level = 3` at 1.09, for a module that grew from about 190 KB
(64 KB gzipped) to about 270 KB (86 KB gzipped), still well under the
libsodium bundle it replaced. When the forms module was split off, the core
measured 267,289 bytes (86,245 gzipped) and the forms module 473,999 bytes
(165,954 gzipped, at `gzip -9`). The core was the same 267,289 bytes before
the parser was ported: the parser and form creation are the whole of the
second module, and only a form creator's pages pay for it. A speed setting on the `argon2` crate alone did nothing
measurable, because fat LTO re-optimises the merged module at the root
crate's level.
`simd128` is deliberately off: it would raise the minimum browser for the
whole app (Safari before 16.4 could not load the module) for a small Argon2id
gain.

**The modules do not raise the minimum browser.** Measured on 2026-12-01 with
`wasm-tools validate`, removing one feature at a time, on the build from Rust
1.100. Both modules use sign extension, multi-value, bulk memory and reference
types, and the forms module also uses saturating float-to-int; neither uses
SIMD, mutable globals, extended constants or tail calls. Reference types set
the floor: Chrome and Edge 96, Firefox 79, Safari 15. The app already needed
more than that, from Next.js's default support target (Chrome and Edge 111,
Firefox 111, Safari 16.4; `apps/web` sets no browserslist of its own) and from
`'wasm-unsafe-eval'` in the CSP (Chrome 97, Firefox 102, Safari 16). Rust's
default WebAssembly features grow with the toolchain, so measure again after a
compiler upgrade, before claiming the floor still holds:

```bash
cargo install wasm-tools --locked
features="mutable-global sign-extension saturating-float-to-int multi-value bulk-memory reference-types simd extended-const tail-call"
for f in src/generated/*_bg.wasm; do
  for feat in $features; do
    without=mvp$(for x in $features; do [ "$x" = "$feat" ] || printf ',%s' "$x"; done)
    wasm-tools validate --features="$without" "$f" 2>/dev/null || echo "$f uses $feat"
  done
done
```

It runs before this package's `test` and before the web app's `dev`, `build`
and `test:unit`, so **the web unit tests need this toolchain too**.
`scripts/ci.sh` runs it once as `crypto: build wasm`, so a missing target or a
wrong CLI fails as one named step.

Two environment variables:

- `KRYPTA_WASM_PREBUILT=1` builds nothing and only checks that
  `src/generated/` holds a complete earlier build. Only `apps/web/Dockerfile`
  sets it: a Rust stage builds both modules from source on the build
  platform, so the amd64 and arm64 images carry the same files, and the Bun
  stage copies them in and would otherwise try to build again with no Rust toolchain.
- `KRYPTA_WASM_BINDGEN` names a different `wasm-bindgen` binary. It must
  still report the pinned version.

The wasm is buildable from source; it is **not** claimed to be
byte-reproducible, and no document may say it is until a pinned toolchain
and a cross-build hash check exist (path remapping is already in place).

**Bumping `wasm-bindgen`** means moving, in one change: the `=` pin in
both `wasm/Cargo.toml` and `wasm-forms/Cargo.toml`, and the `js-sys` release
that ships with it in both (the lockfile follows), the version in
`scripts/build-wasm.ts` and the version the mismatched-CLI test in
`test/wasm-build.test.ts` expects, the install and cache key in
`.github/workflows/ci.yml`, the install in `apps/web/Dockerfile`, the install
command in `README.md`, the toolchain comment at the top of `scripts/ci.sh`,
and the install command and version check at the top of this file. `git
grep` for the old version should then find nothing. A
mismatched CLI generates broken glue, which is why the script refuses one.

## Readiness

`ensureCryptoReady()` in `src/runtime.ts` instantiates the core once, shares
the one instantiation among concurrent callers, and forgets a failed one so a
later call tries again. Every synchronous function throws `Error("crypto is
not ready")` until it has resolved. `deriveUnlockKey`,
`deriveRecoveryUnlockKey` and `deriveFormAccessVerifier` stay `async` and
await it themselves. In the web
app, `ensureSodiumReady()` (`apps/web/lib/sodium-ready.ts`) awaits it, and
`/recover` readies the core on mount because its recovery-code input formats
through the core. `/login`, `/unlock` and `/signup` ready it on mount too, so
the download and compile overlap typing rather than following the submit;
submitting awaits it again, which retries a load that failed.

A browser fetches the core from
`new URL("./generated/krypta_core_wasm_bg.wasm", import.meta.url)`, and the
forms module from the same pattern in `src/forms-runtime.ts`, which Turbopack
serves from the app's own origin under
`/_next/static/media/`. The existing CSP already allows that
(`'wasm-unsafe-eval'` and `connect-src 'self'`). Bun and Node test runners
read the same file from disk.

`ensureFormsReady()` (`src/forms-runtime.ts`) readies the forms module under
exactly the same rules, the server refusal included, because both go through
`moduleReadiness` in `src/runtime.ts`; its synchronous functions throw
`Error("the forms module is not ready")` until then. The two are independent:
a caller that uses both readies both. In the web app,
`readFormMarkdownFile` and `createForm` await it themselves, and the web unit
tests ready both modules once in a global setup file.

It refuses to instantiate inside the web app's server, because the KEM makes
no constant-time claim and must only decapsulate in the user's own browser
(root `CLAUDE.md`, "Sealing to a public key"). "Server" means a set
`process.env.NEXT_RUNTIME`, whatever else is present, so a Next.js server that
polyfills `window` is still refused; or else no `window` or `document` and no
Node or Bun. A plain Node or Bun process without `NEXT_RUNTIME` loads it, which
is what the test runners rely on. That expression is
written literally, with no optional chaining, because Next replaces exactly
that text at build time, so the refusal holds in a server bundle even where
`process.env` is empty. Keep it literal.

## Error messages

Where the reference throws a message, the wrapper throws the same one
("malformed sealed payload", "malformed padded payload", "unsupported seal
format", "invalid recovery code", "invalid account code", "passkey PRF output is too short to derive
an unlock key", "Unsupported form grant"). Anything else is a short generic
sentence, and no message carries key or plaintext bytes. Three differences are
known and accepted, and the tests pin them: a wrong padding version byte and
a UTF-8 failure both report "malformed padded payload", and a flipped
ciphertext byte reports "could not open the data" where libsodium said "wrong
secret key for the given ciphertext".

## The vectors, and every check on them

`vectors/v1.json` is the contract between the reference and the core. Its
header in `scripts/gen-vectors.ts` documents its shape. Fixed inputs give
deterministic entries every implementation must reproduce exactly;
randomised entries (nonces, KEM encapsulation) cannot be reproduced, so they
must open to the recorded plaintext; `mustFail` entries must be refused.

All of these run in `ci:static`:

| Check | Test | Step |
|---|---|---|
| The reference reproduces and opens the vectors | `test/vectors.test.ts` | `crypto: tests` |
| Rust reproduces and opens them | `packages/core/tests/vectors_*.rs` and `packages/forms-core/tests/vectors_*.rs` | `core: tests` |
| The reference opens what native Rust writes from the vectors' inputs | `test/core-output.test.ts`, on the file `packages/forms-core/examples/emit_vectors.rs` writes | `core: vectors open in typescript` |
| The wrapper, so the wasm the browser runs, reproduces and opens the vectors | `test/wrapper-vectors.test.ts` | `crypto: tests` |
| The wrapper and the reference each open what the other writes, with fresh randomness | `test/wrapper-cross.test.ts` | `crypto: tests` |

`core-output.test.ts` is skipped unless `KRYPTA_CORE_OUTPUT` names the
emitted file, which the `core: vectors open in typescript` step sets.

Around them: `test/runtime.test.ts` covers readiness and the server refusal,
`test/forms-runtime.test.ts` the same for the forms module and its
independence from the core, `test/wasm-module.test.ts` the bindings' own
errors, `test/wasm-forms-module.test.ts` the forms bindings' (and that a
request they build opens under the core), and
`test/wasm-build.test.ts` that the build script produces its output and that
the output is gitignored. `test/bundle-check.ts` is not a vitest file: the
`web: bundle carries no libsodium or noble` step runs it on the web app's
`.next/static` after `web: build`, and it exits 0 when clean, 1 when it finds
an identifying string of either library (naming the file and string), and 2
when the directory is missing, empty or unreadable. `test/forms-bundle-check.ts`
is the same kind of script, run by the `web: forms module only on creator
pages` step on `.next`: it reads each route's first-load chunks from
`.next/diagnostics/route-bundle-stats.json`, follows every chunk those chunks
name, and exits 1 naming any route other than `/dashboard` and
`/dashboard/new` that reaches a chunk carrying `krypta_core_forms_wasm`. It
exits 2 when the build output is unreadable or no chunk carries that name, so
a renamed module fails the step rather than passing it. A new route that
legitimately creates forms goes on its `ALLOWED` list.

Regenerate the vectors only when the cryptography gains or changes a format:

```bash
cd packages/crypto
bun run vectors
```

Regenerating for any other reason changes every randomised value and nothing
else, which is churn in a file reviewers have to trust. **A format change
lands in one commit with three parts**: the reference, the matching core
(which the wasm build follows), and the regenerated vectors. A commit holding
only one side leaves `ci:static` red, and that is the point: neither
implementation may move alone.

To add deterministic entries without that churn, regenerate, then keep only
the new sections and the committed file's existing ones: the diff of
`v1.json` should then show nothing but additions.
